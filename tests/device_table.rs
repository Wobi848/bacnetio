//! Reads keep working in a bacnetio that has run for a while (field bug): the library's device
//! table drops a device ten minutes after its last I-Am, and a connection opened again starts with
//! an empty table. bacnetio keeps where it reached each device and puts it back before a request.

mod common;

use std::sync::Arc;

use axum::http::Method;
use axum::http::StatusCode;
use bacnet_types::enums::{ObjectType, PropertyIdentifier, Segmentation};
use bacnet_types::primitives::ObjectIdentifier;
use bacnetio::limits::Limits;
use bacnetio::{object_list, scan};
use common::{at, call, connect, on_loopback, search, simulated_device};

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
