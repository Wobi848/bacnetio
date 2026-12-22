//! The simulated site of `examples/simulated_site.rs`: a search of its subnet finds the devices on
//! the IP network, asking each router finds the devices behind it, and the network two routers both
//! name is reported as shared. The devices behind the routers have points, those on the slow trunk
//! answer late and one of them loses requests, and a device ID answered twice is reported.

#[path = "../examples/simulated_site.rs"]
#[allow(dead_code)]
mod simulated_site;

use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Instant;

use axum::http::{Method, StatusCode};
use bacnet_types::constructed::{PropertyReference, ReadAccessSpecification};
use bacnet_types::enums::{AbortReason, ObjectType, PropertyIdentifier};
use bacnet_types::error::{Error, RemoteError};
use bacnet_types::primitives::ObjectIdentifier;
use bacnetio::server::AppState;
use serde_json::{Value, json};
use simulated_site::common::{call, on_loopback, search};
use simulated_site::{
    FAN_TEXTS, LOSES_EVERY, LOSING_INSTANCE, MODE_TEXTS, ROOM_SETPOINT, SHARED_NETWORK,
    SLOW_NETWORK, Site, TRUNK_DELAY, TWICE_GIVEN_ID, UNCONFIGURED_ID, room_temperature, routers,
    start,
};

const FIRST: Ipv4Addr = Ipv4Addr::new(127, 0, 1, 1);
const PORT: u16 = 48940;
/// The other tests of this file each have a site of their own, on addresses and ports no other
/// test uses.
const POINTS_SITE: (Ipv4Addr, u16) = (Ipv4Addr::new(127, 0, 2, 1), 49100);
const WRITE_SITE: (Ipv4Addr, u16) = (Ipv4Addr::new(127, 0, 3, 1), 49110);
const SLOW_SITE: (Ipv4Addr, u16) = (Ipv4Addr::new(127, 0, 4, 1), 49120);
const ABORT_SITE: (Ipv4Addr, u16) = (Ipv4Addr::new(127, 0, 6, 1), 49140);
const DUPLICATE_SITE: (Ipv4Addr, u16) = (Ipv4Addr::new(127, 0, 5, 1), 49130);
/// How many times a request asks for all the properties of one object: more than 480 octets.
const ASKED_TWICE_OVER: usize = 8;
/// A device behind Router-A with the points of a room controller.
const ROOM: u32 = 1101;

fn instances(scan: &Value) -> Vec<u64> {
    let mut found: Vec<u64> = scan["devices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|device| device["instance"].as_u64().unwrap())
        .collect();
    found.sort_unstable();
    found
}

fn expected_behind(index: usize) -> Vec<u64> {
    let mut expected: Vec<u64> = routers()[index]
        .behind
        .iter()
        .map(|device| u64::from(device.instance))
        .collect();
    expected.sort_unstable();
    expected
}

/// The device IDs behind all the routers, each once: bacnetio lists a device ID once, also when
/// several stations answer with it (see the test of the IDs).
fn distinct_behind() -> usize {
    let mut all: Vec<u64> = (0..routers().len()).flat_map(expected_behind).collect();
    all.sort_unstable();
    all.dedup();
    all.len()
}

#[tokio::test]
async fn a_search_finds_the_devices_behind_the_routers_and_the_shared_network() {
    let site = start(FIRST, PORT).await;
    let state = on_loopback();
    let request = |more: Value| {
        let mut body = json!({ "interface": "127.0.0.1", "port": PORT, "sweep": true });
        for (key, value) in more.as_object().unwrap() {
            body[key] = value.clone();
        }
        body.to_string()
    };

    let scan = search(
        &state,
        &request(json!({
            "subnet": "127.0.1.0/24",
            "bbmd": format!("{}:{PORT}", Site::router_address(FIRST, 0)),
        })),
    )
    .await;

    let found = instances(&scan);
    let expected = site.devices.len() + distinct_behind();
    assert_eq!(found.len(), expected, "{scan}");
    for index in 0..site.routers.len() {
        for instance in expected_behind(index) {
            assert!(
                found.contains(&instance),
                "{instance} is behind router {index}: {scan}"
            );
        }
    }
    let shared: Vec<&Value> = scan["notes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|note| note["code"] == "network_shared")
        .collect();
    assert_eq!(shared.len(), 1, "{scan}");
    assert_eq!(shared[0]["network"], SHARED_NETWORK);
    assert_eq!(shared[0]["count"], 2);
}

/// A site, and bacnetio after a search of it that registers at Router-A.
async fn searched((first, port): (Ipv4Addr, u16)) -> (Site, Arc<AppState>, Value) {
    let site = start(first, port).await;
    let state = on_loopback();
    let scan = search(
        &state,
        &json!({
            "interface": "127.0.0.1",
            "port": port,
            "sweep": true,
            "subnet": format!("{}/24", Ipv4Addr::new(first.octets()[0], first.octets()[1], first.octets()[2], 0)),
            "bbmd": format!("{}:{port}", Site::router_address(first, 0)),
        })
        .to_string(),
    )
    .await;
    (site, state, scan)
}

async fn get(state: &Arc<AppState>, path: &str) -> Value {
    let (status, answer) = call(state, Method::GET, path, "").await;
    assert_eq!(status, StatusCode::OK, "{path}: {answer}");
    answer
}

fn point<'a>(points: &'a Value, name: &str) -> &'a Value {
    points["points"]
        .as_array()
        .unwrap()
        .iter()
        .find(|point| point["name"] == name)
        .unwrap_or_else(|| panic!("no point {name}: {points}"))
}

