//! The AI proposes a write or a release, the person confirms it in the page
//! (docs/concept-ai-write.md): nothing reaches the simulated plant before the page's write or
//! release route carries the proposal, and every refusal of the concept's section 4.

mod common;

use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use bacnet_objects::analog::{AnalogInputObject, AnalogOutputObject};
use bacnet_objects::traits::BACnetObject;
use bacnet_types::enums::{EngineeringUnits, Segmentation};
use bacnetio::server::{self, AppState};
use common::{call, on_loopback, search, simulated_device};
use serde_json::{Value, json};
use tower::ServiceExt;

const VALVE: &str = "/api/devices/1101/objects/1/1";

fn plant() -> Vec<Box<dyn BACnetObject>> {
    let mut valve = AnalogOutputObject::new(1, "Heating valve", EngineeringUnits::PERCENT).unwrap();
    valve.set_relinquish_default(35.0).unwrap();
    let supply =
        AnalogInputObject::new(1, "Supply air temp", EngineeringUnits::DEGREES_CELSIUS).unwrap();
    vec![Box::new(valve), Box::new(supply)]
}

/// One JSON-RPC request to `/mcp`, as an AI program sends it; the whole answer.
async fn rpc(state: &Arc<AppState>, method: &str, params: Value) -> Value {
    let body = json!({ "jsonrpc": "2.0", "id": 9, "method": method, "params": params });
    let (status, answer) = call(state, Method::POST, "/mcp", &body.to_string()).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

/// A tool's answer: its JSON (or its words), and whether it is marked as an error.
async fn tool(state: &Arc<AppState>, name: &str, arguments: Value) -> (Value, bool) {
    let answer = rpc(
        state,
        "tools/call",
        json!({ "name": name, "arguments": arguments }),
    )
    .await;
    let result = &answer["result"];
    let text = result["content"][0]["text"].as_str().unwrap();
    let content = serde_json::from_str(text).unwrap_or_else(|_| json!(text));
    (content, result["isError"].as_bool().unwrap())
}

async fn refused(state: &Arc<AppState>, name: &str, arguments: Value) -> String {
    let (content, is_error) = tool(state, name, arguments).await;
    assert!(is_error, "{name} is refused: {content}");
    content.as_str().unwrap().to_string()
}

async fn tool_names(state: &Arc<AppState>) -> Vec<String> {
    let answer = rpc(state, "tools/list", json!({})).await;
    answer["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_string())
        .collect()
}

async fn switch(state: &Arc<AppState>, path: &str, on: bool) -> Value {
    let body = json!({ "on": on }).to_string();
    let (status, answer) = call(state, Method::POST, path, &body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

/// bacnetio with AI access on, the AI allowed to propose, and the simulated device found.
async fn ready(local_port: u16, device_port: u16) -> Arc<AppState> {
    let state = on_loopback();
    switch(&state, "/api/ai-access", true).await;
    switch(&state, "/api/ai-access/proposals", true).await;
    let page = json!({ "interface": "127.0.0.1", "port": local_port, "address": format!("127.0.0.1:{device_port}") });
    let scan = search(&state, &page.to_string()).await;
    assert_eq!(scan["devices"][0]["instance"], 1101, "{scan}");
    state
}

fn valve_write(value: Value, priority: u32) -> Value {
    json!({ "device": 1101, "type": 1, "instance": 1, "property": "present-value", "value": value, "priority": priority, "reason": "The room is cold; open the valve." })
}

async fn propose(state: &Arc<AppState>, arguments: Value) -> u64 {
    let (answer, is_error) = tool(state, "propose_write", arguments).await;
    assert!(!is_error, "{answer}");
    assert_eq!(answer["state"], "waiting");
    assert!(
        answer["answer"]
            .as_str()
            .unwrap()
            .starts_with("proposed, waiting for the person")
    );
    answer["id"].as_u64().unwrap()
}

async fn proposal_state(state: &Arc<AppState>, id: u64) -> Value {
    let (answer, is_error) = tool(state, "proposal_state", json!({ "id": id })).await;
    assert!(!is_error, "{answer}");
    answer
}

/// The value at priority 8 as the device has it now.
async fn slot_8(state: &Arc<AppState>) -> Value {
    let (status, object) = call(state, Method::GET, VALVE, "").await;
    assert_eq!(status, StatusCode::OK, "{object}");
    object["priority_array"][7]["value"].clone()
}

#[tokio::test]
async fn the_proposal_tools_exist_only_while_the_switch_is_on() {
    let state = on_loopback();
    switch(&state, "/api/ai-access", true).await;
    let (_, view) = call(&state, Method::GET, "/api/ai-access", "").await;
    assert_eq!(view["may_propose"], false, "off by default");
    let names = tool_names(&state).await;
    assert!(names.contains(&"status".to_string()));
    assert!(
        !names.iter().any(|name| name.starts_with("propos")),
        "{names:?}"
    );
    let words = refused(&state, "propose_write", valve_write(json!("80"), 8)).await;
    assert!(words.contains("may not propose writes"), "{words}");
    assert!(state_has_no_proposal(&state).await);

    switch(&state, "/api/ai-access/proposals", true).await;
    let names = tool_names(&state).await;
    for name in ["propose_write", "propose_release", "proposal_state"] {
        assert!(names.contains(&name.to_string()), "{names:?}");
    }
    // AI access off takes them away again, whatever the second switch says
    switch(&state, "/api/ai-access", false).await;
    switch(&state, "/api/ai-access", true).await;
    switch(&state, "/api/ai-access/proposals", false).await;
    assert!(
        !tool_names(&state)
            .await
            .iter()
            .any(|name| name.starts_with("propos"))
    );
}

async fn state_has_no_proposal(state: &Arc<AppState>) -> bool {
    let (_, view) = call(state, Method::GET, "/api/ai-access", "").await;
    view["proposals"].as_array().unwrap().is_empty()
}

#[tokio::test]
async fn the_switch_is_kept_over_a_restart() {
    let dir = std::env::temp_dir().join(format!("bacnetio-ai-write-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = Arc::new(AppState::with_data_dir(dir.clone()).unwrap());
    switch(&state, "/api/ai-access", true).await;
    switch(&state, "/api/ai-access/proposals", true).await;
    let again = Arc::new(AppState::with_data_dir(dir.clone()).unwrap());
    let (_, view) = call(&again, Method::GET, "/api/ai-access", "").await;
    assert_eq!(view["on"], true);
    assert_eq!(view["may_propose"], true);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The heart of it: a proposal writes nothing; only the page's write with the proposal's id does,
/// logged as proposed by the AI, and the AI learns the outcome.
#[tokio::test]
async fn nothing_is_written_until_the_page_confirms() {
    let _device = simulated_device(1101, "AHU-11", 48_951, Segmentation::BOTH, plant()).await;
    let state = ready(48_950, 48_951).await;

    let id = propose(&state, valve_write(json!(80), 8)).await;
    assert_eq!(proposal_state(&state, id).await["state"], "waiting");
    let (_, view) = call(&state, Method::GET, "/api/ai-access", "").await;
    let waiting = &view["proposals"][0];
    assert_eq!(waiting["id"], id);
    assert_eq!(waiting["value"], "80");
    assert_eq!(waiting["priority"], 8);
    assert_eq!(waiting["name"], "Heating valve");
    assert_eq!(waiting["reason"], "The room is cold; open the valve.");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(slot_8(&state).await, Value::Null, "not written by the AI");
    let (_, log) = call(&state, Method::GET, "/api/log", "").await;
    assert!(log.as_array().unwrap().is_empty(), "{log}");

    // the page confirms something else than what was proposed: refused, nothing written
    let other = json!({ "value": "90", "priority": 8, "proposal": id }).to_string();
    let (status, _) = call(&state, Method::POST, &format!("{VALVE}/write"), &other).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(slot_8(&state).await, Value::Null);

    let confirm = json!({ "value": "80", "priority": 8, "proposal": id }).to_string();
    let (status, object) = call(&state, Method::POST, &format!("{VALVE}/write"), &confirm).await;
    assert_eq!(status, StatusCode::OK, "{object}");
    assert!(slot_8(&state).await.as_str().unwrap().starts_with("80"));
    assert_eq!(proposal_state(&state, id).await["state"], "written");
    let (_, log) = call(&state, Method::GET, "/api/log", "").await;
    assert_eq!(log[0]["proposed_by_ai"], true, "{log}");
    let (_, held) = call(&state, Method::GET, "/api/held", "").await;
    assert_eq!(held[0]["priority"], 8, "held by you like any other");
    let (_, view) = call(&state, Method::GET, "/api/ai-access", "").await;
    assert!(view["proposals"].as_array().unwrap().is_empty());
    let decided = view["calls"]
        .as_array()
        .unwrap()
        .iter()
        .any(|call| call["tool"] == "propose_write" && call["decision"] == "written");
    assert!(decided, "What the AI did shows the decision: {view}");

    // a second confirmation of the same proposal is refused
    let (status, _) = call(&state, Method::POST, &format!("{VALVE}/write"), &confirm).await;
    assert_eq!(status, StatusCode::CONFLICT);

    // the release, proposed and declined: the value stays
    let release = json!({ "device": 1101, "type": 1, "instance": 1, "priority": 8 });
    let (answer, is_error) = tool(&state, "propose_release", release.clone()).await;
    assert!(!is_error, "{answer}");
    let declined = answer["id"].as_u64().unwrap();
    let (status, _) = call(
        &state,
        Method::POST,
        &format!("/api/ai-proposals/{declined}/decline"),
        "",
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(proposal_state(&state, declined).await["state"], "declined");
    assert!(slot_8(&state).await.as_str().unwrap().starts_with("80"));

    // proposed again and confirmed: released
    let (answer, _) = tool(&state, "propose_release", release).await;
    let id = answer["id"].as_u64().unwrap();
    let body = json!({ "priority": 8, "proposal": id }).to_string();
    let (status, object) = call(&state, Method::POST, &format!("{VALVE}/release"), &body).await;
    assert_eq!(status, StatusCode::OK, "{object}");
    assert_eq!(slot_8(&state).await, Value::Null);
    assert_eq!(proposal_state(&state, id).await["state"], "written");
}

/// Section 4 of the concept: what the server refuses.
#[tokio::test]
async fn proposals_are_checked_like_a_write_from_the_page() {
    let _device = simulated_device(1101, "AHU-11", 48_953, Segmentation::BOTH, plant()).await;
    let state = ready(48_952, 48_953).await;

    let words = refused(&state, "propose_write", valve_write(json!("warm"), 8)).await;
    assert!(words.contains("warm"), "a value of the wrong type: {words}");
    for priority in [0, 17] {
        let words = refused(&state, "propose_write", valve_write(json!(50), priority)).await;
        assert!(words.contains("priority"), "{words}");
    }
    let mut missing = valve_write(json!(50), 8);
    missing["instance"] = json!(9);
    refused(&state, "propose_write", missing).await;
    let mut input = valve_write(json!(50), 8);
    input["type"] = json!(0);
    let words = refused(&state, "propose_write", input).await;
    assert!(words.contains("no priority array"), "not writable: {words}");
    let mut property = valve_write(json!(50), 8);
    property["property"] = json!("object-name");
    let words = refused(&state, "propose_write", property).await;
    assert!(words.contains("only the present value"), "{words}");
    let mut no_reason = valve_write(json!(50), 8);
    no_reason["reason"] = json!("");
    refused(&state, "propose_write", no_reason).await;
    // nothing else the tools do not name: no many points, no restart, no clock
    let mut more = valve_write(json!(50), 8);
    more["points"] = json!([1, 2]);
    refused(&state, "propose_write", more).await;
    for name in [
        "restart",
        "set_clock",
        "acknowledge",
        "write",
        "confirm_proposal",
    ] {
        let answer = rpc(
            &state,
            "tools/call",
            json!({ "name": name, "arguments": {} }),
        )
        .await;
        assert!(answer.get("error").is_some(), "no tool {name}: {answer}");
    }
    assert!(state_has_no_proposal(&state).await);

    // at most 5 wait
    for value in 1..=5 {
        propose(&state, valve_write(json!(value * 10), 8)).await;
    }
    let words = refused(&state, "propose_write", valve_write(json!(60), 8)).await;
    assert!(words.contains("5 proposals wait"), "{words}");
    let (_, view) = call(&state, Method::GET, "/api/ai-access", "").await;
    assert_eq!(view["proposals"].as_array().unwrap().len(), 5);

    // switched off, the waiting ones lapse and cannot be confirmed any more
    switch(&state, "/api/ai-access/proposals", false).await;
    assert!(state_has_no_proposal(&state).await);
    let confirm = json!({ "value": "10", "priority": 8, "proposal": 1 }).to_string();
    let (status, _) = call(&state, Method::POST, &format!("{VALVE}/write"), &confirm).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(slot_8(&state).await, Value::Null);
}

/// After a restart an id the AI kept from the run before names no proposal of this run.
#[tokio::test]
async fn an_id_of_an_earlier_run_names_no_proposal() {
    let _device = simulated_device(1101, "AHU-11", 48_957, Segmentation::BOTH, plant()).await;
    let before = ready(48_956, 48_957).await;
    let old_id = propose(&before, valve_write(json!(60), 8)).await;
    drop(before);
    let after = ready(48_958, 48_957).await;
    let new_id = propose(&after, valve_write(json!(60), 8)).await;
    assert_ne!(new_id, old_id);
    let words = refused(&after, "proposal_state", json!({ "id": old_id })).await;
    assert!(words.contains("there is no proposal"), "{words}");
    assert_eq!(proposal_state(&after, new_id).await["state"], "waiting");
}

#[tokio::test]
async fn a_proposal_lapses_after_ten_minutes() {
    let _device = simulated_device(1101, "AHU-11", 48_955, Segmentation::BOTH, plant()).await;
    let state = ready(48_954, 48_955).await;
    let id = propose(&state, valve_write(json!(70), 8)).await;
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(9 * 60)).await;
    assert_eq!(proposal_state(&state, id).await["state"], "waiting");
    tokio::time::advance(Duration::from_secs(60)).await;
    assert_eq!(proposal_state(&state, id).await["state"], "lapsed");
    assert!(state_has_no_proposal(&state).await);
    let confirm = json!({ "value": "70", "priority": 8, "proposal": id }).to_string();
    let (status, _) = call(&state, Method::POST, &format!("{VALVE}/write"), &confirm).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (_, log) = call(&state, Method::GET, "/api/log", "").await;
    assert!(log.as_array().unwrap().is_empty(), "{log}");
}

/// Only BACnetIO's own page confirms: not through `/mcp`, not from a page elsewhere, not from a
/// program that sends no `Origin` (as an AI program does).
#[tokio::test]
async fn a_confirmation_comes_only_from_the_page() {
    let mut state = AppState::default();
    state.web_address = Some(std::net::SocketAddr::from(([127, 0, 0, 1], 18097)));
    let app = server::router(Arc::new(state));
    let send = |path: &'static str, body: Value, origin: Option<&'static str>| {
        let mut request = Request::builder()
            .method(Method::POST)
            .uri(path)
            .header("host", "127.0.0.1:18097")
            .header("content-type", "application/json");
        if let Some(origin) = origin {
            request = request.header("origin", origin);
        }
        let app = app.clone();
        async move {
            let request = request.body(Body::from(body.to_string())).unwrap();
            let response = app.oneshot(request).await.unwrap();
            let status = response.status();
            let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
            (status, String::from_utf8_lossy(&bytes).to_string())
        }
    };
    let confirm = json!({ "value": "80", "priority": 8, "proposal": 1 });
    let path = "/api/devices/1101/objects/1/1/write";
    let (status, _) = send(path, confirm.clone(), Some("http://evil.example")).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "from a page elsewhere");
    let (status, words) = send(path, confirm.clone(), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "without Origin: {words}");
    assert!(words.contains("only in BACnetIO's page"), "{words}");
    let release = json!({ "priority": 8, "proposal": 1 });
    let (status, _) = send("/api/devices/1101/objects/1/1/release", release, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = send("/api/ai-proposals/1/decline", json!({}), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // nor can a program outside the page switch AI access on or let the AI propose; switching
    // either off is always allowed
    let on = json!({ "on": true });
    let (status, words) = send("/api/ai-access", on.clone(), None).await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "access on without Origin: {words}"
    );
    assert!(words.contains("only in BACnetIO's page"), "{words}");
    let (status, _) = send("/api/ai-access", on.clone(), Some("http://evil.example")).await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "access on from a page elsewhere"
    );
    let (status, words) = send("/api/ai-access", on.clone(), Some("http://127.0.0.1:18097")).await;
    assert_eq!(status, StatusCode::OK, "access on from the page: {words}");
    let (status, _) = send("/api/ai-access", json!({ "on": false }), None).await;
    assert_eq!(status, StatusCode::OK, "access off from anywhere");
    let (status, words) = send("/api/ai-access/proposals", on.clone(), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "on without Origin: {words}");
    let (status, _) = send(
        "/api/ai-access/proposals",
        on.clone(),
        Some("http://evil.example"),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "on from a page elsewhere");
    let (status, _) = send("/api/ai-access/proposals", json!({ "on": false }), None).await;
    assert_eq!(status, StatusCode::OK, "off from anywhere");
    let (status, words) = send(
        "/api/ai-access/proposals",
        on,
        Some("http://127.0.0.1:18097"),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "on from the page: {words}");
    // from the page it passes the check, and is refused as the AI may not propose
    let (status, words) = send(path, confirm, Some("http://127.0.0.1:18097")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{words}");

    // `/mcp` knows no method and no tool that confirms
    let rpc =
        json!({ "jsonrpc": "2.0", "id": 1, "method": "proposals/confirm", "params": { "id": 1 } });
    let (status, answer) = send("/mcp", rpc, None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(answer.contains("no method"), "{answer}");
}
