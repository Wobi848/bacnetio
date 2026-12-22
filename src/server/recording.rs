//! The recording: which points, sampling in the background, and the data for chart and CSV.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant, SystemTime};

use axum::Json;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;

use super::ApiError;
use super::devices::object_id;
use super::json::ObjectRef;
use super::session::{AppState, Shared};
use crate::connection::Client;
use crate::points::{self, Point};
use crate::present;
use crate::record::{self, MIN_INTERVAL, Mode, RecordedPoint};
use crate::recording_backup;
use crate::watch;
use crate::{activity, export};

const BACKUP_EVERY: Duration = Duration::from_secs(60);

/// The background task that samples, and its interval.
pub struct Sampler {
    task: JoinHandle<()>,
    interval: Duration,
}

#[derive(Serialize)]
pub struct RecordingView {
    running: bool,
    interval_s: Option<u64>,
    points: Vec<SeriesView>,
}

#[derive(Serialize)]
struct SeriesView {
    device: u32,
    #[serde(flatten)]
    object: ObjectRef,
    name: Option<String>,
    units: Option<String>,
    /// `[milliseconds since 1970, value or null]`, oldest first.
    samples: Vec<(u64, Option<f64>)>,
    mode: Mode,
    cov_refused: bool,
}

pub async fn recording(State(state): State<Shared>) -> Json<RecordingView> {
    let interval = crate::locked(&state.sampler)
        .as_ref()
        .map(|sampler| sampler.interval);
    let recording = crate::locked(&state.recording);
    let points = recording
        .series()
        .iter()
        .map(|series| SeriesView {
            device: series.point.device,
            object: ObjectRef::new(series.point.object),
            name: series.point.name.clone(),
            units: series.point.units.map(present::unit_text),
            samples: series
                .samples
                .iter()
                .map(|sample| (crate::unix_time::millis(sample.time), sample.value))
                .collect(),
            mode: series.mode,
            cov_refused: series.cov_refused,
        })
        .collect();
    Json(RecordingView {
        running: interval.is_some(),
        interval_s: interval.map(|interval| interval.as_secs()),
        points,
    })
}

/// A number that changes when the recording's points, their modes or whether it runs change, or its
/// samples are cleared; not with each sample, which the page asks for itself while it runs.
pub(super) fn revision(state: &AppState) -> u64 {
    let running = crate::locked(&state.sampler)
        .as_ref()
        .map(|sampler| sampler.interval);
    let mut hasher = DefaultHasher::new();
    running.hash(&mut hasher);
    for series in crate::locked(&state.recording).series() {
        (
            series.point.device,
            series.point.object.object_type().to_raw(),
            series.point.object.instance_number(),
        )
            .hash(&mut hasher);
        (
            std::mem::discriminant(&series.mode),
            series.cov_refused,
            series.samples.is_empty(),
        )
            .hash(&mut hasher);
    }
    hasher.finish()
}

#[derive(Deserialize)]
pub struct PointRequest {
    device: u32,
    #[serde(rename = "type")]
    object_type: u32,
    instance: u32,
}

/// Adds a point; its name and unit are read from the device once.
pub async fn add_point(
    State(state): State<Shared>,
    Json(request): Json<PointRequest>,
) -> Result<Json<RecordingView>, ApiError> {
    let object = object_id(request.object_type, request.instance)?;
    let client = state.client_for(request.device, None).await?;
    let mut point = Point::new(object);
    points::read_single(&client, request.device, &mut point, &|_| {}).await;
    crate::locked(&state.recording)
        .add(RecordedPoint {
            device: request.device,
            object,
            name: point.name,
            units: point.units,
        })
        .map_err(ApiError::conflict)?;
    Ok(recording(State(state)).await)
}

pub async fn remove_point(
    State(state): State<Shared>,
    Json(request): Json<PointRequest>,
) -> Result<Json<RecordingView>, ApiError> {
    let object = object_id(request.object_type, request.instance)?;
    remove_with_backup(&state, request.device, object)?;
    Ok(recording(State(state)).await)
}

#[derive(Deserialize)]
pub struct ModeRequest {
    device: u32,
    #[serde(rename = "type")]
    object_type: u32,
    instance: u32,
    mode: Mode,
}

