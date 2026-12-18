//! AI access (docs/concept-ai.md): the MCP endpoint `/mcp` called as an AI program would, the
//! switch that keeps it off by default, and every tool against simulated devices on loopback.

mod common;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use bacnet_objects::analog::{AnalogInputObject, AnalogOutputObject};
use bacnet_objects::command_source::CommandOrigin;
use bacnet_objects::traits::BACnetObject;
use bacnet_objects::trend::TrendLogObject;
use bacnet_types::constructed::{BACnetLogRecord, LogDatum};
use bacnet_types::enums::{EngineeringUnits, ObjectType, PropertyIdentifier, Segmentation};
use bacnet_types::primitives::{Date, ObjectIdentifier, PropertyValue, Time};
use bacnetio::bbmd;
use bacnetio::server::AppState;
use common::{
    Behind, at, call, connect, on_loopback, search, simulated_bbmd, simulated_device,
    simulated_router, text,
};
use serde_json::{Value, json};

const SWITCHED_OFF: &str = "AI access is off; switch it on in bacnetio under Settings → AI access.";

/// The answer of one JSON-RPC request: its `result`, or its `error`.
async fn rpc(state: &Arc<AppState>, method: &str, params: Value) -> Value {
    let body = json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params });
    let (status, answer) = call(state, Method::POST, "/mcp", &body.to_string()).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["id"], 7);
    answer
}

/// A tool's answer: the JSON in its text, and whether it is marked as an error.
async fn tool(state: &Arc<AppState>, name: &str, arguments: Value) -> (Value, bool) {
    let answer = rpc(
        state,
        "tools/call",
        json!({ "name": name, "arguments": arguments }),
    )
    .await;
    let result = &answer["result"];
    assert_eq!(result["content"][0]["type"], "text", "{answer}");
    let text = result["content"][0]["text"].as_str().unwrap();
    let is_error = result["isError"].as_bool().unwrap();
    let content = serde_json::from_str(text).unwrap_or_else(|_| json!(text));
    (content, is_error)
}

/// A tool's answer that must not be an error.
async fn read(state: &Arc<AppState>, name: &str, arguments: Value) -> Value {
    let (content, is_error) = tool(state, name, arguments).await;
    assert!(!is_error, "{name}: {content}");
    content
}

