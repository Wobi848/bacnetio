//! Reads keep working in a bacnetio that has run for a while (field bug): the library's device
//! table drops a device ten minutes after its last I-Am, and a connection opened again starts with
//! an empty table. bacnetio keeps where it reached each device and puts it back before a request.

mod common;

use std::sync::Arc;
use std::time::Instant;

use axum::http::Method;
use axum::http::StatusCode;
use bacnet_client::discovery::DiscoveredDevice;
use bacnet_types::MacAddr;
use bacnet_types::enums::{ObjectType, PropertyIdentifier, Segmentation};
use bacnet_types::primitives::ObjectIdentifier;
use bacnetio::limits::Limits;
use bacnetio::{object_list, scan};
use common::{Behind, at, call, connect, on_loopback, search, simulated_device, simulated_router};

/// The library's table emptied, as its purge does with a device that sent no I-Am for ten
/// minutes: the object list and a single value are read all the same.
#[tokio::test]
async fn a_device_the_table_lost_is_read_at_its_last_address() {
    let mut device = simulated_device(1001, "AHU-01", 48810, Segmentation::BOTH, Vec::new()).await;
    let connection = connect(48811).await;
    let client = &connection.client;
    let instance = scan::locate(
        client,
        None,
        Some(at(48810).into()),
        scan::DEFAULT_WHO_IS_WAIT,
    )
    .await
    .unwrap();
    let name = || {
        client.read_property_from_device(
            instance,
            ObjectIdentifier::new(ObjectType::DEVICE, instance).unwrap(),
            PropertyIdentifier::OBJECT_NAME,
            None,
        )
    };
    name().await.unwrap();

    client.clear_devices().await;
    assert!(client.get_device(instance).await.is_none());
    let list = object_list::read(client, instance, Limits::ASSUMED, &|_| {}).await;
    let again = name().await;

    device.stop().await.unwrap();
    connection.close().await.unwrap();
    assert_eq!(list.unwrap().0.len(), 1, "the device object alone");
    assert!(again.is_ok(), "{again:?}");
}

/// A search with a longer timeout opens the connection again, with an empty table; a device the
/// first search found and the second one did not hear is still read.
#[tokio::test]
async fn a_device_found_before_the_connection_was_opened_again_is_read() {
    let mut first = simulated_device(1921, "Boiler", 48812, Segmentation::BOTH, Vec::new()).await;
    let mut second = simulated_device(1922, "Chiller", 48813, Segmentation::BOTH, Vec::new()).await;
    let state: Arc<_> = on_loopback();
    let found = search(
        &state,
        r#"{"interface":"127.0.0.1","port":48814,"address":"127.0.0.1:48812","sweep":false}"#,
    )
    .await;
    assert_eq!(found["devices"][0]["instance"], 1921, "{found}");
    // the client's timeout is fixed when it is built: this opens the connection again
    let (status, located) = call(
        &state,
        Method::POST,
        "/api/devices/locate",
        r#"{"interface":"127.0.0.1","port":48814,"address":"127.0.0.1:48813","timeout_ms":5000}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{located}");

    let (status, read) = call(
        &state,
        Method::POST,
        "/api/devices/1921/read-property",
        r#"{"type":8,"instance":1921,"property":"object-name"}"#,
    )
    .await;

    first.stop().await.unwrap();
    second.stop().await.unwrap();
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["outcome"], "value", "{read}");
    assert_eq!(read["value"], "Boiler");
}

