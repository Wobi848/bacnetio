//! The HTTP API: answers that need no BACnet connection, and requests sent by hand to a simulated
//! device on loopback.

mod common;

use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use bacnet_objects::binary::BinaryValueObject;
use bacnet_objects::traits::BACnetObject;
use bacnet_types::enums::Segmentation;
use bacnetio::server::{self, AppState};
use common::simulated_device;
use serde_json::Value;
use tower::ServiceExt;

async fn call(method: Method, path: &str, body: &str) -> (StatusCode, Value) {
    call_on(&Arc::new(AppState::default()), method, path, body).await
}

async fn call_on(
    state: &Arc<AppState>,
    method: Method,
    path: &str,
    body: &str,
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

#[tokio::test]
async fn adapters_are_listed() {
    let (status, body) = call(Method::GET, "/api/adapters", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.is_array());
}

/// The browser tests' state, where the loopback interface counts as an adapter.
fn with_loopback() -> Arc<AppState> {
    let mut state = AppState::default();
    state.loopback = true;
    Arc::new(state)
}

#[tokio::test]
async fn the_adapter_that_reaches_an_address_is_named() {
    let state = with_loopback();
    for to in ["127.0.0.1", "127.0.0.0%2F29", "127.0.0.1:47809"] {
        let path = format!("/api/adapters/route?to={to}");
        let (status, body) = call_on(&state, Method::GET, &path, "").await;
        assert_eq!(status, StatusCode::OK, "{to}: {body}");
        assert_eq!(body["ip"], "127.0.0.1", "{to}");
        assert!(body["name"].as_str().is_some_and(|name| !name.is_empty()));
    }
    // without loopback in the list, no adapter has that address
    let (status, body) = call(Method::GET, "/api/adapters/route?to=127.0.0.1", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, Value::Null);
}

#[tokio::test]
async fn a_route_to_something_else_than_an_address_is_refused_in_words() {
    for (query, expected) in [
        ("", "give an IP address"),
        ("?to=192.168.10", "is not an IP address or IP:PORT"),
        ("?to=192.168.10.0%2F33", "is not a subnet"),
        ("?to=0.0.0.0", "is no address to send to"),
    ] {
        let path = format!("/api/adapters/route{query}");
        let (status, body) = call(Method::GET, &path, "").await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
        assert!(
            body["error"]
                .as_str()
                .unwrap_or_default()
                .contains(expected),
            "{query}: {body}"
        );
    }
}

#[tokio::test]
async fn scan_is_idle_at_start() {
    let (status, body) = call(Method::GET, "/api/scan", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["state"], "idle");
}

#[tokio::test]
async fn reading_before_a_scan_asks_for_one() {
    let (status, body) = call(Method::GET, "/api/devices/1/points", "").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"], "search for devices first");
}

/// The plant view comes from the last reading's object list, so it needs that reading.
#[tokio::test]
async fn the_plant_view_asks_for_the_points_first() {
    let (status, body) = call(Method::GET, "/api/devices/1/structure", "").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"], "read the device's points first");
}

#[tokio::test]
async fn no_last_reading_before_one() {
    let (status, body) = call(Method::GET, "/api/devices/1/points/last", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, Value::Null);
}

/// A site file says when its points were read; one stored before has no time, and none is made up.
#[tokio::test]
async fn remembered_points_keep_the_time_they_were_read() {
    let state = Arc::new(AppState::default());
    let site = r#"{"scan":{"state":"done","devices":[]},"points":{
        "1":{"points":[{"type":0,"instance":1}],"read_ms":1700000000000},
        "2":{"points":[{"type":0,"instance":1}]}}}"#;
    let (status, _) = call_on(&state, Method::POST, "/api/site.json", site).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let get = |path: &'static str| call_on(&state, Method::GET, path, "");
    let (_, read) = get("/api/devices/1/points/last").await;
    assert_eq!(read["read_ms"], 1_700_000_000_000_u64);
    let (_, unknown) = get("/api/devices/2/points/last").await;
    assert_eq!(unknown["points"][0]["instance"], 1);
    assert!(unknown.get("read_ms").is_none());
    let (_, all) = get("/api/site/points").await;
    assert_eq!(all["1"]["read_ms"], 1_700_000_000_000_u64);
    assert!(all["2"].get("read_ms").is_none());
}

/// A file of another program, or one cut off, is refused in the API's own words (a JSON answer the
/// page can translate), not with the web framework's plain text.
#[tokio::test]
async fn a_foreign_site_file_is_refused_in_words() {
    for file in ["[1,2]", "null", r#"{"devices":"x"}"#, "{not json", ""] {
        let (status, body) = call(Method::POST, "/api/site.json", file).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{file}");
        assert_eq!(body["error"], "this is not a bacnetio site file", "{file}");
    }
}