async fn switch_on(state: &Arc<AppState>) {
    let (status, answer) = call(state, Method::POST, "/api/ai-access", r#"{"on":true}"#).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(answer["on"], true);
}

/// The search the AI starts, on the connection bacnetio has: first the page searches on
/// `local_port` as the user would, then the AI asks the device at `device_port`.
async fn search_as_the_ai(state: &Arc<AppState>, local_port: u16, device_port: u16) -> Value {
    let page = json!({ "interface": "127.0.0.1", "port": local_port, "address": format!("127.0.0.1:{device_port}") });
    search(state, &page.to_string()).await;
    let address = json!({ "address": format!("127.0.0.1:{device_port}") });
    read(state, "search", address).await
}

/// A device behind a router has its station in the form of its network in the AI's `devices`.
#[tokio::test]
async fn a_routed_device_has_its_station_in_the_answer() {
    let router = simulated_router(
        48_950,
        vec![Behind {
            network: 40,
            station: 20,
            instance: 4020,
        }],
    )
    .await;
    let state = on_loopback();
    switch_on(&state).await;
    search(
        &state,
        r#"{"interface":"127.0.0.1","port":48951,"bbmd":"127.0.0.1:48950","sweep":false}"#,
    )
    .await;

    let devices = read(&state, "devices", json!({})).await;
    drop(router);
    assert_eq!(devices["devices"][0]["instance"], 4020, "{devices}");
    assert_eq!(devices["devices"][0]["network"], 40, "{devices}");
    assert_eq!(devices["devices"][0]["station"], "MS/TP 20", "{devices}");
}

#[tokio::test]
async fn initialize_answers_with_the_version_asked_or_its_own() {
    let state = Arc::new(AppState::default());
    let answer = rpc(
        &state,
        "initialize",
        json!({ "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }),
    )
    .await;
    let result = &answer["result"];
    assert_eq!(result["protocolVersion"], "2025-03-26");
    assert_eq!(result["capabilities"], json!({ "tools": {} }));
    assert_eq!(result["serverInfo"]["name"], "bacnetio");
    assert_eq!(result["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
    let unknown = rpc(
        &state,
        "initialize",
        json!({ "protocolVersion": "1999-01-01" }),
    )
    .await;
    assert_eq!(unknown["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(rpc(&state, "ping", json!({})).await["result"], json!({}));
}

#[tokio::test]
async fn a_notification_is_taken_without_an_answer() {
    let state = Arc::new(AppState::default());
    let body = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    let (status, answer) = call(&state, Method::POST, "/mcp", body).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(answer, Value::Null);
}

#[tokio::test]
async fn wrong_requests_are_json_rpc_errors() {
    let state = Arc::new(AppState::default());
    let unknown = rpc(&state, "resources/list", json!({})).await;
    assert_eq!(unknown["error"]["code"], -32601);
    let no_tool = rpc(&state, "tools/call", json!({ "name": "write_value" })).await;
    assert_eq!(no_tool["error"]["code"], -32602);
    assert_eq!(no_tool["error"]["message"], "no tool write_value");
    let (status, answer) = call(&state, Method::POST, "/mcp", "not json").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(answer["error"]["code"], -32700);
    for (body, id) in [
        (
            json!([{ "jsonrpc": "2.0", "id": 1, "method": "ping" }]),
            Value::Null,
        ),
        (
            json!({ "jsonrpc": "2.0", "id": { "a": 1 }, "method": "ping" }),
            Value::Null,
        ),
        (
            json!({ "jsonrpc": "2.0", "id": [1], "method": "ping" }),
            Value::Null,
        ),
        (json!({ "jsonrpc": "2.0", "id": 3 }), json!(3)),
        (json!({ "jsonrpc": "2.0", "id": 4, "method": 5 }), json!(4)),
        (json!({ "id": 5, "method": "ping" }), Value::Null),
    ] {
        let (status, answer) = call(&state, Method::POST, "/mcp", &body.to_string()).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(answer["error"]["code"], -32600, "{body}: {answer}");
        assert_eq!(answer["id"], id, "{body}");
    }
    let by_name = json!({ "jsonrpc": "2.0", "id": "a", "method": "ping" });
    let (_, answer) = call(&state, Method::POST, "/mcp", &by_name.to_string()).await;
    assert_eq!(answer, json!({ "jsonrpc": "2.0", "id": "a", "result": {} }));
}

/// Arguments that do not fit come back as a tool result marked as error, so that the AI reads
/// why and corrects them (MCP 2025-06-18); the tool's schema and its check agree on the ranges.
#[tokio::test]
async fn wrong_arguments_are_tool_errors() {
    let state = Arc::new(AppState::default());
    switch_on(&state).await;
    for (name, arguments, reason) in [
        ("read_device", json!({}), "device is missing"),
        (
            "read_device",
            json!({ "device": "1001" }),
            "device is a whole number from 0 to 4194302",
        ),
        (
            "object",
            json!({ "device": 1, "type": 1024, "instance": 1 }),
            "type is a whole number from 0 to 1023",
        ),
        (
            "priorities",
            json!({ "device": 1, "type": 1, "instance": 4_294_967_295_u64 }),
            "instance is a whole number from 0 to 4194302",
        ),
        (
            "read_property",
            json!({ "device": 1, "type": 2000, "instance": 1, "property": "present-value" }),
            "type is a whole number from 0 to 1023",
        ),
        (
            "request_log",
            json!({ "limit": 0 }),
            "limit is a whole number from 1 to 200",
        ),
        (
            "status",
            json!({ "verbose": true }),
            "status takes no argument verbose",
        ),
    ] {
        let (content, is_error) = tool(&state, name, arguments).await;
        assert!(is_error, "{name}");
        assert_eq!(content, reason, "{name}");
    }
    let schemas = rpc(&state, "tools/list", json!({})).await;
    let object = schemas["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "object")
        .unwrap();
    let properties = &object["inputSchema"]["properties"];
    assert_eq!(properties["type"]["maximum"], 1023);
    assert_eq!(properties["instance"]["maximum"], 4_194_302);
}

/// The AI searches on the connection bacnetio has: it cannot choose an adapter, a port or a BBMD,
/// so it never registers bacnetio as a foreign device, which would write into the BBMD's table.
#[tokio::test]
async fn the_ai_cannot_choose_the_connection_of_a_search() {
    let mut bbmd_device = simulated_bbmd(1300, 48_940, true).await;
    let state = on_loopback();
    switch_on(&state).await;
    for arguments in [
        json!({ "bbmd": "127.0.0.1:48940" }),
        json!({ "interface": "127.0.0.1" }),
        json!({ "port": 48_941 }),
    ] {
        let (content, is_error) = tool(&state, "search", arguments.clone()).await;
        assert!(is_error, "{arguments}");
        assert!(
            content
                .as_str()
                .unwrap()
                .starts_with("search takes no argument"),
            "{content}"
        );
    }
    let schemas = rpc(&state, "tools/list", json!({})).await;
    let search_schema = schemas["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "search")
        .unwrap()["inputSchema"]["properties"]
        .clone();
    for setting in ["bbmd", "interface", "port"] {
        assert!(search_schema.get(setting).is_none(), "{setting}");
    }
    let (_, scan) = call(&state, Method::GET, "/api/scan", "").await;
    assert_eq!(scan["state"], "idle", "no search started: {scan}");
    let looking = connect(48_942).await;
    let tables = bbmd::read_tables(&looking.client, at(48_940)).await;
    looking.close().await.unwrap();
    bbmd_device.stop().await.unwrap();
    assert_eq!(tables.foreign.expect("the FDT"), Vec::new());
}

/// Without an open connection the AI's search opens none: no default adapter the person did not
/// choose, and the remembered site stays.
#[tokio::test]
async fn the_ai_search_opens_no_connection() {
    let _device = simulated_device(1310, "Room", 48_943, Segmentation::NONE, Vec::new()).await;
    let dir = std::env::temp_dir().join(format!("bacnetio-ai-search-{}", std::process::id()));
    // left over from an aborted run
    let _ = std::fs::remove_dir_all(&dir);
    let on_data_dir = || {
        let mut state = AppState::with_data_dir(dir.clone()).unwrap();
        state.loopback = true;
        Arc::new(state)
    };
    let request = r#"{"interface":"127.0.0.1","port":48944,"address":"127.0.0.1:48943"}"#;
    let found = search(&on_data_dir(), request).await;
    assert_eq!(found["state"], "done", "{found}");

    // started again: the remembered site is shown and no connection is open
    let state = on_data_dir();
    switch_on(&state).await;
    let before = read(&state, "status", json!({})).await;
    assert_eq!(before["remembered_site"], true, "{before}");
    assert_eq!(before["connected"], false, "{before}");
    let devices = read(&state, "devices", json!({})).await;
    assert_eq!(devices["connected"], false, "{devices}");
    assert!(
        devices["hint"]
            .as_str()
            .unwrap()
            .starts_with("connect to the site first"),
        "{devices}"
    );
    let property =
        json!({ "device": 1310, "type": 8, "instance": 1310, "property": "object-name" });
    for (name, arguments) in [
        ("read_device", json!({ "device": 1310 })),
        ("read_property", property),
    ] {
        let (content, is_error) = tool(&state, name, arguments).await;
        assert!(is_error, "{name}: {content}");
        assert!(
            content
                .as_str()
                .unwrap()
                .starts_with("connect to the site first"),
            "{name}: {content}"
        );
    }
    let (content, is_error) = tool(&state, "search", json!({})).await;
    assert!(is_error, "{content}");
    assert!(
        content
            .as_str()
            .unwrap()
            .starts_with("bacnetio has no open connection"),
        "{content}"
    );
    let status = read(&state, "status", json!({})).await;
    assert_eq!(status["connection"], Value::Null, "{status}");
    assert_eq!(status["remembered_site"], true, "{status}");
    assert_eq!(status["site"], before["site"], "{status}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// On BACnet/IP the AI's search goes on the open connection as the person made it: the same
/// adapter and port, registered with the same BBMD.
#[tokio::test]
async fn the_ai_search_keeps_the_open_ip_connection() {
    let mut bbmd_device = simulated_bbmd(1320, 48_945, true).await;
    let state = on_loopback();
    switch_on(&state).await;
    let request = r#"{"interface":"127.0.0.1","port":48946,"bbmd":"127.0.0.1:48945"}"#;
    search(&state, request).await;
    let before = read(&state, "status", json!({})).await;

    let found = read(&state, "search", json!({})).await;
    assert!(found.to_string().contains("1320"), "{found}");

    let status = read(&state, "status", json!({})).await;
    assert_eq!(status["site"], before["site"], "{status}");
    assert!(status["site"].to_string().contains("48945"), "{status}");
    let looking = connect(48_947).await;
    let tables = bbmd::read_tables(&looking.client, at(48_945)).await;
    looking.close().await.unwrap();
    bbmd_device.stop().await.unwrap();
    let registered: Vec<String> = tables
        .foreign
        .expect("the FDT")
        .iter()
        .map(|entry| format!("{entry:?}"))
        .collect();
    assert_eq!(registered.len(), 1, "{registered:?}");
    assert!(registered[0].contains("48946"), "{registered:?}");
}

/// The tools only read: no tool may reach a route that writes, releases, acknowledges, restarts,
/// sets a clock or changes communication (docs/concept-ai.md, "Writing to plants").
#[tokio::test]
async fn the_tools_are_exactly_the_reading_ones() {
    let state = Arc::new(AppState::default());
    let answer = rpc(&state, "tools/list", json!({})).await;
    let tools = answer["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "status",
            "search",
            "devices",
            "read_device",
            "object",
            "priorities",
            "problems",
            "alarms",
            "request_log",
            "read_property",
            "trend",
            "held",
        ]
    );
    for word in [
        "write",
        "release",
        "acknowledge",
        "restart",
        "clock",
        "communication",
        "instance",
        "schedule",
        "timing",
        "reference",
        "recording",
        "capture",
        "plugin",
        "site",
    ] {
        assert!(
            !names.iter().any(|name| name.contains(word)),
            "no tool for {word}"
        );
    }
    for tool in tools {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        assert_eq!(tool["annotations"]["readOnlyHint"], true, "{tool}");
    }
}

/// Off by default: every call is refused in words, `initialize` and `tools/list` still work, and
/// the switch is kept in the data folder over a restart.
#[tokio::test]
async fn calls_are_refused_until_ai_access_is_switched_on() {
    let dir = std::env::temp_dir().join(format!("bacnetio-ai-access-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = Arc::new(AppState::with_data_dir(dir.clone()).unwrap());
    let (content, is_error) = tool(&state, "status", json!({})).await;
    assert!(is_error);
    assert_eq!(content, SWITCHED_OFF);
    let (_, access) = call(&state, Method::GET, "/api/ai-access", "").await;
    // this test's own program and data folder: what `bacnetio mcp` is started with
    let program = std::env::current_exe().unwrap();
    assert_eq!(
        access,
        json!({
            "on": false, "may_propose": false, "reading": null, "calls": [], "proposals": [],
            "connect": { "program": program, "data_dir": dir }
        })
    );
    switch_on(&state).await;
    let status = read(&state, "status", json!({})).await;
    assert_eq!(status["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(status["connection"], Value::Null);
    let again = Arc::new(AppState::with_data_dir(dir.clone()).unwrap());
    let (_, access) = call(&again, Method::GET, "/api/ai-access", "").await;
    assert_eq!(access["on"], true);
    let (status, _) = call(&again, Method::POST, "/api/ai-access", r#"{"on":false}"#).await;
    assert_eq!(status, StatusCode::OK);
    let (content, is_error) = tool(&again, "devices", json!({})).await;
    assert!(is_error);
    assert_eq!(content, SWITCHED_OFF);
    std::fs::remove_dir_all(&dir).unwrap();
}

fn supply_air_log() -> TrendLogObject {
    let mut log = TrendLogObject::new(1, "Supply air temp log", 100).unwrap();
    for minute in 0..30 {
        log.add_record(BACnetLogRecord {
            date: Date {
                year: 126,
                month: 11,
                day: 1,
                day_of_week: 7,
            },
            time: Time {
                hour: 8,
                minute,
                second: 0,
                hundredths: 0,
            },
            log_datum: LogDatum::RealValue(20.0 + f32::from(minute) / 10.0),
            status_flags: None,
        })
        .unwrap();
    }
    log
}

/// A small air handling unit as the simulated plant has it, with one sensor out of service.
fn plant() -> Vec<Box<dyn BACnetObject>> {
    let celsius = EngineeringUnits::DEGREES_CELSIUS;
    let mut supply = AnalogInputObject::new(1, "Supply air temp", celsius).unwrap();
    supply.set_present_value(21.4);
    let mut outdoor = AnalogInputObject::new(2, "Outdoor air temp", celsius).unwrap();
    outdoor
        .write_property(
            PropertyIdentifier::OUT_OF_SERVICE,
            None,
            PropertyValue::Boolean(true),
            None,
        )
        .unwrap();
    let mut valve = AnalogOutputObject::new(1, "Heating valve", EngineeringUnits::PERCENT).unwrap();
    valve.set_relinquish_default(35.0).unwrap();
    vec![
        Box::new(supply),
        Box::new(outdoor),
        Box::new(valve),
        Box::new(supply_air_log()),
    ]
}

/// The reading tools on a device found by the AI's own search, each answer as the interface
/// shows it, and every call in the session's list.
#[tokio::test]
async fn the_ai_reads_the_simulated_plant() {
    let _device = simulated_device(1001, "AHU-01", 48_931, Segmentation::BOTH, plant()).await;
    let state = on_loopback();
    switch_on(&state).await;

    let found = search_as_the_ai(&state, 48_930, 48_931).await;
    assert_eq!(found["search"], "done", "{found}");
    assert_eq!(found["devices"][0]["instance"], 1001);
    let (refused, is_error) = tool(&state, "search", json!({ "id_from": 5, "id_to": 1 })).await;
    assert!(is_error, "{refused}");

    let status = read(&state, "status", json!({})).await;
    assert_eq!(status["connection"], "BACnet/IP");
    assert_eq!(status["devices"], 1);

    let devices = read(&state, "devices", json!({})).await;
    assert_eq!(devices["devices"][0]["name"], "AHU-01");
    assert_eq!(devices["devices"][0]["address"], "127.0.0.1:48931");

    let points = read(&state, "read_device", json!({ "device": 1001 })).await;
    assert_eq!(points["state"], "done", "{points}");
    let supply = points["points"]
        .as_array()
        .unwrap()
        .iter()
        .find(|point| point["name"] == "Supply air temp")
        .expect("the supply air temperature is read");
    assert_eq!(supply["type"], 0);
    assert_eq!(supply["instance"], 1);
    assert_eq!(supply["units"], "°C");
    assert!(supply["value"].as_str().unwrap().starts_with("21.4"));

    // the filters, and a further page of the reading already done
    let out = read(
        &state,
        "read_device",
        json!({ "device": 1001, "type": 0, "name": "air", "status": ["out of service"] }),
    )
    .await;
    assert_eq!(out["total"], 1, "{out}");
    assert_eq!(out["points"][0]["name"], "Outdoor air temp");
    let all = points["total"].as_u64().unwrap();
    let rest = read(
        &state,
        "read_device",
        json!({ "device": 1001, "offset": 1 }),
    )
    .await;
    assert_eq!(rest["total"], all, "{rest}");
    assert_eq!(rest["points"].as_array().unwrap().len() as u64, all - 1);
    let (refused, is_error) = tool(
        &state,
        "read_device",
        json!({ "device": 1001, "status": ["broken"] }),
    )
    .await;
    assert!(is_error, "{refused}");

    let analog_input = json!({ "device": 1001, "type": 0, "instance": 1 });
    let properties = read(&state, "object", analog_input.clone()).await;
    assert!(
        properties["properties"]
            .as_array()
            .unwrap()
            .iter()
            .any(|property| property["property"] == "object-name"
                && property["value"] == "Supply air temp"),
        "{properties}"
    );

    let mut present_value = analog_input.clone();
    present_value["property"] = json!("present-value");
    let value = read(&state, "read_property", present_value).await;
    assert_eq!(value["outcome"], "value");
    assert!(value["value"].as_str().unwrap().starts_with("21.4"));

    let problems = read(&state, "problems", json!({})).await;
    assert_eq!(
        problems["points"][0]["name"], "Outdoor air temp",
        "{problems}"
    );
    assert_eq!(problems["points"][0]["status"], "out of service");
    assert_eq!(problems["devices_not_read"], json!([]));

    let trend = read(
        &state,
        "trend",
        json!({ "device": 1001, "instance": 1, "count": 5 }),
    )
    .await;
    assert_eq!(trend["records_read"], 30, "{trend}");
    assert_eq!(trend["records"].as_array().unwrap().len(), 5);

    let log = read(&state, "request_log", json!({ "device": 1001 })).await;
    assert!(!log["requests"].as_array().unwrap().is_empty(), "{log}");
    let all = read(&state, "request_log", json!({})).await;
    let entries = all["entries"].as_array().unwrap();
    assert!(
        entries
            .iter()
            .any(|entry| entry["device"] == 1001 && entry["kind"] == "request"),
        "{all}"
    );
    assert!(all["waiting"].is_array() && all["last_minute"]["ok"].is_u64());
    // first the search that opened the connection, by the person; all after it was the AI's, what
    // its search and reading ran in tasks of their own too, each request below the call it was for
    let person = entries
        .iter()
        .take_while(|entry| entry["source"] == "hand")
        .count();
    assert!(person > 0 && person < entries.len(), "{all}");
    assert_eq!(entries[person]["kind"], "ai_call", "{all}");
    assert_eq!(entries[person]["tool"], "search", "{all}");
    assert_eq!(entries[person + 1]["service"], "Who-Is", "{all}");
    let mut head = Value::Null;
    // the AI's calls and requests only: a COV notification may come in between
    for entry in entries[person..]
        .iter()
        .filter(|entry| entry["kind"] == "ai_call" || entry["kind"] == "request")
    {
        assert_eq!(entry["source"], "ai", "{entry}");
        if entry["kind"] == "ai_call" {
            assert!(entry["call"].is_null(), "{entry}");
            head = entry.clone();
        } else {
            assert_eq!(entry["call"], head["id"], "{entry} below {head}");
        }
    }
    let tools_with_requests: Vec<&str> = entries
        .iter()
        .filter(|entry| entry["kind"] == "ai_call" && entry["requests"].as_u64() > Some(0))
        .map(|entry| entry["tool"].as_str().unwrap())
        .collect();
    for tool in ["search", "read_device", "object", "read_property", "trend"] {
        assert!(tools_with_requests.contains(&tool), "{tool}: {all}");
    }
    let total = all["total"].as_u64().unwrap();
    let latest = read(&state, "request_log", json!({ "limit": 2 })).await;
    assert_eq!(latest["entries"].as_array().unwrap().len(), 2, "{latest}");
    assert_eq!(latest["next_offset"], 2);
    // the two calls of request_log since are entries of their own
    let oldest = read(&state, "request_log", json!({ "offset": total + 1 })).await;
    assert_eq!(oldest["entries"], json!([entries[0]]), "{oldest}");
    assert!(oldest["next_offset"].is_null());
    // an object the device does not have, so that the log holds a problem to filter for
    let missing = read(
        &state,
        "read_property",
        json!({ "device": 1001, "type": 0, "instance": 99, "property": "object-name" }),
    )
    .await;
    assert_ne!(missing["outcome"], "value", "{missing}");
    let problems = read(
        &state,
        "request_log",
        json!({ "device": 1001, "problems": true }),
    )
    .await;
    let failed = problems["requests"].as_array().unwrap();
    assert!(!failed.is_empty(), "{problems}");
    assert!(
        failed.iter().all(|request| request["failed"].is_string()),
        "{problems}"
    );
    let one = read(
        &state,
        "read_property",
        json!({ "device": 1001, "type": 0, "instance": 1, "property": "object-name" }),
    )
    .await;
    assert_eq!(one["outcome"], "value", "{one}");
    let log = read(&state, "request_log", json!({ "device": 1001, "limit": 1 })).await;
    assert_eq!(
        log["requests"][0]["what"],
        "ReadProperty object-name of Analog input 1, by the AI"
    );
    // what the person asks is not marked
    let (status, _) = call(
        &state,
        Method::POST,
        "/api/devices/1001/read-property",
        r#"{"type":0,"instance":1,"property":"units"}"#,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    // the newest entry is this call of request_log itself
    let latest = read(&state, "request_log", json!({ "limit": 2 })).await;
    assert_eq!(latest["entries"][1]["tool"], "request_log", "{latest}");
    assert_eq!(latest["entries"][0]["source"], "hand", "{latest}");
    assert!(latest["entries"][0]["call"].is_null(), "{latest}");
    let log = read(&state, "request_log", json!({ "device": 1001, "limit": 2 })).await;
    let sources: Vec<&Value> = log["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|request| &request["source"])
        .collect();
    assert_eq!(sources, [&json!("ai"), &json!("hand")], "{log}");
    let alarms = read(&state, "alarms", json!({ "device": 1001 })).await;
    assert_eq!(alarms["device"], 1001);
    assert!(alarms["alarms"].is_array(), "{alarms}");
    assert_eq!(
        read(&state, "held", json!({})).await,
        json!({ "held": [], "log": [] })
    );

    let (_, access) = call(&state, Method::GET, "/api/ai-access", "").await;
    assert_eq!(access["reading"], Value::Null);
    let calls: Vec<(&str, Option<u64>)> = access["calls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|call| (call["tool"].as_str().unwrap(), call["device"].as_u64()))
        .collect();
    assert_eq!(calls[0], ("search", None));
    assert!(calls.contains(&("read_device", Some(1001))));
    assert!(calls.contains(&("read_property", Some(1001))));
    assert!(access["calls"][0]["time"].as_u64().unwrap() > 0);
    // each call as the activity has it: its id there and what came of it
    let traffic = read(&state, "request_log", json!({})).await;
    let first = &traffic["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["kind"] == "ai_call")
        .unwrap();
    assert_eq!(access["calls"][0]["id"], first["id"], "{access}");
    assert_eq!(access["calls"][0]["result"], "ok", "{access}");
    assert_eq!(
        access["calls"][1]["problem"], true,
        "the search refused: {access}"
    );
}

/// Forgets the value and name of Analog input 1 in the device's last reading.
fn forget_supply_air(state: &AppState, device: u32) {
    let mut readings = state.readings.lock().unwrap();
    let point = readings
        .get_mut(&device)
        .unwrap()
        .iter_mut()
        .find(|point| point.object == ObjectIdentifier::new(ObjectType::ANALOG_INPUT, 1).unwrap())
        .unwrap();
    point.value = None;
    point.name = None;
}

/// Analog input 1 as the page gets it from the device's last reading.
async fn supply_air_in_the_page(state: &Arc<AppState>, device: u32) -> Value {
    let (status, last) = call(
        state,
        Method::GET,
        &format!("/api/devices/{device}/points/last"),
        "",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{last}");
    last["points"]
        .as_array()
        .unwrap()
        .iter()
        .find(|point| point["type"] == 0 && point["instance"] == 1)
        .cloned()
        .unwrap()
}

#[tokio::test]
async fn what_the_ai_reads_goes_into_the_page() {
    let _device = simulated_device(1002, "AHU-02", 48_961, Segmentation::BOTH, plant()).await;
    let state = on_loopback();
    switch_on(&state).await;
    search_as_the_ai(&state, 48_960, 48_961).await;
    let list_done = || async {
        let (_, scan) = call(&state, Method::GET, "/api/scan", "").await;
        scan["devices"][0]["objects"]["done"] == true
    };
    assert!(!list_done().await);
    // the whole object list of the device object fills its object list, one element does not
    let device_object = json!({ "device": 1002, "type": 8, "instance": 1002 });
    let mut element = device_object.clone();
    element["property"] = json!("object-list");
    element["array_index"] = json!(1);
    read(&state, "read_property", element).await;
    assert!(!list_done().await);
    let mut list = device_object;
    list["property"] = json!("object-list");
    read(&state, "read_property", list).await;
    assert!(list_done().await);
    // a refused object list (an object the device does not have) leaves the list as it is
    let objects = || async {
        let (_, scan) = call(&state, Method::GET, "/api/scan", "").await;
        scan["devices"][0]["objects"].clone()
    };
    let before = objects().await;
    let refused = json!({ "device": 1002, "type": 8, "instance": 9999, "property": "object-list" });
    read(&state, "read_property", refused).await;
    assert_eq!(objects().await, before);

    read(&state, "read_device", json!({ "device": 1002 })).await;
    let supply_air = json!({ "device": 1002, "type": 0, "instance": 1 });

    // what the person reads by hand answers only them, as before
    forget_supply_air(&state, 1002);
    let by_hand = r#"{"type":0,"instance":1,"property":"present-value"}"#;
    let (status, _) = call(
        &state,
        Method::POST,
        "/api/devices/1002/read-property",
        by_hand,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(supply_air_in_the_page(&state, 1002).await["value"], "");

    let mut present_value = supply_air.clone();
    present_value["property"] = json!("present-value");
    read(&state, "read_property", present_value).await;
    let point = supply_air_in_the_page(&state, 1002).await;
    assert!(
        point["value"].as_str().unwrap().starts_with("21.4"),
        "{point}"
    );
    assert_eq!(point["name"], Value::Null, "only what was read: {point}");
    // a refusal fills nothing
    let mut refused = supply_air.clone();
    refused["property"] = json!("active-text");
    read(&state, "read_property", refused).await;
    assert_eq!(
        supply_air_in_the_page(&state, 1002).await["name"],
        Value::Null
    );

    forget_supply_air(&state, 1002);
    read(&state, "object", supply_air).await;
    let point = supply_air_in_the_page(&state, 1002).await;
    assert_eq!(point["name"], "Supply air temp", "{point}");
    assert!(
        point["value"].as_str().unwrap().starts_with("21.4"),
        "{point}"
    );
    // an export counts it as read by bacnetio, and says nothing of who read it
    let (status, csv) = text(&state, "/api/devices/1002/points.csv").await;
    assert_eq!(status, StatusCode::OK);
    let row = csv
        .lines()
        .find(|line| line.contains("Supply air temp"))
        .unwrap();
    assert!(row.contains("21.4") && !row.contains("AI"), "{row}");
}

/// Who holds a value, as on the simulated controller with commands at several priorities.
#[tokio::test]
async fn priorities_name_who_holds_an_output() {
    let mut heating =
        AnalogOutputObject::new(1, "Heating valve", EngineeringUnits::PERCENT).unwrap();
    heating.set_relinquish_default(0.0).unwrap();
    let origin = CommandOrigin::Local {
        owner_device: ObjectIdentifier::new(ObjectType::DEVICE, 1200).unwrap(),
        initiating_object: None,
    };
    for (priority, value) in [(8, 40.0), (16, 20.0)] {
        heating
            .write_property_from(
                PropertyIdentifier::PRESENT_VALUE,
                None,
                PropertyValue::Real(value),
                Some(priority),
                &origin,
            )
            .unwrap();
    }
    let _device = simulated_device(
        1200,
        "Commands-01",
        48_933,
        Segmentation::BOTH,
        vec![Box::new(heating)],
    )
    .await;
    let state = on_loopback();
    switch_on(&state).await;
    search_as_the_ai(&state, 48_932, 48_933).await;
    let held = read(
        &state,
        "priorities",
        json!({ "device": 1200, "type": 1, "instance": 1 }),
    )
    .await;
    assert_eq!(held["commandable"], true, "{held}");
    let set: Vec<u64> = held["priorities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|slot| slot["priority"].as_u64().unwrap())
        .collect();
    assert_eq!(set, [8, 16]);
    assert_eq!(held["priorities"][0]["held_by_bacnetio"], false);
    assert!(held["value"].as_str().unwrap().starts_with("40"));
}