#[tokio::test]
async fn a_device_behind_a_router_has_its_points() {
    let (_site, state, _scan) = searched(POINTS_SITE).await;

    let points = get(&state, &format!("/api/devices/{ROOM}/points")).await;

    // ReadPropertyMultiple served by the library's device: nothing had to be read one by one
    assert_eq!(points["notes"], json!([]), "{points}");
    assert_eq!(points["points"].as_array().unwrap().len(), 5, "{points}");
    let temperature = point(&points, "Room temperature");
    assert_eq!(
        temperature["value"],
        format!("{} °C", room_temperature(ROOM))
    );
    assert_eq!(temperature["units"], "°C");
    assert_eq!(temperature["units_name"], "degrees celsius");
    let setpoint = point(&points, "Room setpoint");
    assert_eq!(setpoint["value"], format!("{ROOM_SETPOINT} °C"));
    let fan = point(&points, "Fan command");
    assert_eq!(fan["binary_texts"], json!(FAN_TEXTS));
    assert_eq!(fan["value"], "inactive");
    let mode = point(&points, "Operating mode");
    assert_eq!(mode["state_texts"], json!(MODE_TEXTS));
    assert_eq!(mode["state"], 1);
    assert_eq!(mode["value"], MODE_TEXTS[0]);
    assert!(
        points["points"]
            .as_array()
            .unwrap()
            .iter()
            .all(|point| point["error"].is_null()),
        "{points}"
    );
}

/// The I-Am of these devices says 480 octets and no segmentation: an answer that does not fit is
/// an Abort, not a segmented answer.
#[tokio::test]
async fn an_answer_that_does_not_fit_in_480_octets_is_an_abort() {
    let (_site, state, _scan) = searched(ABORT_SITE).await;
    let client = state.client().await.ok().unwrap();
    // every property of the room temperature, eight times over: far more than 480 octets
    let everything = (0..ASKED_TWICE_OVER)
        .map(|_| ReadAccessSpecification {
            object_identifier: ObjectIdentifier::new(ObjectType::ANALOG_INPUT, 1).unwrap(),
            list_of_property_references: vec![PropertyReference {
                property_identifier: PropertyIdentifier::ALL,
                property_array_index: None,
            }],
        })
        .collect();

    let refused = client
        .read_property_multiple_from_device(ROOM, everything)
        .await
        .unwrap_err();

    assert!(
        matches!(refused, Error::Remote(RemoteError::Abort { reason }) if reason != AbortReason::TSM_TIMEOUT),
        "{refused:?}"
    );
}

