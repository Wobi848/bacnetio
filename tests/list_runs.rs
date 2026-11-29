//! Reading the object lists of all devices after the search, in the background: every list read
//! and kept with the site, one device at a time on an MS/TP bus, a stop that keeps what was read
//! and a next run that goes on there (docs/concept-search-stages.md section 2.2).

mod common;

use std::sync::Arc;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use bacnet_objects::analog::AnalogInputObject;
use bacnet_objects::traits::BACnetObject;
use bacnet_types::enums::{EngineeringUnits, Segmentation};
use bacnetio::server::AppState;
use common::{Behind, call, on_loopback, search, simulated_device, simulated_router};
use serde_json::Value;

const RUN: &str = "/api/object-lists";

fn sensors(count: u32) -> Vec<Box<dyn BACnetObject>> {
    (0..count)
        .map(|instance| {
            Box::new(
                AnalogInputObject::new(
                    instance,
                    format!("Sensor {instance}"),
                    EngineeringUnits::PERCENT,
                )
                .unwrap(),
            ) as Box<dyn BACnetObject>
        })
        .collect()
}

/// The run, once it ended.
async fn run_ended(state: &Arc<AppState>) -> Value {
    for _ in 0..400 {
        let (_, run) = call(state, Method::GET, RUN, "").await;
        if run["state"] != "running" {
            return run;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the run over the object lists ends");
}

/// The run, once the first device's list has at least `read` entries.
async fn run_read(state: &Arc<AppState>, read: u64) -> Value {
    for _ in 0..200 {
        let (_, run) = call(state, Method::GET, RUN, "").await;
        if run["devices"][0]["objects"]["read"].as_u64() >= Some(read) {
            return run;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the list reaches {read} entries");
}

fn a_search(device_port: u16) -> String {
    format!(
        r#"{{"interface":"127.0.0.1","port":48713,"address":"127.0.0.1:{device_port}","sweep":false}}"#
    )
}

/// After a search without the lists, one run reads all of them, and the site keeps them; the
/// requests that cannot be served are refused in words.
#[tokio::test]
async fn one_run_reads_every_list_and_the_site_keeps_them() {
    let mut devices = Vec::new();
    for (instance, port) in [(2801, 48_710), (2802, 48_711), (2803, 48_712)] {
        devices
            .push(simulated_device(instance, "Room", port, Segmentation::NONE, sensors(12)).await);
    }
    let dir = std::env::temp_dir().join(format!("bacnetio-list-run-{}", std::process::id()));
    // left over from an aborted run
    let _ = std::fs::remove_dir_all(&dir);
    let mut state = AppState::with_data_dir(dir.clone()).unwrap();
    state.loopback = true;
    let state = Arc::new(state);
    let (status, _) = call(&state, Method::POST, RUN, "{}").await;
    assert_eq!(status, StatusCode::CONFLICT, "no devices before a search");
    // each search of one address adds its device to the site
    for port in [48_710, 48_711, 48_712] {
        let found = search(&state, &a_search(port)).await;
        assert_eq!(found["state"], "done", "{found}");
    }

    for (body, refused) in [
        (r#"{"pause_ms":10001}"#, StatusCode::BAD_REQUEST),
        (r#"{"devices":[]}"#, StatusCode::BAD_REQUEST),
        (r#"{"devices":[2801,999]}"#, StatusCode::NOT_FOUND),
    ] {
        let (status, answer) = call(&state, Method::POST, RUN, body).await;
        assert_eq!(status, refused, "{body}: {answer}");
    }
    let (status, started) = call(&state, Method::POST, RUN, "{}").await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert_eq!(started["total"], 3);
    let run = run_ended(&state).await;

    for device in &mut devices {
        device.stop().await.unwrap();
    }
    assert_eq!(run["state"], "done", "{run}");
    assert_eq!(run["ended"], 3);
    let (_, scan) = call(&state, Method::GET, "/api/scan", "").await;
    let site = std::fs::read_to_string(dir.join("site.json")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let site: Value = serde_json::from_str(&site).unwrap();
    for shown in [&run["devices"], &scan["devices"], &site["scan"]["devices"]] {
        let lists: Vec<_> = shown
            .as_array()
            .unwrap()
            .iter()
            .map(|device| {
                (
                    device["objects"]["done"].clone(),
                    device["objects"]["total"].clone(),
                )
            })
            .collect();
        assert_eq!(lists, vec![(true.into(), 13.into()); 3], "{shown}");
    }
}

/// Two devices on MS/TP network 36 and one on 37, all behind one router.
fn trunks() -> Vec<Behind> {
    [(36, 18, 3618), (36, 19, 3619), (37, 5, 3705)]
        .into_iter()
        .map(|(network, station, instance)| Behind {
            network,
            station,
            instance,
        })
        .collect()
}

/// Behind the same MS/TP router the lists are read one device after another, never two at once:
/// a slow bus gets slower with every request more on it.
#[tokio::test]
async fn behind_one_mstp_router_one_list_is_read_at_a_time() {
    let router = simulated_router(48_715, trunks()).await;
    let state = on_loopback();
    let found = search(
        &state,
        r#"{"interface":"127.0.0.1","port":48716,"bbmd":"127.0.0.1:48715","sweep":false}"#,
    )
    .await;
    assert_eq!(found["state"], "done", "{found}");
    let before = router.asked().len();

    let (status, started) = call(&state, Method::POST, RUN, "{}").await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let run = run_ended(&state).await;

    assert_eq!(run["ended"], 3, "{run}");
    let asked = router.asked()[before..].to_vec();
    let mut turns = asked.clone();
    turns.dedup();
    let mut stations = turns.clone();
    stations.sort_unstable();
    stations.dedup();
    assert_eq!(stations, vec![5, 18, 19], "{asked:?}");
    assert_eq!(turns.len(), 3, "each device in one turn: {asked:?}");
}

/// A stop keeps the entries read; the next run goes on after the last of them instead of starting
/// again, and a device opened while its list is read reads the rest itself.
#[tokio::test]
async fn a_stopped_run_goes_on_where_each_list_stopped() {
    const DEVICE: u32 = 2811;
    // too long for one answer of a device without segmentation: it is read in parts of 100
    const OBJECTS: u64 = 401;
    let mut device =
        simulated_device(DEVICE, "Plant", 48_718, Segmentation::NONE, sensors(400)).await;
    let state = on_loopback();
    let found = search(
        &state,
        r#"{"interface":"127.0.0.1","port":48719,"address":"127.0.0.1:48718","sweep":false}"#,
    )
    .await;
    assert_eq!(found["state"], "done", "{found}");

    let (status, started) = call(&state, Method::POST, RUN, r#"{"pause_ms":400}"#).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert_eq!(
        (started["total"].clone(), started["ended"].clone()),
        (1.into(), 0.into())
    );
    let (status, _) = call(&state, Method::POST, RUN, "{}").await;
    assert_eq!(status, StatusCode::CONFLICT, "one run at a time");
    let (status, _) = call(
        &state,
        Method::POST,
        "/api/scan",
        r#"{"interface":"127.0.0.1"}"#,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "no search while the lists are read"
    );
    run_read(&state, 100).await;
    let (status, _) = call(&state, Method::POST, &format!("{RUN}/stop"), "").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let stopped = run_ended(&state).await;
    assert_eq!(stopped["state"], "stopped", "{stopped}");
    let kept = stopped["devices"][0]["objects"].clone();
    let read = kept["read"].as_u64().unwrap();
    assert!((100..OBJECTS).contains(&read), "{kept}");
    assert_eq!(kept["total"], OBJECTS);
    assert_eq!(kept["done"], false);

    // the pause holds the next run before its first request, long enough to see where it starts
    let (status, _) = call(&state, Method::POST, RUN, r#"{"pause_ms":300}"#).await;
    assert_eq!(status, StatusCode::OK);
    let (_, scan) = call(
        &state,
        Method::GET,
        &format!("/api/devices/{DEVICE}/object-list"),
        "",
    )
    .await;
    assert_eq!(scan["read"], read, "goes on after entry {read}: {scan}");
    let run = run_ended(&state).await;
    assert_eq!(
        (run["state"].clone(), run["ended"].clone()),
        ("done".into(), 1.into())
    );
    let whole = &run["devices"][0]["objects"];
    assert_eq!(
        (whole["done"].clone(), whole["total"].clone()),
        (true.into(), OBJECTS.into())
    );
    assert_eq!(whole["types"]["0"], 400, "every sensor once: {whole}");

    // a complete list counts as read at once, without a request
    let (_, again) = call(&state, Method::POST, RUN, "{}").await;
    assert_eq!(
        (again["total"].clone(), again["ended"].clone()),
        (1.into(), 1.into())
    );
    device.stop().await.unwrap();
}

/// Opening a device while the run reads its list reads the list with the points, going on from
/// where the run got to, instead of being refused.
#[tokio::test]
async fn a_device_opened_during_the_run_reads_its_list_first() {
    const DEVICE: u32 = 2812;
    let mut device =
        simulated_device(DEVICE, "Plant", 48_721, Segmentation::NONE, sensors(400)).await;
    let state = on_loopback();
    let found = search(
        &state,
        r#"{"interface":"127.0.0.1","port":48722,"address":"127.0.0.1:48721","sweep":false}"#,
    )
    .await;
    assert_eq!(found["state"], "done", "{found}");
    let (status, _) = call(&state, Method::POST, RUN, r#"{"pause_ms":2000}"#).await;
    assert_eq!(status, StatusCode::OK);
    // the run's scan has the list: a device read before that leaves the run nothing to read
    let own = format!("/api/devices/{DEVICE}/object-list");
    let mut claimed = false;
    for _ in 0..100 {
        let (_, scan) = call(&state, Method::GET, &own, "").await;
        claimed = scan["state"] == "running";
        if claimed {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(claimed, "the run starts on the list");

    let reading = format!("/api/devices/{DEVICE}/read");
    let (status, answer) = call(&state, Method::POST, &reading, "").await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let run = run_ended(&state).await;
    assert_eq!(run["ended"], 1, "{run}");
    let mut points = Value::Null;
    for _ in 0..400 {
        let (_, progress) = call(&state, Method::GET, &reading, "").await;
        if progress["state"] != "running" {
            points = progress;
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    device.stop().await.unwrap();
    assert_eq!(points["state"], "done", "{points}");
    assert_eq!(points["total"], 401);
}

/// A stop while a request is on its way lets it end and keeps its answer: on a slow bus that
/// answer cost the most.
#[tokio::test]
async fn a_stop_keeps_the_answer_of_the_request_in_flight() {
    const DEVICE: u32 = 2813;
    let mut device =
        simulated_device(DEVICE, "Plant", 48_723, Segmentation::NONE, sensors(400)).await;
    common::slow_link(48_724, 48_723, Duration::from_millis(600)).await;
    let state = on_loopback();
    let found = search(
        &state,
        r#"{"interface":"127.0.0.1","port":48725,"address":"127.0.0.1:48724","sweep":false}"#,
    )
    .await;
    assert_eq!(found["state"], "done", "{found}");

    let (status, _) = call(&state, Method::POST, RUN, r#"{"pause_ms":0}"#).await;
    assert_eq!(status, StatusCode::OK);
    // without a pause the request for the next entries is sent as the first part comes in
    run_read(&state, 100).await;
    let (status, _) = call(&state, Method::POST, &format!("{RUN}/stop"), "").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let stopped = run_ended(&state).await;

    device.stop().await.unwrap();
    assert_eq!(stopped["state"], "stopped", "{stopped}");
    assert_eq!(stopped["devices"][0]["objects"]["read"], 200, "{stopped}");
}

/// A list scanned on its own when the run comes to it is left to that scan: the run says it
/// skipped the device, and does not count the list as read while it is still being read.
#[tokio::test]
async fn a_list_scanned_on_its_own_is_skipped_not_counted_as_read() {
    const DEVICE: u32 = 2814;
    let mut device =
        simulated_device(DEVICE, "Plant", 48_726, Segmentation::NONE, sensors(400)).await;
    let state = on_loopback();
    let found = search(
        &state,
        r#"{"interface":"127.0.0.1","port":48727,"address":"127.0.0.1:48726","sweep":false}"#,
    )
    .await;
    assert_eq!(found["state"], "done", "{found}");
    let own = format!("/api/devices/{DEVICE}/object-list");
    // the pause holds the scan of its own before its first request for entries
    let (status, _) = call(&state, Method::POST, &own, r#"{"pause_ms":3000}"#).await;
    assert_eq!(status, StatusCode::OK);

    let (status, started) = call(&state, Method::POST, RUN, "{}").await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let run = run_ended(&state).await;
    let (_, scan) = call(&state, Method::GET, &own, "").await;
    call(&state, Method::POST, &format!("{own}/stop"), "").await;

    device.stop().await.unwrap();
    assert_eq!(
        scan["state"], "running",
        "the scan of its own goes on: {scan}"
    );
    assert_eq!(run["state"], "done", "{run}");
    assert_eq!(
        (run["total"].clone(), run["ended"].clone()),
        (1.into(), 0.into()),
        "{run}"
    );
    assert_eq!(run["skipped"], serde_json::json!([DEVICE]), "{run}");
    assert_eq!(run["devices"][0]["objects"]["done"], false, "{run}");
}
