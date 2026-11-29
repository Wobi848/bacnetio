//! A search narrowed for large or slow sites: one network number, one address or router, and no
//! object lists; a narrowed search adds to the site found before.

mod common;

use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use bacnet_types::enums::{ObjectType, PropertyIdentifier, Segmentation};
use bacnet_types::primitives::ObjectIdentifier;
use bacnetio::address::Address;
use bacnetio::scan::{self, Reach, Search};
use bacnetio::server::{self, AppState};
use common::{Behind, at, connect, connect_via, simulated_device, simulated_router};
use serde_json::Value;
use tower::ServiceExt;

const WHO_IS_WAIT: Duration = Duration::from_millis(300);
/// How long the API test waits for a search through the router to end.
const SEARCH_ENDS_WITHIN: Duration = Duration::from_secs(20);

/// Two devices on MS/TP network 36 and one on 37, all behind one router, as in the field report of
/// 26 November.
fn trunks() -> Vec<Behind> {
    vec![
        Behind {
            network: 36,
            station: 18,
            instance: 3618,
        },
        Behind {
            network: 36,
            station: 19,
            instance: 3619,
        },
        Behind {
            network: 37,
            station: 5,
            instance: 3705,
        },
    ]
}

fn narrowed(reach: Reach) -> Search {
    Search {
        reach,
        instances: None,
        read_lists: false,
    }
}

fn instances(report: &scan::ScanReport) -> Vec<u32> {
    report
        .devices
        .iter()
        .map(|device| device.instance)
        .collect()
}

#[tokio::test]
async fn one_network_number_reaches_only_the_devices_on_it() {
    let _router = simulated_router(48620, trunks()).await;
    let connection = connect_via(48621, Some(at(48620))).await.unwrap();

    let network = scan::run_search(
        &connection.client,
        WHO_IS_WAIT,
        Vec::new(),
        &narrowed(Reach::Network(36)),
        &|_| {},
    )
    .await
    .unwrap();
    let everywhere = scan::run_search(
        &connection.client,
        WHO_IS_WAIT,
        Vec::new(),
        &narrowed(Reach::Everywhere),
        &|_| {},
    )
    .await
    .unwrap();

    connection.close().await.unwrap();
    assert_eq!(instances(&network), vec![3618, 3619]);
    let station = network.devices[0].remote.as_ref().unwrap();
    assert_eq!((station.network, station.mac.clone()), (36, vec![18]));
    assert_eq!(network.devices[0].address, Address::Ip(at(48620)));
    // the router to that network is listed, with all it reaches
    assert_eq!(network.routers.len(), 1);
    assert_eq!(network.routers[0].networks, vec![36, 37]);
    assert_eq!(instances(&everywhere), vec![3618, 3619, 3705]);
}

/// The devices a narrowed search did not ask stay in the site; requests must reach them right
/// after it, not only once bacnetio asks the known devices again minutes later.
#[tokio::test]
async fn devices_outside_a_narrowed_search_stay_reachable() {
    let _router = simulated_router(48629, trunks()).await;
    let connection = connect_via(48630, Some(at(48629))).await.unwrap();
    for reach in [Reach::Everywhere, Reach::Network(36)] {
        scan::run_search(
            &connection.client,
            WHO_IS_WAIT,
            Vec::new(),
            &narrowed(reach),
            &|_| {},
        )
        .await
        .unwrap();
    }

    let kept = connection.client.get_device(3705).await;
    let read = connection
        .client
        .read_property_from_device(
            3705,
            ObjectIdentifier::new(ObjectType::DEVICE, 3705).unwrap(),
            PropertyIdentifier::OBJECT_NAME,
            None,
        )
        .await;

    connection.close().await.unwrap();
    let kept = kept.expect("device 3705 is still known");
    assert_eq!(kept.source_network, Some(37));
    assert_eq!(kept.source_address.as_deref(), Some([5u8].as_slice()));
    // the simulated router refuses every request: a Reject means the request reached the device
    let refused = read.expect_err("the simulated device refuses");
    assert!(refused.reject_reason().is_some(), "{refused}");
}

/// A narrowed search whose Who-Is cannot be sent still leaves the devices found before reachable.
#[tokio::test]
async fn a_narrowed_search_that_cannot_ask_keeps_the_devices_known() {
    let _router = simulated_router(48631, trunks()).await;
    let connection = connect_via(48632, Some(at(48631))).await.unwrap();
    for reach in [Reach::Everywhere, Reach::Network(36)] {
        scan::run_search(
            &connection.client,
            WHO_IS_WAIT,
            Vec::new(),
            &narrowed(reach),
            &|_| {},
        )
        .await
        .unwrap();
    }

    // the client refuses a Who-Is to network 65535 (the server never sends one)
    let refused = scan::run_search(
        &connection.client,
        WHO_IS_WAIT,
        Vec::new(),
        &narrowed(Reach::Network(65535)),
        &|_| {},
    )
    .await;
    let kept = connection.client.get_device(3705).await;

    connection.close().await.unwrap();
    assert!(refused.is_err());
    assert_eq!(
        kept.expect("device 3705 is still known").source_network,
        Some(37)
    );
}

