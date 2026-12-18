//! Stations that fail the way real ones do (`simulated_mstp --fault`), on a pseudo-terminal: what
//! bacnetio says of a station at the wrong speed, one that keeps the token and one that never
//! answers a request (docs/concept-mstp.md).
#![cfg(target_os = "linux")]

mod common;

use std::process::Command;
use std::time::{Duration, Instant};

use bacnetio::address::Address;
use bacnetio::connection::{Connection, Trunk, open_mstp};
use bacnetio::mstp::{self, TokenTiming};
use bacnetio::single_read::{self, Outcome};
use bacnetio::waiting::{Timing, Timings};
use common::pty_trunk::SimulatedTrunk;

const SPEED: u32 = 38_400;
const FAULTY_STATION: &str = "7";
const FAULTY_DEVICE: u32 = 7;

fn failing(fault: &str) -> SimulatedTrunk {
    SimulatedTrunk::start(&[FAULTY_STATION, "--fault", fault])
}

async fn join(simulated: &SimulatedTrunk, timings: Timings) -> Connection {
    let trunk = Trunk {
        port: simulated.terminal.clone(),
        baud: SPEED,
        station: 6,
        // low, so that bacnetio polls the failing station soon
        max_master: 8,
    };
    open_mstp(&trunk, timings).await.unwrap()
}

fn timing(connection: &Connection) -> TokenTiming {
    mstp::token_timing(&connection.client).expect("on a trunk")
}

#[tokio::test]
async fn a_station_at_the_wrong_speed_is_heard_as_damaged_frames_not_as_silence() {
    let simulated = failing("wrong-baud");
    let terminal = simulated.terminal.clone();
    let heard = mstp::listen(
        |baud| mstp::open_receive_only(&terminal, baud),
        &[SPEED],
        Duration::from_millis(800),
    )
    .await
    .unwrap();
    assert_eq!(heard.baud, None);
    assert!(heard.stations.is_empty(), "{:?}", heard.stations);
    assert_eq!(heard.trials[0].frames, 0);
    assert!(heard.trials[0].damaged > 0, "{:?}", heard.trials);
    // the command line says so too, not "nothing was heard"
    let output = Command::new(env!("CARGO_BIN_EXE_bacnetio"))
        .args(["scan", "--baud", "38400", "--mstp", &simulated.terminal])
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        error.contains("only damaged frames were heard") && error.contains("38400 baud"),
        "{error}"
    );
}

#[tokio::test]
async fn a_station_that_keeps_the_token_makes_the_ring_make_it_anew() {
    let simulated = failing("keeps-token");
    let connection = join(&simulated, Timings::default()).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let before = timing(&connection);
    tokio::time::sleep(Duration::from_secs(2)).await;
    let after = timing(&connection);
    connection.close().await.unwrap();
    // every time the station takes the token the line falls silent, and bacnetio makes a token
    assert!(before.token_regenerations >= 2, "{before:?}");
    assert!(
        after.token_regenerations > before.token_regenerations,
        "{before:?} then {after:?}"
    );
    // and it keeps passing the token on: the ring is not stuck
    assert!(after.token_rotations > before.token_rotations, "{after:?}");
}

#[tokio::test]
async fn a_station_that_never_answers_is_reported_as_not_answering() {
    let simulated = failing("no-answer");
    let timings = Timings {
        search: Timing {
            timeout_ms: Some(500),
            retries: Some(1),
        },
        ..Timings::default()
    };
    let connection = join(&simulated, timings).await;
    let client = &connection.client;
    client
        .add_device(FAULTY_DEVICE, &Address::Mstp(7).mac())
        .await
        .unwrap();
    let started = Instant::now();
    let (outcome, _, _) = single_read::read(
        client,
        FAULTY_DEVICE,
        bacnet_types::primitives::ObjectIdentifier::new(
            bacnet_types::enums::ObjectType::DEVICE,
            FAULTY_DEVICE,
        )
        .unwrap(),
        bacnet_types::enums::PropertyIdentifier::OBJECT_NAME,
        None,
        &|_| {},
    )
    .await;
    assert!(
        matches!(&outcome, Outcome::Silent(text) if text.starts_with("no answer (after 2 tries")),
        "{outcome:?}"
    );
    let reading = bacnetio::points::read_device(client, FAULTY_DEVICE).await;
    let error = bacnetio::failure::chain(&reading.expect_err("nothing to read"));
    assert!(error.contains("no answer"), "{error}");
    // the retries ran out; the reading did not hang
    assert!(started.elapsed() < Duration::from_secs(15));
    // the station passes the token back, so the ring goes on without it being made anew
    assert!(timing(&connection).token_rotations > 0);
    connection.close().await.unwrap();
}
