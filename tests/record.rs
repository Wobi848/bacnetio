mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use axum::http::{Method, StatusCode};
use bacnet_objects::analog::AnalogInputObject;
use bacnet_objects::binary::BinaryValueObject;
use bacnet_objects::traits::BACnetObject;
use bacnet_types::enums::{EngineeringUnits, ObjectType, Segmentation};
use bacnet_types::primitives::ObjectIdentifier;
use bacnetio::record::{self, RecordedPoint, Recording};
use bacnetio::server::AppState;
use bacnetio::watch::{self, Watch};
use bacnetio::{export, scan};
use common::{at, call, connect, simulated_device, text};
use serde_json::json;

const WAIT: Duration = Duration::from_millis(500);

fn recorded(object_type: ObjectType, instance: u32) -> RecordedPoint {
    RecordedPoint {
        device: 4001,
        object: ObjectIdentifier::new(object_type, instance).unwrap(),
        name: None,
        units: None,
    }
}

#[tokio::test]
async fn samples_numbers_and_gaps_into_the_csv() {
    let mut supply =
        AnalogInputObject::new(1, "Supply air temp", EngineeringUnits::DEGREES_CELSIUS).unwrap();
    supply.set_present_value(21.5);
    let pump = BinaryValueObject::new(2, "Pump").unwrap();
    let objects: Vec<Box<dyn BACnetObject>> = vec![Box::new(supply), Box::new(pump)];
    let mut device = simulated_device(4001, "AHU-04", 47995, Segmentation::BOTH, objects).await;
    let connection = connect(47996).await;
    scan::locate(&connection.client, None, Some(at(47995).into()), WAIT)
        .await
        .unwrap();

    let points = vec![
        recorded(ObjectType::ANALOG_INPUT, 1),
        recorded(ObjectType::BINARY_VALUE, 2),
        recorded(ObjectType::ANALOG_INPUT, 99),
    ];
    let watch = Mutex::new(Watch::default());
    let mut values = Vec::new();
    for point in &points {
        let value = watch::current_value(&watch, &connection.client, point.device, point.object)
            .await
            .ok()
            .and_then(|(live, _)| record::number(&live.value));
        values.push(value);
    }

    connection.close().await.unwrap();
    device.stop().await.unwrap();
    assert_eq!(values, vec![Some(21.5), Some(0.0), None]);

    let mut recording = Recording::default();
    for point in &points {
        recording.add(point.clone()).unwrap();
    }
    let round: Vec<_> = points.into_iter().zip(values).collect();
    recording.record(SystemTime::UNIX_EPOCH, &round);
    let csv = export::recording_csv(&recording, 0);
    assert!(csv.contains("1970-01-01 00:00:00;21.5;0;\r\n"), "{csv}");
}

/// A data folder of its own; what an earlier test left is gone.
fn data_folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bacnetio-record-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// A bacnetio on the folder, as after starting the program; `rows` of one point at 10 s apart.
fn session(dir: &Path, rows: u64) -> Arc<AppState> {
    let state = Arc::new(AppState::with_data_dir(dir.to_path_buf()).unwrap());
    if rows > 0 {
        let point = recorded(ObjectType::ANALOG_INPUT, 1);
        let mut recording = bacnetio::locked(&state.recording);
        recording.add(point.clone()).unwrap();
        for row in 0..rows {
            let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_798_000_000 + row * 10);
            recording.record(time, &[(point.clone(), Some(20.0 + row as f64))]);
        }
    }
    state
}

async fn earlier(state: &Arc<AppState>) -> serde_json::Value {
    let (status, list) = call(state, Method::GET, "/api/recording/earlier", "").await;
    assert_eq!(status, StatusCode::OK);
    list
}