/// A local device kept by a narrowed search is asked again, so its own limits (here segmentation)
/// replace the client's stand-ins soon, not minutes later.
#[tokio::test]
async fn a_kept_local_device_announces_its_own_limits_again() {
    let mut kept = simulated_device(1910, "Boiler", 48633, Segmentation::BOTH, Vec::new()).await;
    let mut asked = simulated_device(1911, "Chiller", 48634, Segmentation::NONE, Vec::new()).await;
    let connection = connect(48635).await;
    // the sweep finds both, and notes them with the client's stand-ins
    let searches = [
        (Reach::Everywhere, vec![at(48633), at(48634)]),
        (Reach::Address(Address::Ip(at(48634))), vec![at(48634)]),
    ];
    for (reach, sweep) in searches {
        scan::run_search(
            &connection.client,
            WHO_IS_WAIT,
            sweep,
            &narrowed(reach),
            &|_| {},
        )
        .await
        .unwrap();
    }

    let mut segmentation = None;
    for _ in 0..20 {
        segmentation = connection
            .client
            .get_device(1910)
            .await
            .map(|device| device.segmentation_supported);
        if segmentation == Some(Segmentation::BOTH) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    connection.close().await.unwrap();
    kept.stop().await.unwrap();
    asked.stop().await.unwrap();
    assert_eq!(segmentation, Some(Segmentation::BOTH));
}

#[tokio::test]
async fn one_router_reaches_the_devices_behind_it_and_reads_no_lists() {
    let _router = simulated_router(48622, trunks()).await;
    let connection = connect_via(48623, Some(at(48622))).await.unwrap();

    let report = scan::run_search(
        &connection.client,
        WHO_IS_WAIT,
        vec![at(48622)],
        &narrowed(Reach::Address(Address::Ip(at(48622)))),
        &|_| {},
    )
    .await
    .unwrap();

    connection.close().await.unwrap();
    assert_eq!(instances(&report), vec![3618, 3619, 3705]);
    assert!(
        report
            .devices
            .iter()
            .all(|device| device.objects == scan::ObjectList::default())
    );
    assert_eq!(report.routers.len(), 1);
}

#[tokio::test]
async fn one_ip_address_asks_that_device_alone() {
    let mut asked = simulated_device(1900, "Boiler", 48624, Segmentation::NONE, Vec::new()).await;
    let mut other = simulated_device(1901, "Chiller", 48625, Segmentation::NONE, Vec::new()).await;
    let connection = connect(48626).await;

    let report = scan::run_search(
        &connection.client,
        WHO_IS_WAIT,
        vec![at(48624)],
        &Search {
            reach: Reach::Address(Address::Ip(at(48624))),
            instances: None,
            read_lists: true,
        },
        &|_| {},
    )
    .await
    .unwrap();

    connection.close().await.unwrap();
    asked.stop().await.unwrap();
    other.stop().await.unwrap();
    assert_eq!(instances(&report), vec![1900]);
    let found = &report.devices[0];
    assert!(found.answered_who_is, "the directed Who-Is reached it");
    assert_eq!(found.details.name.as_deref(), Some("Boiler"));
    assert!(found.objects.objects.is_some(), "its object list was read");
}

/// bacnetio as the browser tests start it, with the loopback interface as an adapter.
fn on_loopback() -> Arc<AppState> {
    let mut state = AppState::default();
    state.loopback = true;
    Arc::new(state)
}

async fn call(
    state: &Arc<AppState>,
    method: Method,
    path: &str,
    body: &str,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = server::router(Arc::clone(state))
        .oneshot(request)
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// Starts a search and waits for it to end; the scan as the API then answers it.
async fn search(state: &Arc<AppState>, body: &str) -> Value {
    let (status, answer) = call(state, Method::POST, "/api/scan", body).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{answer}");
    let deadline = tokio::time::Instant::now() + SEARCH_ENDS_WITHIN;
    loop {
        let (_, scan) = call(state, Method::GET, "/api/scan", "").await;
        if scan["state"] != "running" {
            return scan;
        }
        assert!(tokio::time::Instant::now() < deadline, "the search ends");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn listed(scan: &Value) -> Vec<(u64, String)> {
    scan["devices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|device| {
            (
                device["instance"].as_u64().unwrap(),
                device["mac"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

/// The maintainer's decision of 28 November: a search of one network adds to the site's devices;
/// those it finds are updated, the others stay as they are.
#[tokio::test]
async fn a_search_of_one_network_adds_to_the_site() {
    let router = simulated_router(48627, trunks()).await;
    let state = on_loopback();
    let network = r#""interface":"127.0.0.1","port":48628,"bbmd":"127.0.0.1:48627","sweep":false"#;

    let first = search(&state, &format!("{{{network}}}")).await;
    assert_eq!(first["state"], "done", "{first}");
    assert_eq!(listed(&first).len(), 3);
    // station 18 is readdressed to 28, and a new device comes on network 37
    router.set_behind(vec![
        Behind {
            network: 36,
            station: 28,
            instance: 3618,
        },
        Behind {
            network: 37,
            station: 6,
            instance: 3706,
        },
    ]);
    let narrowed = search(
        &state,
        &format!(r#"{{{network},"network":36,"object_lists":false}}"#),
    )
    .await;

    assert_eq!(narrowed["state"], "done", "{narrowed}");
    assert_eq!(
        listed(&narrowed),
        vec![
            (3618, "1C".to_string()),
            (3619, "13".to_string()),
            (3705, "05".to_string()),
        ]
    );
}

#[tokio::test]
async fn a_narrowed_search_is_checked_before_it_starts() {
    let state = on_loopback();
    for (body, error) in [
        (r#"{"network":0}"#, "0 is no network number: 1 to 65534"),
        (
            r#"{"network":5,"address":"127.0.0.1"}"#,
            "search one network or one address, not both",
        ),
        (
            r#"{"address":"plant"}"#,
            "plant is not an IP address or IP:PORT",
        ),
        (
            r#"{"id_from":20,"id_to":10}"#,
            "the device IDs from 20 to 10 are no range: the first is the lower",
        ),
    ] {
        let (status, answer) = call(&state, Method::POST, "/api/scan", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(answer["error"], error);
    }
    let (_, scan) = call(&state, Method::GET, "/api/scan", "").await;
    assert_eq!(scan["state"], "idle");
}
