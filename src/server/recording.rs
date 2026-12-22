//! The recording: which points, sampling in the background, and the data for chart and CSV.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant, SystemTime};

use axum::Json;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use tokio::task::{JoinHandle, JoinSet};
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
use crate::scan;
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
    /// Why the last save to the data folder failed (disk full, folder read-only); the recording
    /// goes on in memory. None while saving works or there is no data folder.
    save_error: Option<String>,
    points: Vec<SeriesView>,
}

#[derive(Serialize)]
struct SeriesView {
    device: u32,
    #[serde(flatten)]
    object: ObjectRef,
    name: Option<String>,
    units: Option<String>,
    /// `[milliseconds since 1970, value or null]`, oldest first; with `since`, only the newer ones.
    samples: Vec<(u64, Option<f64>)>,
    /// How many samples the point holds, so a page that asked for the newer ones can tell whether
    /// it still has the rest.
    count: usize,
    mode: Mode,
    cov_refused: bool,
}

#[derive(Deserialize)]
pub struct RecordingQuery {
    /// Only the samples after this time (milliseconds since 1970): a page that has the earlier
    /// ones does not fetch hours of values every two seconds.
    since: Option<u64>,
}

pub async fn recording(
    State(state): State<Shared>,
    Query(query): Query<RecordingQuery>,
) -> Json<RecordingView> {
    Json(view(&state, query.since))
}

/// The whole recording, as every change of it answers.
fn whole(state: &AppState) -> Json<RecordingView> {
    Json(view(state, None))
}

fn view(state: &AppState, since: Option<u64>) -> RecordingView {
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
            samples: newer_samples(&series.samples, since),
            count: series.samples.len(),
            mode: series.mode,
            cov_refused: series.cov_refused,
        })
        .collect();
    RecordingView {
        running: interval.is_some(),
        interval_s: interval.map(|interval| interval.as_secs()),
        save_error: crate::locked(&state.recording_save_failure).clone(),
        points,
    }
}

/// The samples as the page gets them, after `since` when it is given.
fn newer_samples(
    samples: &std::collections::VecDeque<record::Sample>,
    since: Option<u64>,
) -> Vec<(u64, Option<f64>)> {
    let mut newer: Vec<_> = samples
        .iter()
        .rev()
        .map(|sample| (crate::unix_time::millis(sample.time), sample.value))
        .take_while(|(time, _)| since.is_none_or(|since| *time > since))
        .collect();
    newer.reverse();
    newer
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
    Ok(whole(&state))
}

pub async fn remove_point(
    State(state): State<Shared>,
    Json(request): Json<PointRequest>,
) -> Result<Json<RecordingView>, ApiError> {
    let object = object_id(request.object_type, request.instance)?;
    remove_with_backup(&state, request.device, object)?;
    Ok(whole(&state))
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
    Ok(whole(&state))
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
    if crate::locked(&state.sampler).is_none() {
        crate::locked(&state.recording).begin_run();
    }
    let task = tokio::spawn(activity::carried(sample_forever(
        Arc::clone(&state),
        interval,
    )));
    let old = crate::locked(&state.sampler).replace(Sampler { task, interval });
    if let Some(old) = old {
        old.task.abort();
    }
    Ok(whole(&state))
}

/// Stopping saves what was measured since the last backup.
pub async fn stop(State(state): State<Shared>) -> Json<RecordingView> {
    if let Some(sampler) = crate::locked(&state.sampler).take() {
        sampler.task.abort();
    }
    save_backup(&state);
    whole(&state)
}

/// Drops the samples, keeps the points; the backup of the dropped samples goes too, but not
/// the earlier recordings.
pub async fn clear(State(state): State<Shared>) -> Result<Json<RecordingView>, ApiError> {
    clear_with_backup(&state)?;
    Ok(whole(&state))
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
    // None until the first values are saved
    let mut saved: Option<Instant> = None;
    // the connection the last round asked over: a new one has no subscriptions and no values yet
    let mut asked_over: Option<Weak<Client>> = None;
    let mut in_gap = false;
    let mut readers = Readers::default();
    loop {
        // a save is due after a minute; the first values are saved at once, and a round that the
        // next one follows only after more than that as soon as it is complete
        let mut save_now = false;
        tokio::select! {
            _ = ticks.tick() => match state.client().await {
                Ok(client) => {
                    let same = asked_over
                        .as_ref()
                        .is_some_and(|last| std::ptr::eq(last.as_ptr(), Arc::as_ptr(&client)));
                    asked_over = Some(Arc::downgrade(&client));
                    in_gap = false;
                    readers.start_round(&state, &client, !same);
                }
                Err(_) if state.adapter_outage() => {
                    record_gap(&state);
                    // the values before the adapter went are the ones worth keeping
                    save_now = !in_gap;
                    in_gap = true;
                }
                Err(_) => {}
            },
            Some(_) = readers.tasks.join_next() => {
                save_now = saved.is_none() || (interval >= BACKUP_EVERY && readers.tasks.is_empty());
            }
        }
        if save_now || saved.is_some_and(|saved| saved.elapsed() >= BACKUP_EVERY) {
            save_backup(&state);
            saved = Some(Instant::now());
        }
    }
}

