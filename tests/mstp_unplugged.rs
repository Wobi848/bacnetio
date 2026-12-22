//! The USB adapter pulled out while bacnetio is on a trunk (docs/concept-mstp.md, "The adapter is
//! pulled out"), on a pseudo-terminal whose far end goes away with the simulator. Linux only.
#![cfg(target_os = "linux")]

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use bacnetio::server::{self, AppState};
use common::pty_trunk::SimulatedTrunk;
use serde_json::{Value, json};
use tower::ServiceExt;

async fn call(
    state: &Arc<AppState>,
    method: Method,
    path: &str,
    body: Value,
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

/// Until `check` holds for what `path` answers, at most `wait`.
async fn until(
    state: &Arc<AppState>,
    path: &str,
    wait: Duration,
    check: impl Fn(&Value) -> bool,
) -> Value {
    let deadline = Instant::now() + wait;
    loop {
        let (_, body) = call(state, Method::GET, path, Value::Null).await;
        if check(&body) || Instant::now() >= deadline {
            return body;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// How many descriptors of this process lead to `terminal`.
fn open_ends(terminal: &str) -> usize {
    std::fs::read_dir("/proc/self/fd")
        .unwrap()
        .filter_map(|entry| std::fs::read_link(entry.ok()?.path()).ok())
        .filter(|target| target.to_str() == Some(terminal))
        .count()
}

async fn join(state: &Arc<AppState>, simulated: &SimulatedTrunk) {
    // SAFETY: the tests take turns (`ONE_AT_A_TIME`), so nothing else reads the environment meanwhile
    unsafe { std::env::set_var("BACNETIO_TEST_SERIAL", &simulated.terminal) };
    let port = json!({ "port": simulated.terminal, "baud": 38400 });
    let (status, heard) = call(state, Method::POST, "/api/mstp/listen", port).await;
    assert_eq!(status, StatusCode::OK, "{heard}");
    let search =
        json!({ "port": simulated.terminal, "baud": 38400, "station": heard["proposed_station"] });
    let (status, body) = call(state, Method::POST, "/api/mstp/search", search).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{body}");
    until(state, "/api/scan", Duration::from_secs(30), |scan| {
        scan["state"] != "running"
    })
    .await;
}

/// The tests set the environment for the port they join: one at a time.
static ONE_AT_A_TIME: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn a_pulled_adapter_is_told_closed_and_the_way_back_is_listening() {
    let _one = ONE_AT_A_TIME.lock().await;
    let mut state = AppState::default();
    state.loopback = true;
    let state = Arc::new(state);
    let first = SimulatedTrunk::start(&["5"]);
    join(&state, &first).await;
    let (_, trunk) = call(&state, Method::GET, "/api/mstp/trunk", Value::Null).await;
    assert_eq!(trunk["port"], first.terminal);
    assert_eq!(trunk["adapter_lost"], false, "{trunk}");
    assert!(
        open_ends(&first.terminal) > 0,
        "the port is open while joined"
    );

    let terminal = first.terminal.clone();
    drop(first);
    let trunk = until(
        &state,
        "/api/mstp/trunk",
        Duration::from_secs(10),
        |trunk| trunk["adapter_lost"] == true,
    )
    .await;
    assert_eq!(trunk["adapter_lost"], true, "{trunk}");
    // the old fields stay, the timing of a trunk that is not there does not
    assert_eq!(trunk["port"], terminal);
    assert_eq!(trunk["baud"], 38400);
    assert!(trunk["timing"].is_null(), "{trunk}");
    assert_eq!(open_ends(&terminal), 0, "the dead port is closed");

    // requests fail at once and name the cause
    let begun = Instant::now();
    let (status, body) = call(&state, Method::GET, "/api/devices/2005/points", Value::Null).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    let error = body["error"].as_str().unwrap();
    assert!(
        error.contains("adapter") && error.contains(&terminal),
        "{error}"
    );
    assert!(begun.elapsed() < Duration::from_secs(2));
    let (_, log) = call(&state, Method::GET, "/api/log", Value::Null).await;
    assert!(
        log.to_string().contains("adapter"),
        "the log tells it: {log}"
    );

    // bacnetio never joins again by itself: after the way back, listening comes first
    let search = json!({ "port": terminal, "baud": 38400, "station": 6 });
    let (status, body) = call(&state, Method::POST, "/api/mstp/search", search).await;
    assert!(
        status == StatusCode::CONFLICT || status == StatusCode::BAD_REQUEST,
        "{body}"
    );

    // the adapter comes back under another name: listen, join, and the loss is over
    let second = SimulatedTrunk::start(&["5"]);
    join(&state, &second).await;
    let (_, trunk) = call(&state, Method::GET, "/api/mstp/trunk", Value::Null).await;
    assert_eq!(trunk["port"], second.terminal);
    assert_eq!(trunk["adapter_lost"], false, "{trunk}");

    // the way back clears the loss without a port to close
    drop(second);
    until(
        &state,
        "/api/mstp/trunk",
        Duration::from_secs(10),
        |trunk| trunk["adapter_lost"] == true,
    )
    .await;
    let (status, _) = call(&state, Method::POST, "/api/mstp/leave", Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, trunk) = call(&state, Method::GET, "/api/mstp/trunk", Value::Null).await;
    assert!(trunk.is_null(), "{trunk}");
}

fn samples(recording: &Value) -> Vec<Value> {
    recording["points"][0]["samples"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

#[tokio::test]
async fn a_recording_shows_the_outage_as_a_gap_and_goes_on_after_joining_again() {
    let _one = ONE_AT_A_TIME.lock().await;
    let folder = std::env::temp_dir().join(format!("bacnetio-unplugged-{}", std::process::id()));
    let mut state = AppState::with_data_dir(folder.clone()).unwrap();
    state.loopback = true;
    let state = Arc::new(state);
    let first = SimulatedTrunk::start(&["5"]);
    join(&state, &first).await;
    let point = json!({ "device": 2005, "type": 0, "instance": 1 });
    let (status, body) = call(&state, Method::POST, "/api/recording/points", point).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // a point by its change reports: its value comes once at the start, then only when it changes
    let by_reports = json!({ "device": 2005, "type": 1, "instance": 1 });
    let (status, body) = call(
        &state,
        Method::POST,
        "/api/recording/points",
        by_reports.clone(),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let mut mode = by_reports;
    mode["mode"] = json!("cov");
    let (status, body) = call(&state, Method::POST, "/api/recording/mode", mode).await;
    assert!(status.is_success(), "{body}");
    let (status, body) = call(
        &state,
        Method::POST,
        "/api/recording/start",
        json!({ "interval_s": 1 }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // the first round is saved by itself: only from the second on does the loss have to save
    let values = |body: &Value| {
        samples(body)
            .iter()
            .filter(|sample| !sample[1].is_null())
            .count()
    };
    let recorded = until(&state, "/api/recording", Duration::from_secs(10), |body| {
        values(body) >= 2
    })
    .await;
    assert!(values(&recorded) >= 2, "{recorded}");
    // a subscription of this connection must not outlive it
    state.watch.lock().unwrap().subscribed(
        2005,
        bacnet_types::primitives::ObjectIdentifier::new(
            bacnet_types::enums::ObjectType::ANALOG_INPUT,
            1,
        )
        .unwrap(),
        Instant::now(),
    );

    drop(first);
    let recorded = until(&state, "/api/recording", Duration::from_secs(15), |body| {
        samples(body).iter().any(|sample| sample[1].is_null())
    })
    .await;
    assert!(
        samples(&recorded).iter().any(|sample| sample[1].is_null()),
        "the outage shows as a gap: {recorded}"
    );
    // the last values before the adapter went are on disk at once, not a minute later
    let saved = std::fs::read_to_string(folder.join("recording-utc.csv")).unwrap();
    // the first column after the time is the point that `values` counts
    let saved_values = saved
        .lines()
        .skip(1)
        .filter(|line| line.split(';').nth(1).is_some_and(|cell| !cell.is_empty()))
        .count();
    assert!(
        saved_values >= values(&recorded),
        "every value from before the loss: {saved}"
    );

    // the way back (listening) does not end the gaps: the adapter is still gone
    let (status, _) = call(&state, Method::POST, "/api/mstp/leave", Value::Null).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let before = samples(&recorded).len();
    let recorded = until(&state, "/api/recording", Duration::from_secs(10), |body| {
        samples(body).len() > before + 1
    })
    .await;
    assert!(
        samples(&recorded).len() > before + 1,
        "gaps go on being recorded: {recorded}"
    );
    assert!(
        samples(&recorded)[before..]
            .iter()
            .all(|sample| sample[1].is_null()),
        "gaps while listening: {recorded}"
    );

    // joined again, the recording goes on with values
    let second = SimulatedTrunk::start(&["5"]);
    join(&state, &second).await;
    let after = samples(&recorded).len();
    let recorded = until(&state, "/api/recording", Duration::from_secs(15), |body| {
        samples(body)[after..]
            .iter()
            .any(|sample| !sample[1].is_null())
    })
    .await;
    assert!(
        samples(&recorded)[after..]
            .iter()
            .any(|sample| !sample[1].is_null()),
        "{recorded}"
    );
    // the device reports nothing by itself: the value after the last gap is read anew
    let by_reports = recorded["points"][1]["samples"].as_array().unwrap();
    assert_ne!(recorded["points"][1]["cov_refused"], true, "{recorded}");
    let last_gap = by_reports.iter().rposition(|sample| sample[1].is_null());
    assert!(
        last_gap.is_some_and(|gap| gap + 1 < by_reports.len()),
        "the point by change reports has a value again: {by_reports:?}"
    );
    let object = bacnet_types::primitives::ObjectIdentifier::new(
        bacnet_types::enums::ObjectType::ANALOG_INPUT,
        1,
    )
    .unwrap();
    assert!(
        state
            .watch
            .lock()
            .unwrap()
            .needs_subscription(2005, object, Instant::now()),
        "a new connection subscribes anew"
    );
    call(&state, Method::POST, "/api/recording/stop", Value::Null).await;
    let _ = std::fs::remove_dir_all(&folder);
}
