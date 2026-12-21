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
    // SAFETY: this file has one test, so nothing else reads the environment meanwhile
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

#[tokio::test]
async fn a_pulled_adapter_is_told_closed_and_the_way_back_is_listening() {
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