/// What is read one device after the other: an MS/TP bus only gets slower with every request more
/// on it. A device on BACnet/IP stands for itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Lane {
    Bus(scan::Bus),
    Device(u32),
}

fn lane_of(devices: &[scan::Device], instance: u32) -> Lane {
    devices
        .iter()
        .find(|device| device.instance == instance)
        .and_then(scan::mstp_bus)
        .map_or(Lane::Device(instance), Lane::Bus)
}

/// The lanes being read: a round does not wait for them, so a device that is off (a read of it takes
/// seconds to fail) slows only the devices on its own MS/TP bus. A lane still being read when the
/// next round begins is skipped in it: its points have no sample for that round.
#[derive(Default)]
struct Readers {
    tasks: JoinSet<()>,
    busy: Arc<Mutex<HashSet<Lane>>>,
}

/// Marks a lane as being read until dropped, also when its reading fails with a panic.
struct Reading {
    lane: Lane,
    busy: Arc<Mutex<HashSet<Lane>>>,
}

impl Drop for Reading {
    fn drop(&mut self) {
        crate::locked(&self.busy).remove(&self.lane);
    }
}

impl Readers {
    fn begin(&self, lane: Lane) -> Option<Reading> {
        crate::locked(&self.busy).insert(lane).then(|| Reading {
            lane,
            busy: Arc::clone(&self.busy),
        })
    }

    /// One round over `client`: every point read, or for a point on change of value, subscribed and
    /// read once when `first` (the report comes by itself after, see session.rs). Each lane is
    /// read in a task of its own, which stores its values under the time of the round.
    fn start_round(&mut self, state: &Shared, client: &Arc<Client>, first: bool) {
        let (points, time) = {
            let mut recording = crate::locked(&state.recording);
            let time = recording.stamp(SystemTime::now(), Instant::now());
            (recording.points_with_mode(), time)
        };
        let mut lanes: HashMap<Lane, BTreeMap<u32, Vec<(RecordedPoint, Mode)>>> = HashMap::new();
        {
            let devices = crate::locked(&state.devices);
            for (point, mode) in points {
                lanes
                    .entry(lane_of(&devices, point.device))
                    .or_default()
                    .entry(point.device)
                    .or_default()
                    .push((point, mode));
            }
        }
        for (lane, devices) in lanes {
            let Some(reading) = self.begin(lane) else {
                continue;
            };
            let (state, client) = (Arc::clone(state), Arc::clone(client));
            self.tasks.spawn(activity::carried(async move {
                let _reading = reading;
                for (device, points) in devices {
                    let values = read_device(&state, &client, device, points, first).await;
                    crate::locked(&state.recording).record(time, &values);
                }
            }));
        }
    }
}

/// The points of one device, one after the other.
async fn read_device(
    state: &AppState,
    client: &Client,
    device: u32,
    points: Vec<(RecordedPoint, Mode)>,
    first: bool,
) -> Vec<(RecordedPoint, Option<f64>)> {
    // among devices that share an ID, the one BACnetIO works with, or no value at all
    let usable = state.aim_at_used(client, device).await.is_ok();
    let mut read = Vec::with_capacity(points.len());
    for (point, mode) in points {
        if !usable {
            read.push((point, None));
        } else if let Some(value) = measure(state, client, &point, mode, first).await {
            read.push((point, value));
        }
    }
    read
}

/// The value of a point now; none at all (outer `None`) for a point on change of value that
/// reports by itself.
async fn measure(
    state: &AppState,
    client: &Client,
    point: &RecordedPoint,
    mode: Mode,
    first: bool,
) -> Option<Option<f64>> {
    if mode == Mode::Cov {
        let reporting =
            watch::keep_subscribed(&state.watch, client, point.device, point.object).await;
        if !reporting {
            crate::locked(&state.recording).cov_refused(point.device, point.object);
        } else if !first {
            // the reports come in by themselves (session.rs); only the start needs a value,
            // since a device reports again only when the value changes
            return None;
        }
    }
    let value = watch::read_now(client, point.device, point.object)
        .await
        .ok()
        .and_then(|(live, _)| record::number(&live.value));
    Some(value)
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
    let time = recording.stamp(SystemTime::now(), Instant::now());
    recording.record(time, &round);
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
    *crate::locked(&state.recording_save_failure) = written.as_ref().err().map(ToString::to_string);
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
