//! `bacnetio scan` narrowed to networks, one address and an ID range: checked at the command
//! line like at the server, and run through the same functions the server uses.

mod common;

use std::net::Ipv4Addr;
use std::process::Command;
use std::time::Duration;

use bacnetio::address::Address;
use bacnetio::diagnosis::{self, Sweep};
use bacnetio::interfaces::Adapter;
use bacnetio::scan::{self, Reach, Search};
use common::{Behind, at, connect_via, simulated_router};

const WHO_IS_WAIT: Duration = Duration::from_millis(300);

/// What `bacnetio scan` prints to stderr and whether it failed, for arguments it refuses before it
/// touches the network.
fn refused(arguments: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_bacnetio"))
        .arg("scan")
        .args(arguments)
        .output()
        .unwrap();
    assert!(!output.status.success(), "{arguments:?} was not refused");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn the_command_line_refuses_what_the_server_refuses() {
    for (arguments, said) in [
        (vec!["--network", "0"], "is no network number: 1 to 65534"),
        (
            vec!["--network", "65535"],
            "is no network number: 1 to 65534",
        ),
        (vec!["--range", "1-4194303"], "is no device ID"),
        (
            vec!["--network", "36", "--address", "10.0.0.5"],
            "networks or one address, not both",
        ),
        (
            vec!["--network", "166,0"],
            "0 is no network number: 1 to 65534",
        ),
        (vec!["--network", "166,"], "is no network number"),
        (
            vec!["--network", "175-170"],
            "the networks from 175 to 170 are no range",
        ),
        (
            vec!["--network", "100-164"],
            "65 networks are too many for one search: at most 64",
        ),
        (vec!["--address", "ten"], "is not an IP address or IP:PORT"),
        // the sweep is left out for one network or address: its options are not silently ignored
        (
            vec!["--network", "36", "--subnet", "10.0.0.0/24"],
            "cannot be used with",
        ),
        (
            vec!["--address", "10.0.0.5", "--no-sweep"],
            "cannot be used with",
        ),
    ] {
        let error = refused(&arguments);
        assert!(error.contains(said), "{arguments:?}: {error}");
    }
}

#[tokio::test]
async fn a_routed_network_is_searched_alone_from_the_command_line() {
    let _router = simulated_router(
        48640,
        vec![
            Behind {
                network: 36,
                station: 18,
                instance: 3618,
            },
            Behind {
                network: 37,
                station: 5,
                instance: 3705,
            },
        ],
    )
    .await;
    let connection = connect_via(48641, Some(at(48640))).await.unwrap();
    let adapter = Adapter {
        name: "test".to_string(),
        ip: Ipv4Addr::LOCALHOST,
        prefix_len: 24,
        point_to_point: false,
        description: None,
    };

    // built as `bacnetio scan --network 36 --range 3000-3999` builds it
    let search = Search::checked(Some(3000), Some(3999), vec![36], None, false).unwrap();
    let (sweep, targets) = diagnosis::plan_search_sweep(&search.reach, &adapter, None, true, 48641);
    let report = scan::run_search(&connection.client, WHO_IS_WAIT, targets, &search, &|_| {})
        .await
        .unwrap();
    connection.close().await.unwrap();

    assert_eq!(sweep, Sweep::Networks(vec![36]));
    let found: Vec<u32> = report
        .devices
        .iter()
        .map(|device| device.instance)
        .collect();
    assert_eq!(found, vec![3618]);
    let station = report.devices[0].remote.as_ref().unwrap();
    assert_eq!((station.network, station.mac.clone()), (36, vec![18]));
    assert_eq!(search.reach, Reach::Networks(vec![36]));
}

/// `--network` takes what the network field of the search settings takes.
#[test]
fn the_command_line_takes_a_list_of_networks() {
    let networks = scan::parse_networks("166,170-175").unwrap();
    let search = Search::checked(None, None, networks, None, false).unwrap();
    assert_eq!(
        search.reach,
        Reach::Networks(vec![166, 170, 171, 172, 173, 174, 175])
    );
    assert_eq!(
        scan::parse_networks(" 166 , 170 - 171 "),
        Ok(vec![166, 170, 171])
    );
}

#[test]
fn one_address_is_asked_directly_without_a_sweep() {
    let address = Address::Ip(at(48650));
    let search = Search::checked(None, None, Vec::new(), Some(address), false).unwrap();
    let adapter = Adapter {
        name: "test".to_string(),
        ip: Ipv4Addr::LOCALHOST,
        prefix_len: 24,
        point_to_point: false,
        description: None,
    };
    let (sweep, targets) = diagnosis::plan_search_sweep(&search.reach, &adapter, None, true, 47808);
    assert_eq!(sweep, Sweep::OneAddress(address));
    assert_eq!(targets, vec![at(48650)]);
}