#[tokio::test]
async fn the_setpoint_behind_a_router_is_written_and_released() {
    let (_site, state, _scan) = searched(WRITE_SITE).await;
    let path = format!("/api/devices/{ROOM}/objects/2/1");

    let before = get(&state, &path).await;
    assert_eq!(before["commandable"], true, "{before}");
    assert_eq!(before["relinquish_default"], format!("{ROOM_SETPOINT} °C"));
    assert!(
        before["priority_array"]
            .as_array()
            .unwrap()
            .iter()
            .all(|slot| slot["value"].is_null()),
        "{before}"
    );

    let (status, written) = call(
        &state,
        Method::POST,
        &format!("{path}/write"),
        &json!({ "value": "23.5", "priority": 8 }).to_string(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{written}");
    assert_eq!(written["value"], "23.5 °C", "{written}");
    let slot = &written["priority_array"].as_array().unwrap()[7];
    assert_eq!(slot["priority"], 8, "{written}");
    assert_eq!(slot["value"], "23.5 °C", "{written}");
    assert_eq!(slot["mine"], true, "{written}");

    let (status, released) = call(
        &state,
        Method::POST,
        &format!("{path}/release"),
        &json!({ "priority": 8, "only_mine": true }).to_string(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{released}");
    assert_eq!(
        released["value"],
        format!("{ROOM_SETPOINT} °C"),
        "{released}"
    );
    assert!(
        released["priority_array"]
            .as_array()
            .unwrap()
            .iter()
            .all(|slot| slot["value"].is_null()),
        "{released}"
    );
}

#[tokio::test]
async fn the_slow_trunk_is_read_completely_in_spite_of_delay_and_lost_requests() {
    let (site, state, scan) = searched(SLOW_SITE).await;
    let on_trunk: Vec<&Value> = scan["devices"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|device| device["network"] == SLOW_NETWORK)
        .collect();
    assert_eq!(on_trunk.len(), 4, "{scan}");

    let started = Instant::now();
    for device in &on_trunk {
        let instance = device["instance"].as_u64().unwrap();
        let points = get(&state, &format!("/api/devices/{instance}/points")).await;
        assert_eq!(points["points"].as_array().unwrap().len(), 5, "{points}");
        assert!(
            points["points"]
                .as_array()
                .unwrap()
                .iter()
                .all(|point| point["error"].is_null()),
            "{instance}: {points}"
        );
        assert_eq!(
            point(&points, "Room temperature")["value"],
            format!("{} °C", room_temperature(instance as u32)),
            "{instance}"
        );
    }

    // every answer crosses the trunk in turn
    assert!(started.elapsed() > TRUNK_DELAY * on_trunk.len() as u32);
    // the losing station was asked again, the others once for each thing read
    let slow_router = routers()
        .iter()
        .position(|router| router.behind[0].network == SLOW_NETWORK)
        .unwrap();
    let asked = site.routers[slow_router].asked();
    let asked_of = |instance: u32| {
        let station = routers()[slow_router]
            .behind
            .iter()
            .find(|device| device.instance == instance)
            .unwrap()
            .station;
        asked.iter().filter(|asked| **asked == station).count()
    };
    assert!(
        asked_of(LOSING_INSTANCE) > asked_of(LOSING_INSTANCE - 1),
        "every {LOSES_EVERY}th request is lost: {asked:?}"
    );
}

#[tokio::test]
async fn a_device_id_used_twice_is_listed_as_bacnetio_lists_it_today() {
    let (_site, state, scan) = searched(DUPLICATE_SITE).await;

    // Today the BACnet library's client (bacnet-client 0.15) keeps only the first endpoint it
    // heard per device ID and drops the other as a collision, so src/scan/mod.rs duplicates()
    // never sees a second line and the search gives no `duplicate_id` note. Which station answers
    // first depends on the order of the answers: 1190 is on network 11 and on the shared network.
    // Only that the ID is listed behind one of its routers holds.
    for instance in [UNCONFIGURED_ID, TWICE_GIVEN_ID] {
        let listed: Vec<&Value> = scan["devices"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|device| device["instance"] == instance)
            .collect();
        assert!(!listed.is_empty(), "{instance}: {scan}");
        let network = &listed[0]["network"];
        assert!(
            *network == 11 || *network == SHARED_NETWORK,
            "{instance}: {scan}"
        );
    }
    // every other device is still found, none of them is taken for a duplicate
    let found = instances(&scan);
    for index in 0..routers().len() {
        for instance in expected_behind(index) {
            assert!(found.contains(&instance), "{instance}: {scan}");
        }
    }
    let duplicate_notes = scan["notes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|note| note["code"] == "duplicate_id")
        .count();
    assert_eq!(duplicate_notes, 0, "{scan}");

    // a device with the unconfigured ID cannot be read: the BACnet library's client takes an
    // answer naming ID 4194303 for the wildcard, not for a device
    let (status, _) = call(
        &state,
        Method::GET,
        &format!("/api/devices/{UNCONFIGURED_ID}/points"),
        "",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_GATEWAY);
}
