//! Scanning a device's object list on its own: small from the start on slow links, a pause between
//! requests, and going on at the last entry after the device stopped answering part way (field
//! report 2026-11-26: object lists on an MS/TP trunk at 9600 baud stopped at 97 and 93 of 118).

mod common;

use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use axum::http::{Method, StatusCode};
use bacnet_objects::analog::AnalogInputObject;
use bacnet_objects::traits::BACnetObject;
use bacnet_types::enums::{EngineeringUnits, Segmentation};
use bacnetio::address::Address;
use bacnetio::limits::Limits;
use bacnetio::object_list::{self, Pace, Partial};
use bacnetio::observe::Event;
use bacnetio::scan;
use bacnetio::waiting::{Timing, Timings};
use common::{at, call, on_loopback, search, simulated_device};
use serde_json::Value;

/// Twelve sensors and the device object.
const ENTRIES: u32 = 13;
/// Entries read before the link breaks.
const BEFORE_BREAK: usize = 5;

fn sensors() -> Vec<Box<dyn BACnetObject>> {
    (0..ENTRIES - 1)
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

/// A client that gives up on `device` after half a second, so a broken link fails fast.
async fn impatient(port: u16, device: u32, link: u16) -> bacnetio::connection::Connection {
    let mut timings = Timings::default();
    timings.devices.insert(
        device,
        Timing {
            timeout_ms: Some(500),
            retries: Some(0),
        },
    );
    let connection = common::connect_waiting(port, timings).await;
    connection
        .client
        .add_device(device, &Address::Ip(at(link)).mac())
        .await
        .unwrap();
    connection
}

#[tokio::test]
async fn a_list_that_stopped_part_way_goes_on_at_its_last_entry() {
    const DEVICE: u32 = 2701;
    let _device = simulated_device(DEVICE, "Room 1", 48_050, Segmentation::NONE, sensors()).await;
    let (requests, cut) = common::breaking_link(48_051, 48_050).await;
    let connection = impatient(48_052, DEVICE, 48_051).await;
    let small = Pace {
        small: true,
        ..Pace::default()
    };
    let asked = Mutex::new(Vec::new());
    let observe = |event: Event<'_>| match event {
        Event::Listed { read, .. } if read == BEFORE_BREAK => cut.store(true, Ordering::SeqCst),
        Event::Request(request) => asked.lock().unwrap().push(request.what),
        _ => {}
    };

    let mut list = Partial::default();
    let first = object_list::read_on(
        &connection.client,
        DEVICE,
        Limits::ASSUMED,
        small,
        &mut list,
        &observe,
    )
    .await;
    assert!(first.is_err(), "the broken link fails the list");
    assert_eq!(list.count, Some(ENTRIES));
    assert_eq!(list.objects.len(), BEFORE_BREAK);
    assert!(!list.silent, "it answered before the link broke");
    // small from the start: no request for the whole list, though the limits allow segments
    assert!(
        !asked
            .lock()
            .unwrap()
            .iter()
            .any(|what| what == "ReadProperty object-list"),
        "{asked:?}"
    );

    cut.store(false, Ordering::SeqCst);
    let before = requests.load(Ordering::SeqCst);
    asked.lock().unwrap().clear();
    let paced = Pace {
        pause: Duration::from_millis(50),
        ..small
    };
    let started = Instant::now();
    object_list::read_on(
        &connection.client,
        DEVICE,
        Limits::ASSUMED,
        paced,
        &mut list,
        &|event| {
            if let Event::Request(request) = event {
                asked.lock().unwrap().push(request.what);
            }
        },
    )
    .await
    .unwrap();

    connection.close().await.unwrap();
    assert!(list.is_complete());
    let rest = ENTRIES as usize - BEFORE_BREAK;
    assert_eq!(requests.load(Ordering::SeqCst) - before, rest);
    assert_eq!(
        asked.lock().unwrap().first().map(String::as_str),
        Some("ReadProperty object-list[6]")
    );
    assert!(started.elapsed() >= Duration::from_millis(50) * rest as u32);
    let unique: std::collections::HashSet<_> = list.objects.iter().collect();
    assert_eq!(unique.len(), ENTRIES as usize);
}