/// Poll a point at the interval, or record every report its device sends.
pub async fn set_mode(
    State(state): State<Shared>,
    Json(request): Json<ModeRequest>,
) -> Result<Json<RecordingView>, ApiError> {
    let object = object_id(request.object_type, request.instance)?;
    let found = crate::locked(&state.recording).set_mode(request.device, object, request.mode);
    if !found {
        return Err(ApiError::bad_request("this point is not in the recording"));
    }
    Ok(recording(State(state)).await)
}

#[derive(Deserialize)]
pub struct StartRequest {
    interval_s: u64,
}

/// Starts sampling, or changes the interval of a running recording.
pub async fn start(
    State(state): State<Shared>,
    Json(request): Json<StartRequest>,
) -> Result<Json<RecordingView>, ApiError> {
    let interval = Duration::from_secs(request.interval_s);
    if interval < MIN_INTERVAL {
        return Err(ApiError::bad_request(format!(
            "the interval must be at least {} s",
            MIN_INTERVAL.as_secs()
        )));
    }
    if crate::locked(&state.recording).series().is_empty() {
        return Err(ApiError::conflict("add a point to the recording first"));
    }
    state.client().await?;
    let task = tokio::spawn(activity::carried(sample_forever(
        Arc::clone(&state),
        interval,
    )));
    let old = crate::locked(&state.sampler).replace(Sampler { task, interval });
    if let Some(old) = old {
        old.task.abort();
    }
    Ok(recording(State(state)).await)
}

/// Stopping saves what was measured since the last backup.
pub async fn stop(State(state): State<Shared>) -> Json<RecordingView> {
    if let Some(sampler) = crate::locked(&state.sampler).take() {
        sampler.task.abort();
    }
    save_backup(&state);
    recording(State(state)).await
}

/// Drops the samples, keeps the points; the backup of the dropped samples goes too, but not
/// the earlier recordings.
pub async fn clear(State(state): State<Shared>) -> Result<Json<RecordingView>, ApiError> {
    clear_with_backup(&state)?;
    Ok(recording(State(state)).await)
}

#[derive(Deserialize)]
pub struct CsvQuery {
    /// The viewer's offset from UTC in minutes, for local times.
    #[serde(default)]
    pub(super) offset_min: i32,
}

pub async fn csv(State(state): State<Shared>, Query(query): Query<CsvQuery>) -> impl IntoResponse {
    let recording = crate::locked(&state.recording);
    (
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"recording.csv\"",
            ),
        ],
        export::recording_csv(&recording, query.offset_min),
    )
}

/// Takes the client anew each round and lets go of it between rounds: a search on another
/// adapter can close the old connection, and the recording goes on with the new one.
async fn sample_forever(state: Shared, interval: Duration) {
    let mut ticks = tokio::time::interval(interval);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    // None until the first round is saved
    let mut saved: Option<Instant> = None;
    // the connection the last round asked over: a new one has no subscriptions and no values yet
    let mut asked_over: Option<Weak<Client>> = None;
    let mut in_gap = false;
    let mut save_now = false;
    loop {
        ticks.tick().await;
        match state.client().await {
            Ok(client) => {
                let same = asked_over
                    .as_ref()
                    .is_some_and(|last| std::ptr::eq(last.as_ptr(), Arc::as_ptr(&client)));
                asked_over = Some(Arc::downgrade(&client));
                in_gap = false;
                // the first round is saved at once: a crash in the first minute loses nothing
                save_now = saved.is_none();
                sample_round(&state, &client, !same).await;
            }
            Err(_) if state.adapter_outage() => {
                record_gap(&state);
                // the values before the adapter went are the ones worth keeping
                save_now = !in_gap;
                in_gap = true;
            }
            Err(_) => {}
        }
        if save_now || saved.is_some_and(|saved| saved.elapsed() >= BACKUP_EVERY) {
            save_backup(&state);
            saved = Some(Instant::now());
            save_now = false;
        }
    }
}

/// One round over `client`: every point read, or for a point on change of value, subscribed and
/// read once when `first` (the report comes by itself after, see session.rs).
async fn sample_round(state: &AppState, client: &Client, first: bool) {
    let points = crate::locked(&state.recording).points_with_mode();
    let time = SystemTime::now();
    let mut round = Vec::with_capacity(points.len());
    for (point, mode) in points {
        // among devices that share an ID, the one BACnetIO works with, or no value at all
        if state.aim_at_used(client, point.device).await.is_err() {
            round.push((point, None));
            continue;
        }
        if mode == Mode::Cov {
            let reporting =
                watch::keep_subscribed(&state.watch, client, point.device, point.object).await;
            if !reporting {
                crate::locked(&state.recording).cov_refused(point.device, point.object);
            } else if !first {
                // the reports come in by themselves (session.rs); only the start needs a value,
                // since a device reports again only when the value changes
                continue;
            }
        }
        let value = watch::read_now(client, point.device, point.object)
            .await
            .ok()
            .and_then(|(live, _)| record::number(&live.value));
        round.push((point, value));
    }
    crate::locked(&state.recording).record(time, &round);
}

