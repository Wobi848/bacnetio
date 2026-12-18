//! Reading a device's points in the background: the interface starts it, then follows the object
//! list and the values as they come in, with every request in the request log.

use crate::activity::{self, Source};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::Serialize;
use tokio::sync::Notify;

use super::ApiError;
use super::json::{NoteView, PointView};
use super::session::{AppState, Shared};
use crate::failure;
use crate::object_list::{self, Pace, Partial};
use crate::observe::{Event, Request};
use crate::points::{self, Point, ReadNote};
use crate::scan;

/// Requests kept per device in the request log.
const LOGGED_REQUESTS: usize = 500;
/// What the device list says of a list that a stopped reading left part way.
const STOPPED: &str = "the reading of the device was stopped";

#[derive(Default)]
pub struct ReadJob {
    running: bool,
    started: Option<Instant>,
    /// Object list entries known, and their number once read.
    listed: usize,
    total: Option<usize>,
    /// Points whose values are read.
    read: usize,
    points: Vec<Point>,
    notes: Vec<ReadNote>,
    error: Option<String>,
    /// Each with who asked for it.
    requests: VecDeque<(Instant, Source, Request)>,
    /// Ends the running reading, which keeps the entries of the list it read.
    stop: Arc<Notify>,
    /// The running reading, for waiting until it kept them.
    task: Option<tokio::task::JoinHandle<()>>,
}

impl ReadJob {
    fn log(&mut self, request: Request) {
        if self.requests.len() == LOGGED_REQUESTS {
            self.requests.pop_front();
        }
        self.requests
            .push_back((Instant::now(), activity::source(), request));
    }

    fn take(&mut self, event: Event<'_>) {
        match event {
            Event::Asking => {}
            Event::Request(request) => self.log(request),
            Event::Listed { read, total } => {
                self.listed = read;
                self.total = total;
            }
            Event::Values { read, points } => {
                self.read = read;
                self.listed = points.len();
                self.total = Some(points.len());
                self.points = points.to_vec();
            }
        }
    }
}

#[derive(Serialize)]
pub struct ReadView {
    /// "idle", "running", "done" or "failed".
    state: &'static str,
    /// "limits", "list" or "values" while running.
    phase: Option<&'static str>,
    listed: usize,
    total: Option<usize>,
    read: usize,
    points: Vec<PointView>,
    notes: Vec<NoteView<ReadNote>>,
    error: Option<String>,
    requests: Vec<RequestView>,
}

#[derive(Serialize)]
struct RequestView {
    /// Milliseconds since the reading started, or since the first request without one.
    at_ms: u64,
    what: String,
    took_ms: u64,
    failed: Option<String>,
    /// The raw BACnet code of a failure.
    code: Option<String>,
    /// Who asked: "ai", "hand" or "program".
    source: &'static str,
}

impl ReadJob {
    pub(super) fn is_running(&self) -> bool {
        self.running
    }
}

impl ReadView {
    fn new(job: &ReadJob) -> Self {
        let state = match (job.running, &job.error, job.started) {
            (true, _, _) => "running",
            (false, Some(_), _) => "failed",
            (false, None, Some(_)) => "done",
            (false, None, None) => "idle",
        };
        let phase = job
            .running
            .then_some(match (job.total, job.points.is_empty()) {
                (None, _) => "limits",
                (Some(_), true) => "list",
                (Some(_), false) => "values",
            });
        // without a reading, the log counts from when its first request was sent
        let started = job
            .started
            .or_else(|| {
                job.requests
                    .front()
                    .and_then(|(at, _, request)| at.checked_sub(request.took))
            })
            .unwrap_or_else(Instant::now);
        ReadView {
            state,
            phase,
            listed: job.listed,
            total: job.total,
            read: job.read,
            points: job.points.iter().map(PointView::new).collect(),
            notes: job.notes.iter().cloned().map(NoteView::new).collect(),
            error: job.error.clone(),
            requests: job
                .requests
                .iter()
                .map(|(at, source, request)| RequestView {
                    at_ms: at.saturating_duration_since(started).as_millis() as u64,
                    what: request.what.clone(),
                    took_ms: request.took.as_millis() as u64,
                    failed: request.failed.clone(),
                    code: request.code.clone(),
                    source: source.word(),
                })
                .collect(),
        }
    }
}

/// Adds a request sent outside a reading to the device's request log.
pub(super) fn log_request(state: &Shared, device: u32, request: Request) {
    crate::locked(&state.reads)
        .entry(device)
        .or_default()
        .log(request);
}

/// Starts reading the device in the background, unless that already runs.
pub async fn start(
    State(state): State<Shared>,
    Path(device): Path<u32>,
) -> Result<Json<ReadView>, ApiError> {
    let client = state.client_reaching(device).await?;
    // a device opened while a run reads its list reads the list itself, from where the run got to
    super::object_lists::hand_over(&state, device).await;
    {
        // the scans lock first, as a starting scan takes them: neither starts while the other runs
        let scans = crate::locked(&state.list_scans);
        if scans
            .get(&device)
            .is_some_and(super::object_lists::ListScan::is_running)
        {
            return Err(ApiError::conflict(format!(
                "the object list of device {device} is being read; stop it or wait for it"
            )));
        }
        let mut jobs = crate::locked(&state.reads);
        let job = jobs.entry(device).or_default();
        if !job.running {
            *job = ReadJob {
                running: true,
                started: Some(Instant::now()),
                ..ReadJob::default()
            };
            let (known_list, pace) = known_list(&state, device);
            job.task = Some(spawn_reading(
                Arc::clone(&state),
                device,
                client,
                known_list,
                pace,
                Arc::clone(&job.stop),
            ));
        }
    }
    Ok(progress(State(state), Path(device)).await)
}

