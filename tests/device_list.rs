//! The device list (docs/concept-device-list.md): the result of the last search, the filter at the
//! server, the downloads that follow it and the MCP tool, run against simulated devices.

mod common;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use bacnet_types::enums::Segmentation;
use bacnetio::server::AppState;
use common::{Behind, call, on_loopback, search, simulated_device, simulated_router, text};
use serde_json::{Value, json};

/// Two devices on network 42 and one on network 170, behind one router.
fn plant() -> Vec<Behind> {
    vec![
        Behind {
            network: 42,
            station: 12,
            instance: 4201,
        },
        Behind {
            network: 42,
            station: 13,
            instance: 4202,
        },
        Behind {
            network: 170,
            station: 1,
            instance: 17001,
        },
    ]
}

fn through(router: u16, own: u16, narrow: &str) -> String {
    format!(
        r#"{{"interface":"127.0.0.1","port":{own},"bbmd":"127.0.0.1:{router}","sweep":false{narrow}}}"#
    )
}

fn ids(devices: &Value) -> Vec<u64> {
    devices
        .as_array()
        .unwrap()
        .iter()
        .map(|device| device["instance"].as_u64().unwrap())
        .collect()
}

async fn get(state: &Arc<AppState>, path: &str) -> (StatusCode, Value) {
    call(state, Method::GET, path, "").await
}

