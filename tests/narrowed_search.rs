//! A search narrowed for large or slow sites: device IDs, network numbers, one address or router,
//! and no object lists unless asked; a narrowed search adds to the site found before.

mod common;

use std::time::Duration;

use axum::http::{Method, StatusCode};
use bacnet_types::enums::{ObjectType, PropertyIdentifier, Segmentation};
use bacnet_types::primitives::ObjectIdentifier;
use bacnetio::address::Address;
use bacnetio::scan::{self, Reach, Search};
use common::{
    Behind, at, call, connect, connect_via, on_loopback, search, simulated_device, simulated_router,
};
use serde_json::Value;

const WHO_IS_WAIT: Duration = Duration::from_millis(300);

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

fn ids(from: u32, to: u32) -> Search {
    Search {
        reach: Reach::Everywhere,
        instances: Some((from, to)),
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
        &narrowed(Reach::Networks(vec![36])),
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

/// Networks 36 and 38 of three behind one router, each asked by its own Who-Is.
#[tokio::test]
async fn two_networks_reach_only_the_devices_on_them() {
    let mut behind = trunks();
    behind.push(Behind {
        network: 38,
        station: 7,
        instance: 3807,
    });
    let _router = simulated_router(48651, behind).await;
    let connection = connect_via(48652, Some(at(48651))).await.unwrap();

    let report = scan::run_search(
        &connection.client,
        WHO_IS_WAIT,
        Vec::new(),
        &narrowed(Reach::Networks(vec![36, 38])),
        &|_| {},
    )
    .await
    .unwrap();

    connection.close().await.unwrap();
    assert_eq!(instances(&report), vec![3618, 3619, 3807]);
    assert_eq!(report.routers.len(), 1);
    assert_eq!(report.routers[0].networks, vec![36, 37, 38]);
}

/// The default search finds the devices and their names, then stops: no object list is read
/// unless `object_lists` is true (concept-search-stages.md 2.1).
#[tokio::test]
async fn a_search_ends_without_the_object_lists_unless_asked() {
    let mut device = simulated_device(1920, "Boiler", 48653, Segmentation::NONE, Vec::new()).await;
    let state = on_loopback();
    let network =
        r#""interface":"127.0.0.1","port":48654,"address":"127.0.0.1:48653","sweep":false"#;

    let plain = search(&state, &format!("{{{network}}}")).await;
    let with_lists = search(&state, &format!(r#"{{{network},"object_lists":true}}"#)).await;

    device.stop().await.unwrap();
    assert_eq!(plain["state"], "done", "{plain}");
    let found = &plain["devices"][0];
    assert_eq!(found["name"], "Boiler", "{plain}");
    assert_eq!(found["objects"]["done"], false, "{plain}");
    assert_eq!(found["objects"]["read"], 0);
    assert_eq!(found["objects"]["error"], Value::Null);
    assert_eq!(
        with_lists["devices"][0]["objects"]["done"], true,
        "{with_lists}"
    );
}

/// The devices a narrowed search did not ask stay in the site; requests must reach them right
/// after it, not only once bacnetio asks the known devices again minutes later.
#[tokio::test]
async fn devices_outside_a_narrowed_search_stay_reachable() {
    let _router = simulated_router(48629, trunks()).await;
    let connection = connect_via(48630, Some(at(48629))).await.unwrap();
    for narrow in [narrowed(Reach::Networks(vec![36])), ids(3618, 3619)] {
        for search in [narrowed(Reach::Everywhere), narrow.clone()] {
            scan::run_search(
                &connection.client,
                WHO_IS_WAIT,
                Vec::new(),
                &search,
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

        let kept = kept.expect("device 3705 is still known");
        assert_eq!(kept.source_network, Some(37), "{narrow:?}");
        assert_eq!(kept.source_address.as_deref(), Some([5u8].as_slice()));
        // the simulated router refuses every request: a Reject means the request reached the device
        let refused = read.expect_err("the simulated device refuses");
        assert!(refused.reject_reason().is_some(), "{refused}");
    }
    connection.close().await.unwrap();
}

/// A narrowed search whose Who-Is cannot be sent still leaves the devices found before reachable.
#[tokio::test]
async fn a_narrowed_search_that_cannot_ask_keeps_the_devices_known() {
    let _router = simulated_router(48631, trunks()).await;
    let connection = connect_via(48632, Some(at(48631))).await.unwrap();
    for reach in [Reach::Everywhere, Reach::Networks(vec![36])] {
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
        &narrowed(Reach::Networks(vec![65535])),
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

/// Searches everything, then narrowed, sweeping the given addresses of two local devices; whether
/// the first one, kept by the narrowed search, gets its own segmentation (not the client's
/// stand-in) back soon.
async fn announces_its_own_limits_again(
    ports: [u16; 3],
    narrow: Search,
    narrow_sweep: &[u16],
) -> Option<Segmentation> {
    let [kept_port, asked_port, port] = ports;
    let mut kept =
        simulated_device(1910, "Boiler", kept_port, Segmentation::BOTH, Vec::new()).await;
    let mut asked =
        simulated_device(1911, "Chiller", asked_port, Segmentation::NONE, Vec::new()).await;
    let connection = connect(port).await;
    // the sweep finds both, and notes them with the client's stand-ins
    let searches = [
        (
            narrowed(Reach::Everywhere),
            vec![at(kept_port), at(asked_port)],
        ),
        (narrow, narrow_sweep.iter().map(|port| at(*port)).collect()),
    ];
    for (search, sweep) in searches {
        scan::run_search(&connection.client, WHO_IS_WAIT, sweep, &search, &|_| {})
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
    segmentation
}

/// A local device kept by a narrowed search is asked again, so its own limits (here segmentation)
/// replace the client's stand-ins soon, not minutes later.
#[tokio::test]
async fn a_kept_local_device_announces_its_own_limits_again() {
    let at_one_address = narrowed(Reach::Address(Address::Ip(at(48634))));
    let segmentation =
        announces_its_own_limits_again([48633, 48634, 48635], at_one_address, &[48634]).await;
    assert_eq!(segmentation, Some(Segmentation::BOTH));
}

/// A search of an ID range still asks every address: a device outside the range that answers
/// there is not listed, and keeps its own limits like one the search did not reach.
#[tokio::test]
async fn a_device_outside_the_id_range_keeps_its_limits_when_the_sweep_reaches_it() {
    let segmentation =
        announces_its_own_limits_again([48636, 48637, 48638], ids(1911, 1911), &[48636, 48637])
            .await;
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

/// A search of a list of networks adds to the site as the search of one network does.
#[tokio::test]
async fn a_search_of_several_networks_adds_to_the_site() {
    let router = simulated_router(48655, trunks()).await;
    let state = on_loopback();
    let network = r#""interface":"127.0.0.1","port":48656,"bbmd":"127.0.0.1:48655","sweep":false"#;

    let first = search(&state, &format!(r#"{{{network},"networks":[36]}}"#)).await;
    assert_eq!(listed(&first).len(), 2, "{first}");
    router.set_behind(vec![
        Behind {
            network: 36,
            station: 28,
            instance: 3618,
        },
        Behind {
            network: 37,
            station: 5,
            instance: 3705,
        },
    ]);
    let both = search(&state, &format!(r#"{{{network},"networks":[37,36]}}"#)).await;

    assert_eq!(both["state"], "done", "{both}");
    assert_eq!(
        listed(&both),
        vec![
            (3618, "1C".to_string()),
            (3619, "13".to_string()),
            (3705, "05".to_string()),
        ]
    );
    assert_eq!(codes(&both)[0], "search_adds");
    assert_eq!(both["notes"][0]["network"], "36, 37");
}

/// The maintainer's decision of 28 November: a search of a device ID range adds to the site like
/// the other narrowings; a search of everything replaces the list.
#[tokio::test]
async fn a_search_of_an_id_range_adds_to_the_site() {
    let router = simulated_router(48639, trunks()).await;
    let state = on_loopback();
    let network = r#""interface":"127.0.0.1","port":48640,"bbmd":"127.0.0.1:48639","sweep":false"#;

    let first = search(&state, &format!("{{{network}}}")).await;
    assert_eq!(first["state"], "done", "{first}");
    assert_eq!(listed(&first).len(), 3);
    // 3618 is readdressed, 3619 is switched off, and 3705, outside the range, moves too
    router.set_behind(vec![
        Behind {
            network: 36,
            station: 28,
            instance: 3618,
        },
        Behind {
            network: 37,
            station: 6,
            instance: 3705,
        },
    ]);
    let ranged = search(
        &state,
        &format!(r#"{{{network},"id_from":3618,"id_to":3619,"object_lists":false}}"#),
    )
    .await;

    assert_eq!(ranged["state"], "done", "{ranged}");
    assert_eq!(
        listed(&ranged),
        vec![
            (3618, "1C".to_string()),
            (3619, "13".to_string()),
            (3705, "05".to_string()),
        ]
    );
    assert_eq!(codes(&ranged)[0], "search_adds");
    assert_eq!(ranged["notes"][0]["ids"], serde_json::json!([3618, 3619]));
    // nobody in the range answers: the note says so and that the devices found before stay
    let nobody = search(
        &state,
        &format!(r#"{{{network},"id_from":4000000,"id_to":4000001,"object_lists":false}}"#),
    )
    .await;
    assert_eq!(
        &codes(&nobody)[..2],
        ["search_adds", "no_answer_in_id_range"]
    );
    assert_eq!(listed(&nobody), listed(&ranged));
    let everything = search(&state, &format!("{{{network}}}")).await;
    assert_eq!(
        listed(&everything),
        vec![(3618, "1C".to_string()), (3705, "06".to_string())]
    );
    assert!(!codes(&everything).contains(&"search_adds"), "{everything}");
}

fn codes(scan: &Value) -> Vec<&str> {
    scan["notes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|note| note["code"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn a_narrowed_search_is_checked_before_it_starts() {
    let state = on_loopback();
    let too_many = format!(r#"{{"networks":{:?}}}"#, (100..165).collect::<Vec<u16>>());
    for (body, error) in [
        (r#"{"network":0}"#, "0 is no network number: 1 to 65534"),
        (
            r#"{"network":5,"address":"127.0.0.1"}"#,
            "search networks or one address, not both",
        ),
        (
            r#"{"networks":[5],"address":"127.0.0.1"}"#,
            "search networks or one address, not both",
        ),
        (
            r#"{"network":5,"networks":[6]}"#,
            "give network or networks, not both",
        ),
        (
            r#"{"networks":[36,65535]}"#,
            "65535 is no network number: 1 to 65534",
        ),
        (
            too_many.as_str(),
            "65 networks are too many for one search: at most 64",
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