/// Field test 15 December: a device found through a router whose I-Am the client's table no longer
/// holds, a router that passes no Who-Is on. The read goes to the router for the device's network
/// and station at once, as the search found it, instead of waiting for a Who-Is nobody answers.
#[tokio::test]
async fn a_device_behind_a_router_is_read_where_the_search_found_it() {
    let router = simulated_router(
        48815,
        vec![Behind {
            network: 40,
            station: 20,
            instance: 4020,
        }],
    )
    .await;
    let mut other = simulated_device(1923, "Pump", 48817, Segmentation::BOTH, Vec::new()).await;
    let state: Arc<_> = on_loopback();
    let found = search(
        &state,
        r#"{"interface":"127.0.0.1","port":48816,"bbmd":"127.0.0.1:48815","sweep":false}"#,
    )
    .await;
    assert_eq!(found["devices"][0]["instance"], 4020, "{found}");
    router.stop_passing_who_is();
    // a connection on another port starts with an empty table and knows nothing of the first one
    let (status, located) = call(
        &state,
        Method::POST,
        "/api/devices/locate",
        r#"{"interface":"127.0.0.1","port":48818,"address":"127.0.0.1:48817"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{located}");
    let asked_before = router.asked().len();

    let (status, read) = call(
        &state,
        Method::POST,
        "/api/devices/4020/read-property",
        r#"{"type":8,"instance":4020,"property":"object-name"}"#,
    )
    .await;

    other.stop().await.unwrap();
    assert_eq!(status, StatusCode::OK, "{read}");
    // the simulated router's devices refuse every request: the answer came from behind it
    assert_eq!(read["outcome"], "refused", "{read}");
    assert_eq!(router.asked()[asked_before..], [20]);
}

/// `GET /api/scan` gives a routed device's station in the form of its network.
#[tokio::test]
async fn the_scan_gives_the_station_of_a_routed_device() {
    let router = simulated_router(
        48_953,
        vec![Behind {
            network: 40,
            station: 20,
            instance: 4020,
        }],
    )
    .await;
    let state: Arc<_> = on_loopback();
    let found = search(
        &state,
        r#"{"interface":"127.0.0.1","port":48954,"bbmd":"127.0.0.1:48953","sweep":false}"#,
    )
    .await;
    drop(router);
    assert_eq!(found["devices"][0]["instance"], 4020, "{found}");
    assert_eq!(found["devices"][0]["network"], 40, "{found}");
    assert_eq!(found["devices"][0]["station"], "MS/TP 20", "{found}");
}

/// A device neither the search nor the connection knows is refused in words, not with the
/// library's "encoding error: device N not in device table".
#[tokio::test]
async fn a_device_nobody_found_is_refused_in_words() {
    let mut device = simulated_device(1924, "Fan", 48819, Segmentation::BOTH, Vec::new()).await;
    let state: Arc<_> = on_loopback();
    search(
        &state,
        r#"{"interface":"127.0.0.1","port":48820,"address":"127.0.0.1:48819","sweep":false}"#,
    )
    .await;

    let (status, read) = call(
        &state,
        Method::POST,
        "/api/devices/4999/read-property",
        r#"{"type":8,"instance":4999,"property":"object-name"}"#,
    )
    .await;

    device.stop().await.unwrap();
    assert_eq!(status, StatusCode::CONFLICT, "{read}");
    assert_eq!(
        read["error"],
        "device 4999 is not known on this connection: search for it first"
    );
}

/// A row of the device list: device 4020 on `network` at `station`, behind the router at `router`.
fn listed_behind(router: u16, network: u16, station: u8) -> DiscoveredDevice {
    DiscoveredDevice {
        object_identifier: ObjectIdentifier::new(ObjectType::DEVICE, 4020).unwrap(),
        mac_address: MacAddr::from_slice(
            &at(router)
                .ip()
                .octets()
                .into_iter()
                .chain(router.to_be_bytes())
                .collect::<Vec<u8>>(),
        ),
        max_apdu_length: 480,
        segmentation_supported: Segmentation::NONE,
        max_segments_accepted: None,
        vendor_id: 0,
        last_seen: Instant::now(),
        source_network: Some(network),
        source_address: Some(MacAddr::from_slice(&[station])),
    }
}

/// Where the client asks for device 4020 once the library has forgotten it.
async fn asked_at(client: &bacnetio::waiting::Client) -> (Option<u16>, Vec<u8>) {
    client.clear_devices().await;
    let found = client.known_device(4020).await.unwrap();
    (found.source_network, found.mac_address.to_vec())
}

/// A new search that finds a device behind another router, or on another network, replaces where
/// the client asks for it once the library has forgotten the device.
#[tokio::test]
async fn a_device_found_anew_is_asked_where_the_newer_search_found_it() {
    let connection = connect(48960).await;
    let client = &connection.client;
    client.know_listed(vec![listed_behind(48961, 40, 20)]);
    assert_eq!(asked_at(client).await.0, Some(40));

    let new = listed_behind(48962, 41, 30);
    client.know_listed(vec![new.clone()]);
    let (network, mac) = asked_at(client).await;

    connection.close().await.unwrap();
    assert_eq!((network, mac), (Some(41), new.mac_address.to_vec()));
}

/// The same while the library still holds the old row (it keeps rows for ten minutes): the client
/// puts the newer finding in its place, not the old row over the newer finding.
#[tokio::test]
async fn a_device_found_anew_wins_over_the_row_the_library_still_holds() {
    let connection = connect(48966).await;
    let client = &connection.client;
    client.know_listed(vec![listed_behind(48967, 40, 20)]);
    assert_eq!(
        client.known_device(4020).await.unwrap().source_network,
        Some(40)
    );

    let new = listed_behind(48968, 41, 30);
    client.know_listed(vec![new.clone()]);
    let first = client.known_device(4020).await.unwrap();
    let later = client.known_device(4020).await.unwrap();

    connection.close().await.unwrap();
    for found in [first, later] {
        assert_eq!(found.source_network, Some(41));
        assert_eq!(found.mac_address.to_vec(), new.mac_address.to_vec());
    }
}

/// A device that left the list and comes back at the place the list gave before is a finding of
/// its own: it is asked there again, though the client reached a newer row meanwhile.
#[tokio::test]
async fn a_device_that_left_the_list_and_came_back_is_asked_where_it_came_back() {
    let connection = connect(48969).await;
    let client = &connection.client;
    client.know_listed(vec![listed_behind(48970, 40, 20)]);
    // a newer finding of the library's own, at another place, which the unchanged list leaves be
    let newer = listed_behind(48971, 41, 30);
    client.restore(&newer).await.unwrap();
    client.know_listed(vec![listed_behind(48970, 40, 20)]);
    assert_eq!(
        client.known_device(4020).await.unwrap().source_network,
        Some(41)
    );

    client.know_listed(vec![]);
    let back = listed_behind(48970, 40, 20);
    client.know_listed(vec![back.clone()]);
    let found = client.known_device(4020).await.unwrap();

    connection.close().await.unwrap();
    assert_eq!(found.source_network, Some(40));
    assert_eq!(found.mac_address.to_vec(), back.mac_address.to_vec());
}

/// One ID listed twice: the row the client was aimed at stays whenever the list is told again,
/// as long as the list has not changed.
#[tokio::test]
async fn one_id_listed_twice_stays_where_the_client_was_aimed() {
    let connection = connect(48963).await;
    let client = &connection.client;
    let first = listed_behind(48964, 42, 18);
    let second = listed_behind(48965, 42, 18);
    client.know_listed(vec![first.clone(), second.clone()]);
    assert_eq!(asked_at(client).await.1, first.mac_address.to_vec());
    client.restore(&second).await.unwrap();

    client.know_listed(vec![first, second.clone()]);
    let (_, mac) = asked_at(client).await;

    connection.close().await.unwrap();
    assert_eq!(mac, second.mac_address.to_vec());
}

/// A device switched off while a page still asks it: the request puts the device back into the
/// library's table, but a search that did not hear it leaves it out.
#[tokio::test]
async fn a_device_that_is_gone_is_not_found_because_it_is_still_asked() {
    let router = simulated_router(48972, vec![behind(20, 4020), behind(21, 4021)]).await;
    let state = on_loopback();
    let everything = r#"{"interface":"127.0.0.1","port":48973,"bbmd":"127.0.0.1:48972"}"#;
    let first = search(&state, everything).await;
    assert_eq!(found(&first), [4020, 4021], "{first}");
    router.set_behind(vec![behind(20, 4020)]);

    let again = asked_during(&state, 4021, search(&state, everything)).await;

    assert_eq!(found(&again), [4020], "{again}");
}

/// Another plant searched over another connection: the devices of the plant shown until then are
/// not taken along into the new list, asked by a page during the search or not.
#[tokio::test]
async fn a_search_of_another_network_leaves_the_devices_of_the_last_one_out() {
    let _first = simulated_router(48974, vec![behind(20, 4120)]).await;
    let _second = simulated_router(48975, vec![behind(21, 4121)]).await;
    let state = on_loopback();
    let plant = |port: u16, bbmd: u16| {
        format!(r#"{{"interface":"127.0.0.1","port":{port},"bbmd":"127.0.0.1:{bbmd}"}}"#)
    };
    let first = search(&state, &plant(48976, 48974)).await;
    assert_eq!(found(&first), [4120], "{first}");

    let second = search(&state, &plant(48977, 48975)).await;
    let first_again = asked_during(&state, 4121, search(&state, &plant(48976, 48974))).await;

    assert_eq!(found(&second), [4121], "{second}");
    assert_eq!(found(&first_again), [4120], "{first_again}");
}

fn behind(station: u8, instance: u32) -> Behind {
    Behind {
        network: 40,
        station,
        instance,
    }
}

fn found(scan: &serde_json::Value) -> Vec<u64> {
    let devices = scan["devices"].as_array().expect("a finished search");
    devices
        .iter()
        .map(|device| device["instance"].as_u64().unwrap())
        .collect()
}

/// The result of `searching`, with `device` asked for its name meanwhile.
async fn asked_during(
    state: &Arc<bacnetio::server::AppState>,
    device: u32,
    searching: impl Future<Output = serde_json::Value>,
) -> serde_json::Value {
    let path = format!("/api/devices/{device}/read-property");
    let body = format!(r#"{{"type":8,"instance":{device},"property":"object-name"}}"#);
    let asking = async {
        // once the search has emptied the client's table
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        call(state, Method::POST, &path, &body).await
    };
    tokio::join!(searching, asking).0
}