/// A file over the limit is refused in the API's form too, with the limit named, not with the
/// framework's plain text.
#[tokio::test]
async fn a_site_file_over_the_limit_is_refused_in_words() {
    let file = " ".repeat(64 * 1024 * 1024 + 1);
    let (status, body) = call(Method::POST, "/api/site.json", &file).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(body["error"], "the site file is too large: more than 64 MB");
}

#[tokio::test]
async fn bad_input_is_refused_in_words() {
    let path = "/api/devices/1/objects/1/1/write";
    let (status, body) = call(Method::POST, path, r#"{"value":"warm","priority":8}"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "\"warm\" is not a number");

    let (status, body) = call(Method::POST, path, r#"{"value":"1","priority":17}"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "priority 17 is not between 1 and 16");

    let (status, _) = call(Method::POST, "/api/scan", r#"{"bbmd":"nowhere"}"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// The pause between the requests of an object list scan is checked at the server, and the
/// device must be one of the site.
#[tokio::test]
async fn an_object_list_scan_takes_a_sane_pause_and_a_known_device() {
    let path = "/api/devices/1/object-list";
    let (status, body) = call(Method::POST, path, r#"{"pause_ms":20000}"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["error"],
        "the pause between requests is 0 to 10000 ms, not 20000"
    );
    let (status, body) = call(Method::POST, path, r#"{"pause_ms":0}"#).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "device 1 is not in this site");
    let (status, body) = call(Method::GET, path, "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["state"], "idle");
    let (status, _) = call(Method::POST, &format!("{path}/stop"), "").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn nothing_is_held_at_start() {
    let (status, body) = call(Method::GET, "/api/held", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, Value::Array(Vec::new()));
}

#[tokio::test]
async fn a_recording_needs_points_and_a_sane_interval() {
    let (status, body) = call(Method::GET, "/api/recording", "").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["running"], false);
    assert_eq!(body["points"], Value::Array(Vec::new()));

    let (status, _) = call(Method::POST, "/api/recording/start", r#"{"interval_s":0}"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, body) = call(Method::POST, "/api/recording/start", r#"{"interval_s":10}"#).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"], "add a point to the recording first");
}

#[tokio::test]
async fn a_bad_subnet_is_refused_without_starting_a_scan() {
    let state = Arc::new(AppState::default());
    let request = |method: Method, path: &str, body: &str| {
        Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let refused = server::router(Arc::clone(&state))
        .oneshot(request(
            Method::POST,
            "/api/scan",
            r#"{"subnet":"192.168.10.0"}"#,
        ))
        .await
        .unwrap();
    assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
    let scan = server::router(state)
        .oneshot(request(Method::GET, "/api/scan", ""))
        .await
        .unwrap();
    let bytes = to_bytes(scan.into_body(), usize::MAX).await.unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["state"], "idle");
}

/// A page elsewhere must not reach the plant through bacnetio, neither directly (its `Origin`)
/// nor by DNS rebinding (its name as `Host`).
#[tokio::test]
async fn foreign_pages_are_refused() {
    let mut state = AppState::default();
    state.web_address = Some(std::net::SocketAddr::from(([127, 0, 0, 1], 18099)));
    let app = server::router(Arc::new(state));
    let write = |host: &'static str, origin: Option<&'static str>| {
        let mut request = Request::builder()
            .method(Method::POST)
            .uri("/api/devices/1/objects/1/1/write")
            .header("host", host)
            .header("content-type", "application/json");
        if let Some(origin) = origin {
            request = request.header("origin", origin);
        }
        request
            .body(Body::from(r#"{"value":"warm","priority":8}"#))
            .unwrap()
    };
    let status = |request: Request<Body>| {
        let app = app.clone();
        async move { app.oneshot(request).await.unwrap().status() }
    };
    let rebinding = write("evil.example:18099", Some("http://evil.example:18099"));
    assert_eq!(status(rebinding).await, StatusCode::FORBIDDEN);
    let foreign_origin = write("127.0.0.1:18099", Some("http://evil.example"));
    assert_eq!(status(foreign_origin).await, StatusCode::FORBIDDEN);
    // our own page gets through the guard and on to the check of the value
    let own = write("127.0.0.1:18099", Some("http://127.0.0.1:18099"));
    assert_eq!(status(own).await, StatusCode::BAD_REQUEST);
}

/// The MCP endpoint sits behind the same guard: a page elsewhere cannot read the plant through it,
/// an AI program on this computer (no `Origin`) can.
#[tokio::test]
async fn foreign_pages_cannot_reach_the_mcp_endpoint() {
    let mut state = AppState::default();
    state.web_address = Some(std::net::SocketAddr::from(([127, 0, 0, 1], 18098)));
    let app = server::router(Arc::new(state));
    let send = |method: Method,
                path: &'static str,
                body: &'static str,
                host: &'static str,
                origin: Option<&'static str>| {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header("host", host)
            .header("content-type", "application/json");
        if let Some(origin) = origin {
            request = request.header("origin", origin);
        }
        let app = app.clone();
        async move {
            let request = request.body(Body::from(body)).unwrap();
            let response = app.oneshot(request).await.unwrap();
            let status = response.status();
            let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
            (
                status,
                serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null),
            )
        }
    };
    let own = "127.0.0.1:18098";
    let ping = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    let mcp = |host, origin| send(Method::POST, "/mcp", ping, host, origin);
    assert_eq!(
        mcp(own, Some("http://evil.example")).await.0,
        StatusCode::FORBIDDEN
    );
    // a sandboxed page, a plugin's among them, sends Origin: null
    assert_eq!(mcp(own, Some("null")).await.0, StatusCode::FORBIDDEN);
    assert_eq!(
        mcp("evil.example:18098", None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(mcp(own, None).await.0, StatusCode::OK);
    assert_eq!(
        send(Method::GET, "/mcp", "", own, None).await.0,
        StatusCode::METHOD_NOT_ALLOWED
    );

    let switch_on = r#"{"on":true}"#;
    for origin in ["http://evil.example", "null"] {
        let (status, _) = send(Method::POST, "/api/ai-access", switch_on, own, Some(origin)).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{origin}");
    }
    let (status, access) = send(Method::GET, "/api/ai-access", "", own, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(access["on"], false, "the switch stays off");
}

#[tokio::test]
async fn the_program_to_connect_an_ai_is_known_without_a_data_folder() {
    // a server without a data folder is the one of the tests: current_exe() is known there too
    let (status, access) = call(Method::GET, "/api/ai-access", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(access["connect"]["program"].is_string(), "{access}");
    assert!(access["connect"]["data_dir"].is_null());
}

#[cfg(not(target_os = "android"))]
#[tokio::test]
async fn serial_ports_are_listed() {
    let (status, body) = call(Method::GET, "/api/serial-ports", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.is_array());
}

#[cfg(not(target_os = "android"))]
#[tokio::test]
async fn listening_opens_only_a_listed_port_at_an_mstp_speed() {
    // a file is no serial port: the name would otherwise be opened as one
    let (status, body) = call(
        Method::POST,
        "/api/mstp/listen",
        r#"{"port":"/etc/passwd"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("not a serial port"),
        "{body}"
    );
}

/// The Excel files (docs/concept-excel.md): a workbook even of an empty list, heads checked at the
/// border, and a device's points only after reading them.
#[tokio::test]
async fn excel_files_check_what_the_page_sends() {
    let request = |path: &str| Request::builder().uri(path).body(Body::empty()).unwrap();
    let app = || server::router(Arc::new(AppState::default()));
    let answer = app()
        .oneshot(request(
            "/api/devices.xlsx?heads=%7B%22Device%20ID%22%3A%22Ger%C3%A4te-ID%22%7D&title=Site",
        ))
        .await
        .unwrap();
    assert_eq!(answer.status(), StatusCode::OK);
    let bytes = to_bytes(answer.into_body(), usize::MAX).await.unwrap();
    assert_eq!(&bytes[..2], b"PK", "an xlsx file is a zip");
    let (status, _) = call(Method::GET, "/api/devices.xlsx?heads=nonsense", "").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let long = "x".repeat(400);
    let (status, _) = call(Method::GET, &format!("/api/log.xlsx?title={long}"), "").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, body) = call(Method::GET, "/api/devices/1/points.xlsx", "").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"], "read the device's points first");
    let (status, _) = call(Method::GET, "/api/site.xlsx", "").await;
    assert_eq!(status, StatusCode::CONFLICT);
}

const READ_ONE: &str = "/api/devices/1920/read-property";

/// One ReadProperty by hand tells a value from a refusal and from silence, with the time each took,
/// and every one of them is in the device's request log.
#[tokio::test]
async fn one_read_property_by_hand_says_what_the_device_did() {
    let flag = BinaryValueObject::new(1, "Flag").unwrap();
    let objects: Vec<Box<dyn BACnetObject>> = vec![Box::new(flag)];
    let mut device = simulated_device(1920, "Boiler", 48700, Segmentation::BOTH, objects).await;
    let mut state = AppState::default();
    state.loopback = true;
    let state = Arc::new(state);
    let (status, found) = call_on(
        &state,
        Method::POST,
        "/api/devices/locate",
        r#"{"interface":"127.0.0.1","port":48701,"address":"127.0.0.1:48700","timeout_ms":500,"retries":0}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{found}");
    let read = |body: &'static str| {
        let state = Arc::clone(&state);
        async move {
            let (status, answer) = call_on(&state, Method::POST, READ_ONE, body).await;
            assert_eq!(status, StatusCode::OK, "{answer}");
            answer
        }
    };

    let name = read(r#"{"type":8,"instance":1920,"property":"object-name"}"#).await;
    let by_number = read(r#"{"type":8,"instance":1920,"property":"77"}"#).await;
    // entry 0 of an array is its length: the device object and the binary value
    let length =
        read(r#"{"type":8,"instance":1920,"property":"object-list","array_index":0}"#).await;
    let refused = read(r#"{"type":8,"instance":1920,"property":"present-value"}"#).await;
    // a binary value has no units: the device's Error answer, not "no answer"
    let units = read(r#"{"type":5,"instance":1,"property":"units"}"#).await;
    device.stop().await.unwrap();
    let silent = read(r#"{"type":8,"instance":1920,"property":"object-name"}"#).await;

    assert_eq!(name["outcome"], "value", "{name}");
    assert_eq!(name["value"], "Boiler");
    assert!(name["took_ms"].is_u64());
    assert_eq!(by_number["value"], "Boiler");
    assert_eq!(length["value"], "2", "{length}");
    assert_eq!(refused["outcome"], "refused", "{refused}");
    let unknown_property = "error from the device: property / unknown-property";
    assert_eq!(refused["error"], unknown_property);
    assert_eq!(units["outcome"], "refused", "{units}");
    assert_eq!(units["error"], unknown_property);
    assert_eq!(silent["outcome"], "silent", "{silent}");
    let said = silent["error"].as_str().unwrap();
    assert!(said.starts_with("no answer (after 1 try, "), "{said}");
    assert!(silent["took_ms"].as_u64().unwrap() >= 500, "{silent}");
    let (_, progress) = call_on(&state, Method::GET, "/api/devices/1920/read", "").await;
    assert_eq!(progress["state"], "idle", "no reading was started");
    let requests = progress["requests"].as_array().unwrap();
    assert_eq!(requests.len(), 6, "{progress}");
    assert_eq!(
        requests[2]["what"],
        "ReadProperty object-list[0] of Device 1920, by hand"
    );
    assert!(requests[0]["failed"].is_null());
    assert_eq!(requests[4]["failed"], unknown_property);
    assert_eq!(requests[5]["failed"], silent["error"]);
    assert_eq!(requests[5]["code"], "BACnet abort: reason=10");
}

#[tokio::test]
async fn a_read_property_by_hand_is_checked_at_the_server() {
    for (body, error) in [
        (
            r#"{"type":8,"instance":1,"property":"colour of it"}"#,
            "colour of it is no property: give its name, such as object-name, or its number",
        ),
        (
            r#"{"type":8,"instance":1,"property":"4194304"}"#,
            "4194304 is no property: give its name, such as object-name, or its number",
        ),
    ] {
        let (status, answer) = call(Method::POST, READ_ONE, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(answer["error"], error);
    }
    for body in [
        r#"{"type":1024,"instance":1,"property":"object-name"}"#,
        r#"{"type":8,"instance":4194304,"property":"object-name"}"#,
    ] {
        let (status, answer) = call(Method::POST, READ_ONE, body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}: {answer}");
    }
    let (status, answer) = call(
        Method::POST,
        READ_ONE,
        r#"{"type":8,"instance":1,"property":"object-name"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(answer["error"], "search for devices first");
}

#[tokio::test]
async fn the_messages_come_after_the_one_the_page_saw() {
    bacnetio::messages::global().record(
        1,
        bacnetio::messages::Level::Warning,
        "Warning: a line of the api test",
    );
    let (status, all) = call(Method::GET, "/api/messages", "").await;
    assert_eq!(status, StatusCode::OK);
    let ours = |body: &Value| {
        body["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|line| line["text"] == "Warning: a line of the api test")
            .count()
    };
    assert_eq!(ours(&all), 1);
    let line = all["entries"].as_array().unwrap().last().unwrap();
    assert!(line["id"].is_u64() && line["at"].is_u64() && line["level"].is_string());
    let (_, later) = call(
        Method::GET,
        &format!("/api/messages?after={}", all["next"]),
        "",
    )
    .await;
    assert_eq!(ours(&later), 0);
    assert_eq!(later["run"], all["run"]);
}
