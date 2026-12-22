//! A device opened by an address nothing can be sent to (a wrong subnet, no route).

mod common;

use bacnetio::scan;
use bacnetio::waiting::{Timing, Timings};
use common::connect_waiting;
use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

#[tokio::test]
async fn an_address_nothing_is_sent_to_is_not_said_to_answer() {
    let timings = Timings {
        search: Timing {
            timeout_ms: Some(500),
            retries: Some(0),
        },
        ..Timings::default()
    };
    let connection = connect_waiting(47_975, timings).await;
    // outside the adapter's network: where no route exists (a network of its own, as the tests
    // run in CI) the send fails at once, elsewhere the request is lost
    let address = SocketAddrV4::new(Ipv4Addr::new(10, 255, 255, 1), 47_808);
    let error = scan::locate(
        &connection.client,
        None,
        Some(address.into()),
        Duration::from_millis(500),
    )
    .await
    .unwrap_err();
    connection.close().await.unwrap();
    assert!(
        error.to_string().contains("no BACnet device answers"),
        "{error}"
    );
}
