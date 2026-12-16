//! The activity (docs/concept-traffic.md): every confirmed request to a device in a ring the
//! server keeps, served at `GET /api/traffic`, against simulated devices on loopback.

mod common;

use std::sync::Arc;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use bacnet_objects::analog::AnalogOutputObject;
use bacnet_objects::traits::BACnetObject;
use bacnet_types::enums::{EngineeringUnits, ObjectType, PropertyIdentifier, Segmentation};
use bacnet_types::primitives::ObjectIdentifier;
use bacnetio::activity::{EntryView, KEPT};
use bacnetio::address::Address;
use bacnetio::connection::Client;
use bacnetio::scan;
use bacnetio::server::AppState;
use bacnetio::typed;
use bacnetio::waiting::{Timing, Timings};
use bacnetio::write::{self, Action};
use common::{at, call, connect, on_loopback, search, simulated_device};
use serde_json::Value;

const WAIT: Duration = Duration::from_millis(500);

fn valve() -> Vec<Box<dyn BACnetObject>> {
    let valve = AnalogOutputObject::new(1, "Heating valve", EngineeringUnits::PERCENT).unwrap();
    vec![Box::new(valve)]
}

fn object(object_type: ObjectType, instance: u32) -> ObjectIdentifier {
    ObjectIdentifier::new(object_type, instance).unwrap()
}

async fn traffic(state: &Arc<AppState>, after: Option<u64>) -> Value {
    let path = match after {
        Some(after) => format!("/api/traffic?after={after}"),
        None => "/api/traffic".to_string(),
    };
    let (status, answer) = call(state, Method::GET, &path, "").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    answer
}

fn entries(answer: &Value) -> &Vec<Value> {
    answer["entries"].as_array().unwrap()
}