/// Stopping saves at once (not only every minute), so the values are there after a restart; the
/// earlier recording says what it holds and is offered as the page's CSV.
#[tokio::test]
async fn a_stopped_recording_is_there_after_a_restart() {
    let dir = data_folder("restart");
    let state = session(&dir, 3);
    assert_eq!(earlier(&state).await, json!([]));
    let (status, _) = call(&state, Method::POST, "/api/recording/stop", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(dir.join("recording-utc.csv").exists(), "stop saves");

    let again = session(&dir, 0);
    let list = earlier(&again).await;
    assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
    let id = list[0]["id"].as_u64().unwrap();
    assert_eq!(list[0]["rows"], 3);
    assert_eq!(list[0]["points"], 1);
    assert_eq!(list[0]["from_ms"], 1_798_000_000_000u64);
    assert_eq!(list[0]["to_ms"], 1_798_000_020_000u64);
    // the recording itself is not resumed
    let (_, now) = call(&again, Method::GET, "/api/recording", "").await;
    assert_eq!(now["running"], false);
    assert_eq!(now["points"], json!([]));

    // the same CSV as the page exports, in the viewer's time zone
    let (_, utc) = text(&again, &format!("/api/recording/earlier/{id}/csv")).await;
    let (_, local) = text(
        &again,
        &format!("/api/recording/earlier/{id}/csv?offset_min=60"),
    )
    .await;
    assert!(utc.contains("2026-12-23 04:26:40;20\r\n"), "{utc}");
    assert!(local.contains("2026-12-23 05:26:40;20\r\n"), "{local}");
    assert!(utc.starts_with("\u{FEFF}Time;4001 Analog input 1"), "{utc}");

    // a new recording leaves it alone, and saves under its own name
    {
        let mut recording = bacnetio::locked(&again.recording);
        let point = recorded(ObjectType::ANALOG_INPUT, 2);
        recording.add(point.clone()).unwrap();
        recording.record(SystemTime::UNIX_EPOCH, &[(point, Some(1.0))]);
    }
    call(&again, Method::POST, "/api/recording/stop", "").await;
    assert_eq!(earlier(&again).await, list);
    assert!(dir.join("recording-utc.csv").exists());

    // discarding asks for nothing here (the page asks); it answers what is left
    let (status, left) = call(
        &again,
        Method::POST,
        &format!("/api/recording/earlier/{id}/discard"),
        "",
    )
    .await;
    assert_eq!((status, left), (StatusCode::OK, json!([])));
    let (status, _) = call(
        &again,
        Method::POST,
        &format!("/api/recording/earlier/{id}/discard"),
        "",
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = text(&again, &format!("/api/recording/earlier/{id}/csv")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Clearing the values drops their backup too, or a restart would bring them back.
#[tokio::test]
async fn cleared_values_do_not_come_back_after_a_restart() {
    let dir = data_folder("clear");
    let state = session(&dir, 2);
    call(&state, Method::POST, "/api/recording/stop", "").await;
    assert!(dir.join("recording-utc.csv").exists());
    call(&state, Method::POST, "/api/recording/clear", "").await;
    assert!(!dir.join("recording-utc.csv").exists());
    assert_eq!(earlier(&session(&dir, 0)).await, json!([]));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A crash while writing cuts the last line: the rest still reads.
#[tokio::test]
async fn a_line_cut_off_by_a_crash_spoils_nothing() {
    let dir = data_folder("cut");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("recording-utc.csv"),
        "\u{FEFF}Time;4001 Analog input 1\r\n2026-12-22 10:00:00;20\r\n2026-12-22 10:00:10;21\r\n2026-12-22 10:00:2",
    )
    .unwrap();
    let list = earlier(&session(&dir, 0)).await;
    assert_eq!(list[0]["rows"], 2, "{list}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The folder does not grow without end: the newest few earlier recordings stay.
#[tokio::test]
async fn only_the_newest_earlier_recordings_are_kept() {
    let dir = data_folder("limit");
    std::fs::create_dir_all(&dir).unwrap();
    for day in 1..=7 {
        let text = format!("Time;A\r\n2026-12-{day:02} 10:00:00;{day}\r\n");
        std::fs::write(dir.join("recording-utc.csv"), text).unwrap();
        session(&dir, 0);
    }
    let list = earlier(&session(&dir, 0)).await;
    assert_eq!(
        list.as_array().unwrap().len(),
        bacnetio::recording_backup::KEEP_EARLIER
    );
    assert_eq!(list[0]["rows"], 1);
    let newest = list[0]["from_ms"].as_u64().unwrap();
    let oldest = list[4]["from_ms"].as_u64().unwrap();
    assert_eq!((newest - oldest) / 86_400_000, 4, "days 7 down to 3");
    std::fs::remove_dir_all(&dir).unwrap();
}