#[tokio::test]
async fn the_last_search_names_what_it_found_and_what_is_new() {
    let _router = simulated_router(49_200, plant()).await;
    let state = on_loopback();

    // the first search of a site marks nothing as new
    let first = search(&state, &through(49_200, 49_201, r#","network":42"#)).await;
    assert_eq!(first["last_search"]["narrowed"], true, "{first}");
    assert_eq!(first["last_search"]["networks"], json!([42]));
    assert_eq!(first["last_search"]["found"], json!([4201, 4202]));
    assert_eq!(first["last_search"]["new"], json!([]));

    // a narrowed search adds to the site; only what it found is its result, and what the site
    // did not have before it is new
    let second = search(&state, &through(49_200, 49_201, r#","network":170"#)).await;
    assert_eq!(ids(&second["devices"]), [4201, 4202, 17001], "{second}");
    assert_eq!(second["last_search"]["found"], json!([17001]));
    assert_eq!(second["last_search"]["new"], json!([17001]));

    let (_, last) = get(&state, "/api/devices?search=found").await;
    assert_eq!(ids(&last["devices"]), [17001]);
    assert_eq!(last["total"], 3);
    assert_eq!(last["devices"][0]["new"], true);
    let (_, new) = get(&state, "/api/devices?search=new").await;
    assert_eq!(ids(&new["devices"]), [17001]);

    // a search of everything again: all answer, a returning device is new again, none else
    let third = search(&state, &through(49_200, 49_201, "")).await;
    assert_eq!(third["last_search"]["narrowed"], false, "{third}");
    assert_eq!(third["last_search"]["found"], json!([4201, 4202, 17001]));
    assert_eq!(third["last_search"]["new"], json!([]));
}

#[tokio::test]
async fn a_device_that_returns_after_a_full_search_without_it_is_new_again() {
    let router = simulated_router(49_202, plant()).await;
    let state = on_loopback();
    search(&state, &through(49_202, 49_203, "")).await;
    router.set_behind(plant().into_iter().take(2).collect());
    let without = search(&state, &through(49_202, 49_203, "")).await;
    assert_eq!(
        without["last_search"]["found"],
        json!([4201, 4202]),
        "{without}"
    );
    router.set_behind(plant());
    let back = search(&state, &through(49_202, 49_203, "")).await;
    assert_eq!(back["last_search"]["new"], json!([17001]), "{back}");
}

#[tokio::test]
async fn the_filter_divides_the_list_and_refuses_what_it_cannot_read() {
    let _router = simulated_router(49_204, plant()).await;
    let state = on_loopback();
    search(&state, &through(49_204, 49_205, "")).await;

    let (status, all) = get(&state, "/api/devices").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(all["total"], 3);
    assert_eq!(ids(&all["devices"]), [4201, 4202, 17001]);
    for (query, expected) in [
        ("network=42", vec![4201, 4202]),
        ("network=42,170", vec![4201, 4202, 17001]),
        ("network=local", vec![]),
        ("text=MS/TP%2013", vec![4202]),
        ("id_from=4202&id_to=4202", vec![4202]),
        ("network=170&state=not_read", vec![17001]),
        ("network=170&state=read", vec![]),
    ] {
        let (status, answer) = get(&state, &format!("/api/devices?{query}")).await;
        assert_eq!(status, StatusCode::OK, "{query}");
        assert_eq!(ids(&answer["devices"]), expected, "{query}");
        assert_eq!(answer["total"], 3, "{query}");
    }
    for query in [
        "network=abc",
        "state=sleeping",
        "address=10.0",
        "id_from=9&id_to=2",
    ] {
        let (status, answer) = get(&state, &format!("/api/devices?{query}")).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {answer}");
        assert!(answer["error"].is_string(), "{query}: {answer}");
    }
}

#[tokio::test]
async fn the_downloads_hold_the_devices_asked_for() {
    let _router = simulated_router(49_206, plant()).await;
    let state = on_loopback();
    search(&state, &through(49_206, 49_207, "")).await;

    let (_, everything) = text(&state, "/api/devices.csv").await;
    assert!(everything.contains("4201") && everything.contains("17001"));
    let (status, some) = text(&state, "/api/devices.csv?devices=4201,17001").await;
    assert_eq!(status, StatusCode::OK);
    assert!(some.contains("4201") && some.contains("17001"), "{some}");
    assert!(!some.contains("4202"), "{some}");
    let (status, _) = text(&state, "/api/devices.csv?devices=x").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = text(&state, "/api/devices.xlsx?devices=4201").await;
    assert_eq!(status, StatusCode::OK);
    // nothing is read, so there is no site to export, whatever is asked
    for path in [
        "/api/site.xlsx?devices=4201",
        "/api/site.ede.csv?devices=4201",
        "/api/site.ede-states.csv?devices=4201",
    ] {
        let (status, _) = text(&state, path).await;
        assert_eq!(status, StatusCode::CONFLICT, "{path}");
    }
}

#[tokio::test]
async fn a_device_found_by_its_address_counts_as_found_by_the_last_search() {
    let mut device = simulated_device(1930, "Boiler", 49_210, Segmentation::NONE, Vec::new()).await;
    let _router = simulated_router(49_208, plant()).await;
    let state = on_loopback();
    search(&state, &through(49_208, 49_209, r#","network":42"#)).await;

    let (status, located) = call(
        &state,
        Method::POST,
        "/api/devices/locate",
        r#"{"interface":"127.0.0.1","port":49209,"address":"127.0.0.1:49210"}"#,
    )
    .await;
    device.stop().await.unwrap();
    assert_eq!(status, StatusCode::OK, "{located}");

    let (_, last) = get(&state, "/api/devices?search=found").await;
    assert_eq!(ids(&last["devices"]), [1930, 4201, 4202], "{last}");
    let (_, csv) = text(&state, "/api/devices.csv").await;
    assert!(csv.contains("1930"), "{csv}");
}

async fn switch_on(state: &Arc<AppState>) {
    let (status, _) = call(state, Method::POST, "/api/ai-access", r#"{"on":true}"#).await;
    assert_eq!(status, StatusCode::OK);
}

async fn devices_tool(state: &Arc<AppState>, arguments: Value) -> (Value, bool) {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "devices", "arguments": arguments } });
    let (_, answer) = call(state, Method::POST, "/mcp", &body.to_string()).await;
    let result = &answer["result"];
    let text = result["content"][0]["text"].as_str().unwrap();
    (
        serde_json::from_str(text).unwrap_or_else(|_| json!(text)),
        result["isError"].as_bool().unwrap(),
    )
}

#[tokio::test]
async fn the_ai_filters_devices_with_the_same_words() {
    let _router = simulated_router(49_211, plant()).await;
    let state = on_loopback();
    switch_on(&state).await;
    search(&state, &through(49_211, 49_212, r#","network":42"#)).await;
    search(&state, &through(49_211, 49_212, r#","network":170"#)).await;

    let (all, error) = devices_tool(&state, json!({})).await;
    assert!(!error, "{all}");
    assert_eq!(all["total"], 3);
    assert_eq!(ids(&all["devices"]), [4201, 4202, 17001]);
    assert_eq!(all["last_search"]["found"], json!([17001]));
    assert_eq!(all["devices"][2]["new"], true);

    let (some, error) =
        devices_tool(&state, json!({ "network": [42], "state": ["not_read"] })).await;
    assert!(!error, "{some}");
    assert_eq!(some["total"], 3, "the answer says how many the site has");
    assert_eq!(ids(&some["devices"]), [4201, 4202]);
    let (last, _) = devices_tool(&state, json!({ "search": ["new"] })).await;
    assert_eq!(ids(&last["devices"]), [17001]);

    let (refused, error) = devices_tool(&state, json!({ "network": ["abc"] })).await;
    assert!(error, "{refused}");
    let (unknown, error) = devices_tool(&state, json!({ "colour": "red" })).await;
    assert!(error, "{unknown}");
}