/// The reading of the device, once it ended.
async fn read_device(state: &Arc<AppState>, device: u32) {
    let path = format!("/api/devices/{device}/read");
    let (status, _) = call(state, Method::POST, &path, "").await;
    assert_eq!(status, StatusCode::OK);
    for _ in 0..200 {
        let (_, progress) = call(state, Method::GET, &path, "").await;
        if progress["state"] != "running" {
            assert_eq!(progress["state"], "done", "{progress}");
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the reading ends");
}

fn recorded(client: &Client) -> Vec<EntryView> {
    client.activity().since(0, |_| None).entries
}

#[tokio::test]
async fn a_reading_lists_its_requests_with_the_search_before_it() {
    let _device = simulated_device(4101, "AHU-01", 48_401, Segmentation::BOTH, valve()).await;
    let state = on_loopback();
    let body = r#"{"interface":"127.0.0.1","port":48402,"address":"127.0.0.1:48401"}"#;
    let found = search(&state, body).await;
    assert_eq!(found["state"], "done", "{found}");
    read_device(&state, 4101).await;

    let answer = traffic(&state, None).await;
    let all = entries(&answer);
    let who_is = all.iter().find(|entry| entry["kind"] == "who_is").unwrap();
    assert_eq!(who_is["what"], "to 127.0.0.1:48401", "{who_is}");
    assert_eq!(who_is["count"], 1, "the device answered with I-Am");
    assert_eq!(who_is["result"], "1 I-Am");
    let requests: Vec<&Value> = all
        .iter()
        .filter(|entry| entry["kind"] == "request")
        .collect();
    assert!(requests.len() > 2, "{answer}");
    for request in &requests {
        assert_eq!(request["device"], 4101, "{request}");
        assert_eq!(request["name"], "AHU-01", "{request}");
        assert_eq!(request["result"], "ok", "{request}");
        assert_eq!(request["open"], false);
        assert_eq!(request["problem"], false);
        assert!(request["took_ms"].is_u64());
        assert!(request["at"].as_u64().unwrap() > 1_700_000_000_000);
    }
    assert!(
        requests
            .iter()
            .any(|request| request["service"] == "ReadPropertyMultiple"
                && request["what"]
                    .as_str()
                    .unwrap()
                    .contains("Analog output 1")),
        "the values of the points: {answer}"
    );
    assert_eq!(answer["waiting"], serde_json::json!([]));
    assert_eq!(answer["last_minute"]["problems"], 0);
    assert_eq!(answer["last_minute"]["ok"], requests.len());
}

#[tokio::test]
async fn run_identifies_this_start_of_the_server() {
    let first = traffic(&on_loopback(), None).await["run"].as_u64().unwrap();
    assert!(
        first > 1_700_000_000_000,
        "milliseconds since 1970: {first}"
    );
    let state = on_loopback();
    let same = traffic(&state, None).await["run"].as_u64().unwrap();
    assert_eq!(traffic(&state, Some(0)).await["run"], same);
    tokio::time::sleep(Duration::from_millis(5)).await;
    let later = traffic(&on_loopback(), None).await["run"].as_u64().unwrap();
    assert!(later > same, "a new start has a new run");
}

#[tokio::test]
async fn after_returns_only_what_is_newer() {
    let _device = simulated_device(4111, "AHU-02", 48_411, Segmentation::BOTH, valve()).await;
    let state = on_loopback();
    let body = r#"{"interface":"127.0.0.1","port":48412,"address":"127.0.0.1:48411"}"#;
    search(&state, body).await;
    let before = traffic(&state, None).await;
    let next = before["next"].as_u64().unwrap();
    let last_id = entries(&before).last().unwrap()["id"].as_u64().unwrap();
    assert!(
        entries(&traffic(&state, Some(next)).await).is_empty(),
        "nothing new"
    );

    read_device(&state, 4111).await;
    let newer = traffic(&state, Some(next)).await;
    assert!(!entries(&newer).is_empty());
    assert!(
        entries(&newer)
            .iter()
            .all(|entry| entry["id"].as_u64().unwrap() > last_id),
        "{newer}"
    );
    assert!(newer["next"].as_u64().unwrap() > next);

    let (status, _) = call(&state, Method::GET, "/api/traffic?after=soon", "").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_device_that_does_not_answer_shows_the_retries_and_the_timeout() {
    const SILENT: u32 = 4121;
    let mut timings = Timings::default();
    timings.devices.insert(
        SILENT,
        Timing {
            timeout_ms: Some(600),
            retries: Some(2),
        },
    );
    let connection = common::connect_waiting(48_422, timings).await;
    let client = Arc::clone(&connection.client);
    // nothing listens at 48 421
    client
        .add_device(SILENT, &Address::Ip(at(48_421)).mac())
        .await
        .unwrap();
    let name = object(ObjectType::DEVICE, SILENT);
    let asking = Arc::clone(&client);
    let request = tokio::spawn(async move {
        asking
            .read_property_from_device(SILENT, name, PropertyIdentifier::OBJECT_NAME, None)
            .await
    });

    // wait for the state instead of a time: where the request starts and how late the pause ends
    // differ from machine to machine; the second attempt is under way for 600 ms
    let mut waiting = client.activity().since(0, |_| None);
    for _ in 0..100 {
        if waiting
            .entries
            .first()
            .is_some_and(|entry| entry.result == "no answer, asked again (1 of 2)")
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        waiting = client.activity().since(0, |_| None);
    }
    assert_eq!(waiting.waiting.len(), 1);
    assert_eq!(waiting.waiting[0].device, Some(SILENT));
    let open = &waiting.entries[0];
    assert!(open.open);
    assert!(
        open.took_ms.unwrap() >= 600,
        "waiting so far: the first attempt is over"
    );
    assert_eq!(open.result, "no answer, asked again (1 of 2)");

    assert!(request.await.unwrap().is_err());
    let ended = recorded(&client);
    let ended = &ended[0];
    assert_eq!(ended.service, "ReadProperty");
    assert_eq!(ended.what, "Device 4121 object-name");
    assert!(!ended.open);
    assert!(ended.problem);
    assert_eq!(
        ended.result.split(", ").next().unwrap(),
        "no answer (after 3 tries"
    );
    assert!(ended.took_ms.unwrap() >= 1800, "three attempts of 600 ms");
    let last_minute = client.activity().since(0, |_| None).last_minute;
    assert_eq!((last_minute.ok, last_minute.problems), (0, 1));
    drop(client);
    connection.close().await.unwrap();
}

#[tokio::test]
async fn a_write_appears_with_its_priority() {
    let _device = simulated_device(4131, "HC-01", 48_431, Segmentation::BOTH, valve()).await;
    let connection = connect(48_432).await;
    let client = &connection.client;
    let instance = scan::locate(client, None, Some(at(48_431).into()), WAIT)
        .await
        .unwrap();
    let value = typed::parse_value(ObjectType::ANALOG_OUTPUT, "42").unwrap();
    let valve = object(ObjectType::ANALOG_OUTPUT, 1);
    write::perform(client, instance, valve, Some(8), &Action::Write(value))
        .await
        .unwrap();

    let written = recorded(client)
        .into_iter()
        .find(|entry| entry.service == "WriteProperty")
        .expect("the write is listed");
    assert_eq!(written.device, Some(4131));
    assert_eq!(written.what, "Analog output 1 present-value @8");
    assert_eq!(written.result, "ok");
    connection.close().await.unwrap();
}

#[tokio::test]
async fn the_ring_keeps_the_latest_entries() {
    let _device = simulated_device(4141, "AHU-03", 48_441, Segmentation::BOTH, Vec::new()).await;
    let connection = connect(48_442).await;
    let client = &connection.client;
    let instance = scan::locate(client, None, Some(at(48_441).into()), WAIT)
        .await
        .unwrap();
    let name = object(ObjectType::DEVICE, instance);
    for _ in 0..KEPT + 10 {
        client
            .read_property_from_device(instance, name, PropertyIdentifier::OBJECT_NAME, None)
            .await
            .unwrap();
    }
    let kept = recorded(client);
    assert_eq!(kept.len(), KEPT);
    let newest = kept.last().unwrap().id;
    assert_eq!(kept[0].id, newest + 1 - KEPT as u64, "the oldest left");
    connection.close().await.unwrap();
}

#[tokio::test]
async fn an_after_of_an_earlier_run_of_the_server_returns_every_entry() {
    let _device = simulated_device(4151, "AHU-04", 48_451, Segmentation::BOTH, valve()).await;
    let state = on_loopback();
    let body = r#"{"interface":"127.0.0.1","port":48452,"address":"127.0.0.1:48451"}"#;
    search(&state, body).await;
    let all = traffic(&state, None).await;
    let next = all["next"].as_u64().unwrap();
    let restarted = traffic(&state, Some(next + 5000)).await;
    assert_eq!(
        entries(&restarted),
        entries(&all),
        "as if asked without after"
    );
}

#[tokio::test]
async fn the_who_is_for_one_device_is_listed() {
    const ABSENT: u32 = 4161;
    let connection = connect(48_462).await;
    let client = &connection.client;
    let missing = scan::locate(client, Some(ABSENT), None, Duration::from_millis(200)).await;
    assert!(missing.is_err(), "no device has this ID");
    let who_is = recorded(client)
        .into_iter()
        .find(|entry| entry.kind == "who_is")
        .expect("the Who-Is is listed");
    assert_eq!(who_is.what, format!("everywhere, ID {ABSENT}"));
    assert_eq!(who_is.result, "0 I-Am");
    assert_eq!(who_is.count, Some(0));
    assert!(!who_is.open);
    connection.close().await.unwrap();
}
