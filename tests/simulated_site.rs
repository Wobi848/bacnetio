//! The simulated site of `examples/simulated_site.rs`: a search of its subnet finds the devices on
//! the IP network, asking each router finds the devices behind it, and the network two routers both
//! name is reported as shared.

#[path = "../examples/simulated_site.rs"]
#[allow(dead_code)]
mod simulated_site;

use std::net::Ipv4Addr;

use serde_json::{Value, json};
use simulated_site::common::{on_loopback, search};
use simulated_site::{SHARED_NETWORK, Site, routers, start};

const FIRST: Ipv4Addr = Ipv4Addr::new(127, 0, 1, 1);
const PORT: u16 = 48940;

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
    let expected = site.devices.len()
        + (0..site.routers.len())
            .map(|index| expected_behind(index).len())
            .sum::<usize>();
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