/// The search keeps what it read of a list that stopped, for the device list and for going on.
#[tokio::test]
async fn the_search_keeps_a_list_that_stopped_part_way() {
    const DEVICE: u32 = 2702;
    let _device = simulated_device(DEVICE, "Room 2", 48_060, Segmentation::NONE, sensors()).await;
    let (_, cut) = common::breaking_link(48_061, 48_060).await;
    let connection = impatient(48_062, DEVICE, 48_061).await;
    let (listed, mut progress) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Some((_, read, _)) = progress.recv().await {
            if read >= BEFORE_BREAK {
                cut.store(true, Ordering::SeqCst);
            }
        }
    });
    let small = Pace {
        small: true,
        ..Pace::default()
    };

    let list = scan::read_object_list(&connection.client, DEVICE, small, &listed).await;

    connection.close().await.unwrap();
    assert!(list.error.is_some());
    assert_eq!(list.objects, None);
    assert_eq!(list.total, Some(ENTRIES as usize));
    assert!(list.partial.len() >= BEFORE_BREAK, "{:?}", list.partial);
    assert_eq!(list.read, list.partial.len());
    let known = list.known();
    assert_eq!(known.count, Some(ENTRIES));
    assert_eq!(known.objects, list.partial);
}

/// A device that answers nothing is told apart from one whose list stopped part way.
#[tokio::test]
async fn a_list_without_any_answer_is_marked_silent() {
    const DEVICE: u32 = 2704;
    let (_, cut) = common::breaking_link(48_191, 48_190).await;
    cut.store(true, Ordering::SeqCst);
    let connection = impatient(48_192, DEVICE, 48_191).await;
    let (listed, _progress) = tokio::sync::mpsc::unbounded_channel();

    let list = scan::read_object_list(&connection.client, DEVICE, Pace::default(), &listed).await;

    connection.close().await.unwrap();
    assert!(list.silent, "{:?}", list.error);
    assert_eq!(list.read, 0);
}

