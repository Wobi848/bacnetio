//! A recording as a technician leaves it running: hours, many points, a clock that moves.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use bacnet_objects::analog::AnalogInputObject;
use bacnet_objects::traits::BACnetObject;
use bacnet_server::server::BACnetServer;
use bacnet_transport::bip::BipTransport;
use bacnet_types::enums::ObjectType;
use bacnet_types::enums::{EngineeringUnits, Segmentation};
use bacnet_types::primitives::ObjectIdentifier;
use bacnetio::export;
use bacnetio::record::{Mode, RecordedPoint, Recording};
use bacnetio::server::{self, AppState};
use common::{call, simulated_device};
use serde_json::json;
use tower::ServiceExt;

fn point(instance: u32) -> RecordedPoint {
    RecordedPoint {
        device: 1001,
        object: ObjectIdentifier::new(ObjectType::ANALOG_INPUT, instance).unwrap(),
        name: Some(format!("Zone {instance} temp")),
        units: None,
    }
}

async fn get(state: &Arc<AppState>, path: &str) -> (StatusCode, Vec<u8>, Duration) {
    let request = Request::builder()
        .method(Method::GET)
        .uri(path)
        .body(Body::empty())
        .unwrap();
    let began = Instant::now();
    let response = server::router(Arc::clone(state))
        .oneshot(request)
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, bytes.to_vec(), began.elapsed())
}

fn filled(points: u32, seconds: u64) -> Arc<AppState> {
    let state = Arc::new(AppState::default());
    let mut recording = state.recording.lock().unwrap();
    for instance in 0..points {
        recording.add(point(instance)).unwrap();
    }
    let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    for second in 0..seconds {
        let values: Vec<_> = (0..points)
            .map(|instance| (point(instance), Some(20.0 + second as f64 / 100.0)))
            .collect();
        recording.record(start + Duration::from_secs(second), &values);
    }
    drop(recording);
    state
}

fn json(bytes: &[u8]) -> serde_json::Value {
    serde_json::from_slice(bytes).unwrap()
}

