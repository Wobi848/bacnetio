//! One network number behind several routers, as on a plant where the number was never changed
//! (field test 17 December 2026): each device is asked through the router it answered through, two
//! devices with the same station address stay two, and the search warns.

mod common;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use bacnet_types::enums::{ObjectType, PropertyIdentifier};
use bacnet_types::primitives::ObjectIdentifier;
use bacnetio::limits::Limits;
use bacnetio::object_list;
use common::{
    Behind, SimulatedRouter, answering_router, at, call, name_behind, on_loopback, search,
};
use serde_json::{Value, json};

const STATION: u8 = 18;

fn behind(network: u16, instance: u32) -> Vec<Behind> {
    vec![Behind {
        network,
        station: STATION,
        instance,
    }]
}

/// Two routers that both say network 42, the first also the client's BBMD.
async fn two_routers(first: u16, second: u16) -> (SimulatedRouter, SimulatedRouter) {
    (
        answering_router(first, behind(42, 4201), vec![second]).await,
        answering_router(second, behind(42, 4202), Vec::new()).await,
    )
}

fn request(client_port: u16, bbmd: u16, more: Value) -> String {
    let mut body = json!({
        "interface": "127.0.0.1",
        "port": client_port,
        "bbmd": at(bbmd).to_string(),
        "sweep": false,
    });
    for (key, value) in more.as_object().unwrap() {
        body[key] = value.clone();
    }
    body.to_string()
}

fn found(scan: &Value) -> Vec<(u64, String, u64, String)> {
    scan["devices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|device| {
            (
                device["instance"].as_u64().unwrap(),
                device["address"].as_str().unwrap().to_string(),
                device["network"].as_u64().unwrap(),
                device["mac"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn warning(scan: &Value) -> Vec<Value> {
    scan["notes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|note| note["code"] == "network_shared")
        .cloned()
        .collect()
}

fn both_behind(first: u16, second: u16) -> Vec<(u64, String, u64, String)> {
    vec![
        (4201, at(first).to_string(), 42, "12".to_string()),
        (4202, at(second).to_string(), 42, "12".to_string()),
    ]
}

#[tokio::test]
async fn devices_on_one_network_number_stay_behind_their_own_routers() {
    let (first, second) = two_routers(48900, 48901).await;
    let state = on_loopback();

    let scan = search(&state, &request(48902, 48900, json!({}))).await;

    assert_eq!(found(&scan), both_behind(48900, 48901), "{scan}");
    assert_eq!(scan["routers"].as_array().unwrap().len(), 2, "{scan}");
    let warning = warning(&scan);
    assert_eq!(warning.len(), 1, "{scan}");
    assert_eq!(warning[0]["network"], 42);
    assert_eq!(warning[0]["count"], 2);
    let mut routers = warning[0]["routers"].as_array().unwrap().clone();
    routers.sort_by_key(|router| router.as_str().unwrap().to_string());
    assert_eq!(routers, [at(48900).to_string(), at(48901).to_string()]);

    let client = state.client().await.ok().unwrap();
    let object = |instance| ObjectIdentifier::new(ObjectType::DEVICE, instance).unwrap();
    // at once: the two share the network and station their answers come from
    let name = |instance| {
        client.read_property_from_device(
            instance,
            object(instance),
            PropertyIdentifier::OBJECT_NAME,
            None,
        )
    };
    let (one, two) = tokio::join!(name(4201), name(4202));
    let said = |ack: Vec<u8>| String::from_utf8_lossy(&ack).into_owned();
    assert!(said(one.unwrap().property_value).ends_with(&name_behind(48900, STATION)));
    assert!(said(two.unwrap().property_value).ends_with(&name_behind(48901, STATION)));

    // a write, an object list, and both again after the client's table lost them
    let asked = |router: &SimulatedRouter| router.asked().len();
    for (instance, target, other) in [(4201, &first, &second), (4202, &second, &first)] {
        for lost in [false, true] {
            if lost {
                client.clear_devices().await;
            }
            let (before, elsewhere) = (asked(target), asked(other));
            client
                .write_property_to_device(
                    instance,
                    object(instance),
                    PropertyIdentifier::DESCRIPTION,
                    None,
                    vec![0x72, 0, b'a'],
                    None,
                )
                .await
                .unwrap();
            let list = object_list::read(&client, instance, Limits::ASSUMED, &|_| {})
                .await
                .unwrap();
            assert_eq!(list.0, vec![object(instance)]);
            assert!(asked(target) >= before + 2, "both reach the own router");
            assert_eq!(asked(other), elsewhere, "nothing reaches the other one");
        }
    }
}

#[tokio::test]
async fn a_search_of_the_network_reaches_every_router_that_names_it() {
    let _routers = two_routers(48910, 48911).await;
    let state = on_loopback();

    let scan = search(&state, &request(48912, 48910, json!({ "network": 42 }))).await;

    assert_eq!(found(&scan), both_behind(48910, 48911), "{scan}");
    assert_eq!(scan["routers"].as_array().unwrap().len(), 2, "{scan}");
    assert_eq!(warning(&scan).len(), 1, "{scan}");

    // one router asked alone adds to the site: the warning on the whole site stays
    let again = search(
        &state,
        &request(48912, 48910, json!({ "address": at(48911).to_string() })),
    )
    .await;
    assert_eq!(found(&again), both_behind(48910, 48911), "{again}");
    assert_eq!(warning(&again).len(), 1, "{again}");
}

/// The interface reads a device through the router of the row it shows.
#[tokio::test]
async fn the_api_reads_each_device_through_its_router() {
    let _routers = two_routers(48920, 48921).await;
    let state: Arc<_> = on_loopback();
    search(&state, &request(48922, 48920, json!({}))).await;

    for (instance, router) in [(4202, 48921), (4201, 48920)] {
        let (status, read) = call(
            &state,
            Method::POST,
            &format!("/api/devices/{instance}/read-property"),
            &json!({ "type": 8, "instance": instance, "property": "object-name" }).to_string(),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{read}");
        assert_eq!(read["value"], name_behind(router, STATION), "{read}");
    }
}