/// A round with no value for any point, while the adapter of the trunk is pulled out: the chart
/// shows the gap, and the recording goes on once bacnetio joined the trunk again.
fn record_gap(state: &AppState) {
    let mut recording = crate::locked(&state.recording);
    let round: Vec<_> = recording
        .points_with_mode()
        .into_iter()
        .map(|(point, _)| (point, None))
        .collect();
    recording.record(SystemTime::now(), &round);
}

/// Writes the recording to the data folder, so a crash or an empty battery loses at most a
/// minute; a recording without values leaves no new file. Times are UTC: the server does not
/// know the viewer's time zone. The backup is locked from building the CSV to writing it, so the
/// sampler, a stop and a clear never write over each other.
pub(super) fn save_backup(state: &AppState) {
    let mut backup = crate::locked(&state.recording_backup);
    let csv = recording_csv(state);
    let written = backup.keep(csv.as_deref());
    warn_if_failed(state, written);
}

/// The person cleared the values: their backup goes with them. The values are cleared in any
/// case; when the copy cannot be deleted the answer says so.
fn clear_with_backup(state: &AppState) -> Result<(), ApiError> {
    let mut backup = crate::locked(&state.recording_backup);
    crate::locked(&state.recording).clear_samples();
    backup.clear().map_err(|reason| {
        ApiError::internal(format!(
            "the values are cleared, but their saved copy could not be deleted: {reason}"
        ))
    })
}

/// Takes a point out of the recording. Its values are saved first and the file is kept apart
/// under a name of its own when the point had any: a new recording with the same point, or
/// another set of points, must not write over them. When that fails the point stays.
fn remove_with_backup(
    state: &AppState,
    device: u32,
    object: bacnet_types::primitives::ObjectIdentifier,
) -> Result<(), ApiError> {
    let mut backup = crate::locked(&state.recording_backup);
    let (has_values, measured) = {
        let recording = crate::locked(&state.recording);
        let has_values = recording.series().iter().any(|series| {
            series.point.device == device
                && series.point.object == object
                && !series.samples.is_empty()
        });
        (has_values, recording.measured())
    };
    if has_values && !backup.holds_all(measured) {
        let kept = backup
            .keep(recording_csv(state).as_deref())
            .and_then(|()| backup.keep_apart(measured));
        kept.map_err(|reason| {
            ApiError::internal(format!(
                "the values of the point could not be kept, so it stays in the recording: {reason}"
            ))
        })?;
    }
    crate::locked(&state.recording).remove(device, object);
    Ok(())
}

/// The recording as the CSV of the backup; none while there are no values.
fn recording_csv(state: &AppState) -> Option<String> {
    let recording = crate::locked(&state.recording);
    recording
        .series()
        .iter()
        .any(|series| !series.samples.is_empty())
        .then(|| export::recording_csv(&recording, 0))
}

fn warn_if_failed(state: &AppState, written: std::io::Result<()>) {
    let (Some(dir), Err(reason)) = (&state.data_dir, written) else {
        return;
    };
    crate::messages::notice!(
        "Warning: cannot save the recording to {}: {reason}",
        dir.join(recording_backup::BACKUP_FILE).display()
    );
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    /// A stop and a clear at the same moment: a stop that built its file before the clear and
    /// writes it after would bring the cleared values back. So whoever saves holds the backup
    /// before it looks at the values. The test holds the values, so that the save stands there.
    #[test]
    fn a_save_holds_the_backup_while_it_builds_the_file() {
        let state = Arc::new(AppState::default());
        let values = crate::locked(&state.recording);
        let (began, begun) = mpsc::channel();
        let saving = std::thread::spawn({
            let state = Arc::clone(&state);
            move || {
                began.send(()).unwrap();
                save_backup(&state);
            }
        });
        begun.recv().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while state.recording_backup.try_lock().is_ok() {
            assert!(
                Instant::now() < deadline,
                "the values are read without holding the backup"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(values);
        saving.join().unwrap();
    }
}
