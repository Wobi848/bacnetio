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

/// The order is the order they were set aside in, not the times the files hold: a clock set back
/// must not make the newest recording the first to go.
#[tokio::test]
async fn a_clock_set_back_does_not_cost_the_newest_recording() {
    let dir = data_folder("clock");
    std::fs::create_dir_all(&dir).unwrap();
    let days = bacnetio::recording_backup::KEEP_EARLIER as u64 + 2;
    for day in (1..=days).rev() {
        let text = format!("Time;A\r\n2026-12-{day:02} 10:00:00;{day}\r\n");
        std::fs::write(dir.join("recording-utc.csv"), text).unwrap();
        session(&dir, 0);
    }
    let list = earlier(&session(&dir, 0)).await;
    // days 1 to 5 stay, newest first; day 6 and 7 were set aside first and are gone
    let newest = list[0]["from_ms"].as_u64().unwrap();
    let days_after: Vec<u64> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| (entry["from_ms"].as_u64().unwrap() - newest) / 86_400_000)
        .collect();
    assert_eq!(days_after, [0, 1, 2, 3, 4], "{list}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A file BACnetIO cannot read as its own is kept under another name (the number counts on from
/// the earlier recording before it); one with line feeds alone is read.
#[tokio::test]
async fn a_file_from_another_program_is_read_or_kept() {
    let dir = data_folder("foreign");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("recording-utc.csv"),
        "Time;A\n2026-12-22 10:00:00;20\n2026-12-22 10:00:10;21\n",
    )
    .unwrap();
    let list = earlier(&session(&dir, 0)).await;
    assert_eq!(list[0]["rows"], 2, "{list}");

    let foreign = "Zeit,Wert\n22.12.2026 10:00,20\n";
    std::fs::write(dir.join("recording-utc.csv"), foreign).unwrap();
    assert_eq!(
        earlier(&session(&dir, 0)).await.as_array().unwrap().len(),
        1
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("recording-unreadable-2.csv")).unwrap(),
        foreign
    );
    assert!(!dir.join("recording-utc.csv").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Stop, another point, Start: the values of the first recording are not written over.
#[tokio::test]
async fn other_points_in_one_session_do_not_overwrite_the_values_before() {
    let dir = data_folder("session");
    let state = session(&dir, 3);
    call(&state, Method::POST, "/api/recording/stop", "").await;
    assert_eq!(earlier(&state).await, json!([]));
    {
        let mut recording = bacnetio::locked(&state.recording);
        let first = recorded(ObjectType::ANALOG_INPUT, 1);
        recording.remove(first.device, first.object);
        let second = recorded(ObjectType::ANALOG_INPUT, 2);
        recording.add(second.clone()).unwrap();
        recording.record(SystemTime::UNIX_EPOCH, &[(second, Some(1.0))]);
    }
    call(&state, Method::POST, "/api/recording/stop", "").await;
    let list = earlier(&state).await;
    assert_eq!(
        (list[0]["rows"].clone(), list[0]["points"].clone()),
        (json!(3), json!(1))
    );
    assert!(dir.join("recording-utc.csv").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Clearing deletes the values on the page and their backup, not an earlier recording.
#[tokio::test]
async fn clearing_keeps_the_earlier_recordings() {
    let dir = data_folder("clear-earlier");
    let first = session(&dir, 2);
    call(&first, Method::POST, "/api/recording/stop", "").await;
    let state = session(&dir, 2);
    call(&state, Method::POST, "/api/recording/clear", "").await;
    assert_eq!(earlier(&state).await.as_array().unwrap().len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A stop and a clear at the same moment: the cleared values must not come back. The two run on
/// threads of their own (a `join!` polls both in one task, so one would always finish first).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stop_and_a_clear_at_once_leave_no_backup_of_cleared_values() {
    let dir = data_folder("race");
    let state = session(&dir, 20_000);
    for _ in 0..600 {
        let start = Arc::new(tokio::sync::Barrier::new(2));
        let both: Vec<_> = ["stop", "clear"]
            .into_iter()
            .map(|action| {
                let (state, start) = (Arc::clone(&state), Arc::clone(&start));
                tokio::spawn(async move {
                    start.wait().await;
                    call(
                        &state,
                        Method::POST,
                        &format!("/api/recording/{action}"),
                        "",
                    )
                    .await;
                })
            })
            .collect();
        for one in both {
            one.await.unwrap();
        }
        assert!(!dir.join("recording-utc.csv").exists());
        assert!(!dir.join("recording-utc.csv.tmp").exists());
        // the cleared values are gone for good: put some back for the next round
        let point = recorded(ObjectType::ANALOG_INPUT, 1);
        let mut recording = bacnetio::locked(&state.recording);
        for row in 0..20_000 {
            let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_798_000_000 + row);
            recording.record(time, &[(point.clone(), Some(1.0))]);
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

async fn remove_point(state: &Arc<AppState>, instance: u32) {
    let body = json!({ "device": 4001, "type": 0, "instance": instance }).to_string();
    let (status, _) = call(state, Method::POST, "/api/recording/points/remove", &body).await;
    assert_eq!(status, StatusCode::OK);
}

/// Stop, remove a point, "Clear values": the values of the point that is gone were never shown
/// any more, but the person has not saved them: they are kept.
#[tokio::test]
async fn clearing_after_a_point_was_removed_keeps_its_values() {
    let dir = data_folder("clear-removed");
    let state = session(&dir, 3);
    {
        let second = recorded(ObjectType::ANALOG_INPUT, 2);
        let mut recording = bacnetio::locked(&state.recording);
        recording.add(second.clone()).unwrap();
        recording.record(SystemTime::UNIX_EPOCH, &[(second, Some(1.0))]);
    }
    call(&state, Method::POST, "/api/recording/stop", "").await;
    remove_point(&state, 1).await;
    call(&state, Method::POST, "/api/recording/clear", "").await;
    assert!(!dir.join("recording-utc.csv").exists());
    let list = earlier(&state).await;
    assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
    assert_eq!(list[0]["points"], 2, "both points' values are kept");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Stop, remove a point, add the same point again, Start: its first round does not write over
/// the old values.
#[tokio::test]
async fn a_point_removed_and_added_again_does_not_overwrite_its_old_values() {
    let dir = data_folder("readd");
    let state = session(&dir, 3);
    call(&state, Method::POST, "/api/recording/stop", "").await;
    remove_point(&state, 1).await;
    {
        let point = recorded(ObjectType::ANALOG_INPUT, 1);
        let mut recording = bacnetio::locked(&state.recording);
        recording.add(point.clone()).unwrap();
        recording.record(SystemTime::UNIX_EPOCH, &[(point, Some(1.0))]);
    }
    call(&state, Method::POST, "/api/recording/stop", "").await;
    let list = earlier(&state).await;
    assert_eq!(list.as_array().unwrap().len(), 1, "{list}");
    assert_eq!(list[0]["rows"], 3);
    assert!(dir.join("recording-utc.csv").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A discarded number is not given to another recording: a second window with an old list would
/// discard a recording it has never seen.
#[tokio::test]
async fn a_discarded_number_is_not_given_again() {
    let dir = data_folder("numbers");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("recording-utc.csv"),
        "Time;A\r\n2026-12-22 10:00:00;1\r\n",
    )
    .unwrap();
    let state = session(&dir, 0);
    let first = earlier(&state).await[0]["id"].as_u64().unwrap();
    call(
        &state,
        Method::POST,
        &format!("/api/recording/earlier/{first}/discard"),
        "",
    )
    .await;
    std::fs::write(
        dir.join("recording-utc.csv"),
        "Time;A\r\n2026-12-22 11:00:00;2\r\n",
    )
    .unwrap();
    let again = session(&dir, 0);
    let second = earlier(&again).await[0]["id"].as_u64().unwrap();
    assert_ne!(first, second);
    std::fs::remove_dir_all(&dir).unwrap();
}