fn spawn_reading(
    state: Shared,
    device: u32,
    client: Arc<crate::connection::Client>,
    mut known_list: Partial,
    pace: Pace,
    stop: Arc<Notify>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(activity::carried(async move {
        let observe = |event: Event<'_>| {
            if let Some(job) = crate::locked(&state.reads).get_mut(&device) {
                job.take(event);
            }
        };
        let result = tokio::select! {
            result = points::read_device_observed(
                &client,
                device,
                &mut known_list,
                pace,
                &observe,
                &state.precedence,
            ) => Some(result),
            () = stop.notified() => None,
        };
        if !owns(&state, device, &stop) {
            // forgotten for another site: it writes nothing into that one
            return;
        }
        // what was read of the list stays, for the next reading or scan to go on from
        let error = match &result {
            _ if known_list.is_complete() => None,
            Some(Err(error)) => Some(failure::chain(error)),
            Some(Ok(_)) if known_list.has_gaps() => Some(object_list::gaps_text(&known_list)),
            _ => Some(STOPPED.to_string()),
        };
        super::object_lists::settle(&state, device, known_list, error);
        match result {
            Some(result) => finish(&state, device, result),
            None => finish_stopped(&state, device),
        }
    }))
}

/// Whether the reading with this stop is still the device's reading in this site.
fn owns(state: &AppState, device: u32, stop: &Arc<Notify>) -> bool {
    crate::locked(&state.reads)
        .get(&device)
        .is_some_and(|job| Arc::ptr_eq(&job.stop, stop))
}

/// Stops every reading and forgets them, for another site: a reading stopped this way writes
/// nothing.
pub(super) fn forget(state: &AppState) {
    for job in crate::locked(&state.reads).drain().map(|(_, job)| job) {
        job.stop.notify_one();
    }
}

/// Whether the device is being read.
pub(super) fn runs(state: &AppState, device: u32) -> bool {
    crate::locked(&state.reads)
        .get(&device)
        .is_some_and(|job| job.running)
}

/// Stops the running reading of the device, and answers once what was read of it is kept.
pub async fn stop(State(state): State<Shared>, Path(device): Path<u32>) -> StatusCode {
    let task = {
        let mut jobs = crate::locked(&state.reads);
        let Some(job) = jobs.get_mut(&device).filter(|job| job.running) else {
            return StatusCode::NO_CONTENT;
        };
        job.stop.notify_one();
        job.task.take()
    };
    let Some(task) = task else {
        return StatusCode::NO_CONTENT;
    };
    if let Err(failed) = task.await {
        finish(
            &state,
            device,
            Err(anyhow::anyhow!("the reading broke off: {failed}")),
        );
    }
    StatusCode::NO_CONTENT
}

/// The points read until the stop, with a note about the rest.
fn finish_stopped(state: &Shared, device: u32) {
    let reading = {
        let mut jobs = crate::locked(&state.reads);
        let Some(job) = jobs.get_mut(&device) else {
            return;
        };
        if job.points.is_empty() {
            // no values read yet: what was known of the device's points stays as it is
            job.running = false;
            return;
        }
        let unread = job.points.len().saturating_sub(job.read);
        let mut notes = std::mem::take(&mut job.notes);
        notes.push(ReadNote::StoppedByUser { unread });
        points::DeviceReading {
            points: job.points.clone(),
            notes,
        }
    };
    finish(state, device, Ok(reading));
}

/// What the search or a scan read of the device's object list, and how to ask the device for it,
/// small on MS/TP. A complete list is taken as it is and only the values are read; a partial one
/// goes on after its last entry. Only *Read object list again* asks the device for the whole list
/// once more, as every request counts on a slow bus.
fn known_list(state: &Shared, device: u32) -> (Partial, Pace) {
    let devices = crate::locked(&state.devices);
    let Some(found) = devices.iter().find(|found| found.instance == device) else {
        return (Partial::default(), Pace::default());
    };
    (found.objects.known(), scan::pace_of(found))
}

fn finish(state: &Shared, device: u32, result: anyhow::Result<points::DeviceReading>) {
    let mut jobs = crate::locked(&state.reads);
    let Some(job) = jobs.get_mut(&device) else {
        return;
    };
    job.running = false;
    match result {
        Ok(reading) => {
            job.read = reading.points.len();
            job.points = reading.points.clone();
            job.notes = reading.notes;
            let read_ms = crate::unix_time::millis(SystemTime::now());
            let remembered = serde_json::json!({
                "points": reading.points.iter().map(PointView::new).collect::<Vec<_>>(),
                "notes": Vec::<()>::new(),
                "read_ms": read_ms,
            });
            state.remember(|site| {
                site.points.insert(device.to_string(), remembered);
            });
            state.keep_reading(device, reading.points, read_ms);
        }
        Err(error) => job.error = Some(failure::chain(&error)),
    }
}

/// How far the reading of the device is, with the points so far and the request log.
pub async fn progress(State(state): State<Shared>, Path(device): Path<u32>) -> Json<ReadView> {
    let jobs = crate::locked(&state.reads);
    Json(ReadView::new(
        jobs.get(&device).unwrap_or(&ReadJob::default()),
    ))
}