/// The scan's state and the device as the finished search shows it, once the scan ended.
async fn scan_ended(state: &std::sync::Arc<bacnetio::server::AppState>, device: u32) -> Value {
    let path = format!("/api/devices/{device}/object-list");
    for _ in 0..100 {
        let (_, progress) = call(state, Method::GET, &path, "").await;
        if progress["state"] != "running" {
            return progress;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the scan of the list ends");
}

async fn shown_list(state: &std::sync::Arc<bacnetio::server::AppState>) -> Value {
    let (_, found) = call(state, Method::GET, "/api/scan", "").await;
    found["devices"][0]["objects"].clone()
}

/// A complete list read again stays until the new one is complete, a reading that is stopped
/// leaves it as well, and neither a reading nor a new search starts while the list is scanned:
/// the search would replace the devices the scan writes into.
#[tokio::test]
async fn a_complete_list_stays_while_it_is_read_again_or_read_with_the_points() {
    const DEVICE: u32 = 2703;
    let _device = simulated_device(DEVICE, "Room 3", 48_070, Segmentation::NONE, sensors()).await;
    let state = on_loopback();
    let found = search(
        &state,
        r#"{"interface":"127.0.0.1","port":48071,"address":"127.0.0.1:48070","sweep":false,"object_lists":true}"#,
    )
    .await;
    assert_eq!(found["state"], "done", "{found}");
    let complete = shown_list(&state).await;
    assert_eq!(complete["done"], true, "{complete}");
    let path = format!("/api/devices/{DEVICE}/object-list");

    // the pause holds the scan before its first entry until it is stopped
    let (status, started) = call(&state, Method::POST, &path, r#"{"pause_ms":10000}"#).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert_eq!(started["state"], "running");
    let (status, _) = call(
        &state,
        Method::POST,
        &format!("/api/devices/{DEVICE}/read"),
        "",
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "no reading while the list is scanned"
    );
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
        "no search while a list is scanned"
    );
    let (status, _) = call(&state, Method::POST, &format!("{path}/stop"), "").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let stopped = scan_ended(&state, DEVICE).await;
    assert_eq!(stopped["state"], "stopped");
    assert_eq!(stopped["device"]["objects"], complete, "the kept list");
    assert_eq!(shown_list(&state).await, complete);

    let reading = format!("/api/devices/{DEVICE}/read");
    let (status, _) = call(&state, Method::POST, &reading, "").await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = call(&state, Method::POST, &format!("{reading}/stop"), "").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(
        shown_list(&state).await,
        complete,
        "a stopped reading loses no list"
    );

    // without a pause the list is read again completely
    let (status, _) = call(&state, Method::POST, &path, r#"{"pause_ms":0}"#).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(scan_ended(&state, DEVICE).await["state"], "done");
    assert_eq!(shown_list(&state).await, complete);
}

/// The reading of the device, once it ended.
async fn reading_ended(state: &std::sync::Arc<bacnetio::server::AppState>, device: u32) -> Value {
    let path = format!("/api/devices/{device}/read");
    for _ in 0..200 {
        let (_, progress) = call(state, Method::GET, &path, "").await;
        if progress["state"] != "running" {
            return progress;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the reading ends");
}

/// Every request a reading made for the object list, besides taking the known one.
fn list_requests(reading: &Value) -> Vec<String> {
    reading["requests"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|request| request["what"].as_str())
        .filter(|what| what.contains("object-list"))
        .map(str::to_string)
        .collect()
}

/// A complete list from the search is taken by every reading, the first and the next ones, and
/// only the values are read: on a slow bus every request counts. Only a list scan asks again.
#[tokio::test]
async fn a_reading_takes_a_complete_list_every_time() {
    const DEVICE: u32 = 2704;
    let _device = simulated_device(DEVICE, "Room 4", 48_080, Segmentation::NONE, sensors()).await;
    let state = on_loopback();
    let found = search(
        &state,
        r#"{"interface":"127.0.0.1","port":48081,"address":"127.0.0.1:48080","sweep":false,"object_lists":true}"#,
    )
    .await;
    assert_eq!(found["state"], "done", "{found}");
    let reading = format!("/api/devices/{DEVICE}/read");
    for round in ["first", "second"] {
        let (status, _) = call(&state, Method::POST, &reading, "").await;
        assert_eq!(status, StatusCode::OK);
        let ended = reading_ended(&state, DEVICE).await;
        assert_eq!(ended["state"], "done", "{round}: {ended}");
        assert_eq!(ended["points"].as_array().unwrap().len(), ENTRIES as usize);
        assert_eq!(
            list_requests(&ended),
            Vec::<String>::new(),
            "{round} reading asks nothing of the list"
        );
        let requests: Vec<_> = ended["requests"].as_array().unwrap().iter().collect();
        assert!(
            requests
                .iter()
                .any(|request| request["what"] == "Object list from the search, 13 entries"),
            "{round}: {requests:?}"
        );
    }
}

/// Entries a reading adds to a partial list stay with the device when the reading is stopped.
#[tokio::test]
async fn a_stopped_reading_keeps_the_entries_it_added_to_the_list() {
    const DEVICE: u32 = 2705;
    /// More than one answer holds, so the list comes in parts of 100.
    const MANY: u32 = 400;
    let many = (0..MANY - 1)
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
        .collect();
    let _device = simulated_device(DEVICE, "Room 5", 48_082, Segmentation::NONE, many).await;
    let (_, cut) = common::slow_breaking_link(48_083, 48_082, Duration::from_millis(300)).await;
    let state = on_loopback();
    let (status, answer) = call(
        &state,
        Method::POST,
        "/api/scan",
        r#"{"interface":"127.0.0.1","port":48084,"address":"127.0.0.1:48083","sweep":false,"timeout_ms":1000,"retries":0,"object_lists":true}"#,
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED, "{answer}");
    // the link breaks once the search has the first part of the list
    let found = loop {
        let (_, scan) = call(&state, Method::GET, "/api/scan", "").await;
        if scan["devices"][0]["objects"]["read"].as_u64().unwrap_or(0) > 0 {
            cut.store(true, Ordering::SeqCst);
        }
        if scan["state"] != "running" {
            break scan;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert_eq!(found["state"], "done", "{found}");
    let searched = found["devices"][0]["objects"]["read"].as_u64().unwrap();
    assert!((1..u64::from(MANY)).contains(&searched), "{found}");

    cut.store(false, Ordering::SeqCst);
    let path = format!("/api/devices/{DEVICE}/read");
    let (status, _) = call(&state, Method::POST, &path, "").await;
    assert_eq!(status, StatusCode::OK);
    loop {
        let (_, progress) = call(&state, Method::GET, &path, "").await;
        assert_eq!(
            progress["state"], "running",
            "stopped before the list is complete"
        );
        if progress["listed"].as_u64().unwrap() > searched {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let (status, _) = call(&state, Method::POST, &format!("{path}/stop"), "").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, stopped) = call(&state, Method::GET, &path, "").await;
    assert_ne!(stopped["state"], "running");
    let listed = stopped["listed"].as_u64().unwrap();
    assert!(listed < u64::from(MANY), "{listed}");
    let kept = shown_list(&state).await;
    assert_eq!(kept["read"], listed, "{kept}");
    assert_eq!(kept["total"], MANY);
    assert_eq!(kept["done"], false);
    assert!(kept["error"].is_string(), "{kept}");
}

/// A scan or a reading that still runs when another site is opened writes nothing into it, not
/// even how far it is; and a site opened from memory does not call its lists complete before
/// they are read again.
#[tokio::test]
async fn a_scan_or_reading_of_a_site_left_writes_nothing_into_the_next() {
    const DEVICE: u32 = 2706;
    let _device = simulated_device(DEVICE, "Room 6", 48_085, Segmentation::NONE, sensors()).await;
    common::slow_link(48_086, 48_085, Duration::from_millis(300)).await;
    let dir = std::env::temp_dir().join(format!("bacnetio-site-left-{}", std::process::id()));
    // left over from an aborted run
    let _ = std::fs::remove_dir_all(&dir);
    let mut state = bacnetio::server::AppState::with_data_dir(dir.clone()).unwrap();
    state.loopback = true;
    let state = std::sync::Arc::new(state);
    let found = search(
        &state,
        r#"{"interface":"127.0.0.1","port":48087,"address":"127.0.0.1:48086","sweep":false,"object_lists":true}"#,
    )
    .await;
    assert_eq!(found["state"], "done", "{found}");
    let (_, sites) = call(&state, Method::GET, "/api/sites", "").await;
    let name = sites[0]["name"].as_str().unwrap().to_string();
    let open = serde_json::json!({ "name": name }).to_string();
    let scan = format!("/api/devices/{DEVICE}/object-list");
    let reading = format!("/api/devices/{DEVICE}/read");

    for start in [(scan.as_str(), r#"{"pause_ms":0}"#), (reading.as_str(), "")] {
        let (status, _) = call(&state, Method::POST, start.0, start.1).await;
        assert_eq!(status, StatusCode::OK, "{}", start.0);
        // the slow link holds the first answer until the site is opened again
        let (status, _) = call(&state, Method::POST, "/api/sites/open", &open).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (_, opened) = call(&state, Method::GET, &scan, "").await;
        tokio::time::sleep(Duration::from_millis(2000)).await;
        let (_, later) = call(&state, Method::GET, &scan, "").await;
        assert_eq!(later["state"], "idle", "{}: {later}", start.0);
        assert_eq!(
            later["device"]["objects"], opened["device"]["objects"],
            "{}",
            start.0
        );
        let (_, read) = call(&state, Method::GET, &reading, "").await;
        assert_eq!(read["state"], "idle", "{}: {read}", start.0);
    }

    // the site keeps the number of entries, not the list: it says so until the list is read
    let remembered = shown_list(&state).await;
    assert_eq!(remembered["remembered"], true, "{remembered}");
    assert_eq!(remembered["total"], ENTRIES);
    let (status, _) = call(&state, Method::POST, &scan, r#"{"pause_ms":0}"#).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(scan_ended(&state, DEVICE).await["state"], "done");
    let read = shown_list(&state).await;
    assert_eq!(read["remembered"], Value::Null, "{read}");
    assert_eq!(read["done"], true);
    assert_eq!(read["total"], ENTRIES);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A stop of the scan of one device while a request is on its way lets that request end and
/// keeps its answer, and the scan says it is running until then.
#[tokio::test]
async fn a_stop_of_one_list_keeps_the_answer_of_the_request_in_flight() {
    const DEVICE: u32 = 2707;
    /// More than one answer holds, so the list comes in parts of 100.
    const MANY: u32 = 400;
    let many = (0..MANY - 1)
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
        .collect();
    let _device = simulated_device(DEVICE, "Room 7", 48_088, Segmentation::NONE, many).await;
    common::slow_link(48_089, 48_088, Duration::from_millis(600)).await;
    let state = on_loopback();
    let found = search(
        &state,
        r#"{"interface":"127.0.0.1","port":48090,"address":"127.0.0.1:48089","sweep":false}"#,
    )
    .await;
    assert_eq!(found["state"], "done", "{found}");
    let path = format!("/api/devices/{DEVICE}/object-list");
    let (status, _) = call(&state, Method::POST, &path, r#"{"pause_ms":0}"#).await;
    assert_eq!(status, StatusCode::OK);
    // without a pause the request for the next entries is sent as the first part comes in
    loop {
        let (_, progress) = call(&state, Method::GET, &path, "").await;
        assert_eq!(progress["state"], "running", "{progress}");
        if progress["read"].as_u64().unwrap() >= 100 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    let (status, _) = call(&state, Method::POST, &format!("{path}/stop"), "").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, waiting) = call(&state, Method::GET, &path, "").await;
    let stopped = scan_ended(&state, DEVICE).await;

    assert_eq!(
        waiting["state"], "running",
        "waits for the answer: {waiting}"
    );
    assert_eq!(stopped["state"], "stopped", "{stopped}");
    assert_eq!(stopped["read"], 200, "{stopped}");
    let kept = shown_list(&state).await;
    assert_eq!(kept["read"], 200, "{kept}");
    assert_eq!(kept["done"], false);
}