#[tokio::test]
async fn a_page_that_holds_the_values_asks_only_for_the_newer_ones() {
    let state = filled(3, 100);
    let (_, whole, _) = get(&state, "/api/recording").await;
    let whole = json(&whole);
    let first = &whole["points"][0];
    assert_eq!(first["samples"].as_array().unwrap().len(), 100);
    assert_eq!(first["count"], 100);
    let newest = first["samples"][94][0].as_u64().unwrap();
    let (_, newer, _) = get(&state, &format!("/api/recording?since={newest}")).await;
    let newer = json(&newer);
    assert_eq!(newer["points"][0]["samples"].as_array().unwrap().len(), 5);
    assert_eq!(
        newer["points"][0]["count"], 100,
        "the count is of all the point holds"
    );
    let (_, none, _) = get(&state, "/api/recording?since=99999999999999").await;
    assert!(
        json(&none)["points"][2]["samples"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn eight_hours_of_twenty_points_come_out_as_a_csv_row_per_second() {
    let state = filled(20, 8 * 3600);
    let (status, csv, _) = get(&state, "/api/recording.csv?offset_min=60").await;
    assert_eq!(status, StatusCode::OK);
    let csv = String::from_utf8(csv).unwrap();
    assert_eq!(csv.lines().count(), 1 + 8 * 3600);
}

/// A device's report as the session hands it over: at the clock's time, one point.
fn report(recording: &mut Recording, wall: SystemTime, value: f64) {
    let object = point(0).object;
    recording.record_report(1001, object, wall, Some(value));
}

#[test]
fn a_clock_set_back_keeps_the_recording_in_order() {
    let mut recording = Recording::default();
    recording.add(point(0)).unwrap();
    recording.set_mode(1001, point(0).object, Mode::Cov);
    let noon = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    report(&mut recording, noon, 1.0);
    report(&mut recording, noon + Duration::from_secs(60), 2.0);
    // five minutes back: the next reports carry earlier times than the ones before
    report(&mut recording, noon - Duration::from_secs(240), 3.0);
    report(&mut recording, noon - Duration::from_secs(239), 4.0);
    let times: Vec<_> = recording.series()[0]
        .samples
        .iter()
        .map(|sample| sample.time)
        .collect();
    assert_eq!(times.len(), 4);
    assert!(
        times.windows(2).all(|pair| pair[0] <= pair[1]),
        "the times never run back: {times:?}"
    );
    let csv = export::recording_csv(&recording, 0);
    let values: Vec<_> = csv
        .lines()
        .skip(1)
        .map(|line| line.rsplit(';').next().unwrap().to_string())
        .collect();
    assert_eq!(
        values,
        ["1", "2", "3", "4"],
        "the rows keep the order they were measured in"
    );
}

#[test]
fn clearing_forgets_the_set_back_clock() {
    let mut recording = Recording::default();
    let now = Instant::now();
    let noon = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    recording.stamp(noon, now);
    let back = recording.stamp(
        noon - Duration::from_secs(300),
        now + Duration::from_secs(1),
    );
    assert!(back > noon, "set back: the time goes on from the last one");
    recording.clear_samples();
    assert_eq!(
        recording.stamp(noon - Duration::from_secs(300), now),
        noon - Duration::from_secs(300)
    );
}

#[test]
fn a_start_after_a_stop_leaves_a_gap_and_the_first_start_nothing() {
    let mut recording = Recording::default();
    recording.add(point(0)).unwrap();
    let noon = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    recording.begin_run();
    assert!(
        recording.series()[0].samples.is_empty(),
        "nothing was measured, so nothing is marked"
    );
    recording.record(noon, &[(point(0), Some(21.0))]);
    recording.begin_run();
    recording.begin_run();
    let samples: Vec<_> = recording.series()[0]
        .samples
        .iter()
        .map(|sample| (sample.time, sample.value))
        .collect();
    assert_eq!(
        samples,
        [(noon, Some(21.0)), (noon + Duration::from_millis(1), None)],
        "one gap right after the last value"
    );
}

#[test]
fn a_slow_reading_does_not_put_its_time_before_a_later_one() {
    let mut recording = Recording::default();
    recording.add(point(0)).unwrap();
    let noon = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    recording.record(noon + Duration::from_secs(10), &[(point(0), Some(2.0))]);
    recording.record(noon + Duration::from_secs(5), &[(point(0), Some(1.0))]);
    let times: Vec<_> = recording.series()[0]
        .samples
        .iter()
        .map(|sample| sample.time)
        .collect();
    assert!(times[0] <= times[1]);
}

async fn analog_device(instance: u32, name: &str, port: u16) -> BACnetServer<BipTransport> {
    let mut input = AnalogInputObject::new(1, "Room", EngineeringUnits::DEGREES_CELSIUS).unwrap();
    input.set_present_value(21.0);
    let objects: Vec<Box<dyn BACnetObject>> = vec![Box::new(input)];
    simulated_device(instance, name, port, Segmentation::NONE, objects).await
}

/// A session that found the devices at `ports` and records the input of each.
async fn recording_session(
    folder: &std::path::Path,
    own_port: u16,
    devices: &[(u32, u16)],
) -> Arc<AppState> {
    let mut state = AppState::with_data_dir(folder.to_path_buf()).unwrap();
    state.loopback = true;
    let state = Arc::new(state);
    for (device, port) in devices {
        let body = json!({"interface": "127.0.0.1", "port": own_port, "address": format!("127.0.0.1:{port}")});
        let (status, answer) = call(
            &state,
            Method::POST,
            "/api/devices/locate",
            &body.to_string(),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{answer}");
        let body = json!({"device": device, "type": 0, "instance": 1});
        let (status, answer) = call(
            &state,
            Method::POST,
            "/api/recording/points",
            &body.to_string(),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{answer}");
    }
    state
}

async fn start(state: &Arc<AppState>, interval_s: u64) {
    let body = json!({ "interval_s": interval_s }).to_string();
    let (status, answer) = call(state, Method::POST, "/api/recording/start", &body).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
}

async fn samples_of(state: &Arc<AppState>, device: u32) -> Vec<serde_json::Value> {
    let (_, recording) = call(state, Method::GET, "/api/recording", "").await;
    let point = recording["points"]
        .as_array()
        .unwrap()
        .iter()
        .find(|point| point["device"] == device)
        .unwrap();
    point["samples"].as_array().unwrap().clone()
}

#[tokio::test]
async fn a_device_that_goes_off_does_not_slow_the_recording_of_the_others() {
    let folder = std::env::temp_dir().join(format!("bacnetio-everyday-off-{}", std::process::id()));
    let _alive = analog_device(4501, "Alive room", 49_311).await;
    let mut going = analog_device(4502, "Going room", 49_312).await;
    let state = recording_session(&folder, 49_310, &[(4501, 49_311), (4502, 49_312)]).await;
    start(&state, 1).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    going.stop().await.unwrap();
    let before = samples_of(&state, 4501).await.len();
    tokio::time::sleep(Duration::from_secs(8)).await;
    let gained = samples_of(&state, 4501).await.len() - before;
    call(&state, Method::POST, "/api/recording/stop", "").await;
    assert!(
        gained >= 6,
        "the live point is read every second while the other is off: {gained} in 8 s"
    );
    assert!(
        samples_of(&state, 4502)
            .await
            .iter()
            .any(|sample| sample[1].is_null()),
        "the device that went off shows as a gap"
    );
    let _ = std::fs::remove_dir_all(folder);
}

/// The next round may be an hour away: what the first one brought must not wait for it.
#[tokio::test]
async fn the_first_round_is_on_disk_as_soon_as_every_device_was_read() {
    let folder =
        std::env::temp_dir().join(format!("bacnetio-everyday-first-{}", std::process::id()));
    let _one = analog_device(4503, "Room one", 49_314).await;
    let _two = analog_device(4504, "Room two", 49_315).await;
    let state = recording_session(&folder, 49_313, &[(4503, 49_314), (4504, 49_315)]).await;
    start(&state, 3600).await;
    let mut saved = String::new();
    for _ in 0..50 {
        saved = std::fs::read_to_string(folder.join("recording-utc.csv")).unwrap_or_default();
        if saved.contains(";21;21") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    call(&state, Method::POST, "/api/recording/stop", "").await;
    let _ = std::fs::remove_dir_all(folder);
    assert!(saved.contains(";21;21"), "both values are saved: {saved:?}");
}

#[tokio::test]
async fn a_recording_that_cannot_be_saved_says_why_and_goes_on() {
    let folder =
        std::env::temp_dir().join(format!("bacnetio-everyday-full-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let state = Arc::new(AppState::with_data_dir(folder.clone()).unwrap());
    {
        let mut recording = state.recording.lock().unwrap();
        recording.add(point(0)).unwrap();
        recording.record(SystemTime::UNIX_EPOCH, &[(point(0), Some(1.0))]);
    }
    // the data folder is gone and a file stands in its place: nothing can be written there
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::write(&folder, "not a folder").unwrap();
    let (status, recording) = call(&state, Method::POST, "/api/recording/stop", "").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        recording["save_error"]
            .as_str()
            .is_some_and(|reason| !reason.is_empty()),
        "the answer says why: {recording}"
    );
    assert_eq!(
        recording["points"][0]["samples"].as_array().unwrap().len(),
        1
    );
    // the folder is back: the next save works and the warning goes
    std::fs::remove_file(&folder).unwrap();
    std::fs::create_dir_all(&folder).unwrap();
    let (_, recording) = call(&state, Method::POST, "/api/recording/stop", "").await;
    assert!(recording["save_error"].is_null(), "{recording}");
    let _ = std::fs::remove_dir_all(folder);
}
