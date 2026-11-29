//! Scanning one device's object list on its own, in the background: with its progress, a pause
//! between requests for slow buses, a stop, and going on at the last entry read instead of
//! starting again (docs/concept.md section 13, item 4).

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;

use super::ApiError;
use super::json::DeviceView;
use super::session::{ScanStatus, Shared};
use crate::limits::{self, Limits};
use crate::object_list::{self, Pace, Partial};
use crate::observe::Event;
use crate::scan::{self, ObjectList};

/// Longest pause between two requests: a bus that needs more is not usable.
const MOST_PAUSE_MS: u64 = 10_000;
/// What the device list says of a list whose scan was stopped.
const STOPPED: &str = "the scan of the object list was stopped";

#[derive(Default)]
pub struct ListScan {
    running: bool,
    read: usize,
    total: Option<usize>,
    pause_ms: u64,
    /// How the last scan ended; `None` while one runs or before the first.
    ended: Option<Ended>,
    /// Ends the running scan, keeping what it read.
    stop: Arc<Notify>,
}

#[derive(Clone)]
enum Ended {
    Done,
    Stopped,
    Failed(String),
}

#[derive(Deserialize, Default)]
pub struct ScanRequest {
    /// Waited before each request for entries, in milliseconds.
    #[serde(default)]
    pause_ms: u64,
}

#[derive(Serialize)]
pub struct ListScanView {
    /// "idle", "running", "done", "stopped" or "failed".
    state: &'static str,
    read: usize,
    total: Option<usize>,
    pause_ms: u64,
    error: Option<String>,
    /// The device with its list as read so far, as the device list shows it.
    device: Option<DeviceView>,
}

/// Starts scanning the device's object list, unless that runs already. A list that stopped part
/// way goes on after its last entry; a complete one is read again from the start.
pub async fn start(
    State(state): State<Shared>,
    Path(device): Path<u32>,
    Json(request): Json<ScanRequest>,
) -> Result<Json<ListScanView>, ApiError> {
    if request.pause_ms > MOST_PAUSE_MS {
        return Err(ApiError::bad_request(format!(
            "the pause between requests is 0 to {MOST_PAUSE_MS} ms, not {}",
            request.pause_ms
        )));
    }
    // the devices worked on are those of the last finished search
    if matches!(*crate::locked(&state.scan), ScanStatus::Running(_)) {
        return Err(ApiError::conflict("a search is already running"));
    }
    let (mut list, small) = {
        let devices = crate::locked(&state.devices);
        let found = devices
            .iter()
            .find(|found| found.instance == device)
            .ok_or_else(|| ApiError::not_found(format!("device {device} is not in this site")))?;
        (found.objects.known(), scan::pace_of(found).small)
    };
    let client = state.client().await?;
    let pace = Pace {
        small,
        pause: Duration::from_millis(request.pause_ms),
    };
    {
        let mut scans = crate::locked(&state.list_scans);
        let job = scans.entry(device).or_default();
        if !job.running {
            if list.is_complete() {
                list = Partial::default();
            }
            *job = ListScan {
                running: true,
                read: list.objects.len(),
                total: list.count.map(|count| count as usize),
                pause_ms: request.pause_ms,
                ended: None,
                stop: Arc::default(),
            };
            let stop = Arc::clone(&job.stop);
            let state = Arc::clone(&state);
            tokio::spawn(async move {
                let observe = |event: Event<'_>| {
                    if let Event::Listed { read, total } = event {
                        listed(&state, device, read, total);
                    }
                };
                let ended = tokio::select! {
                    read = async {
                        let limits = limits::read_limits(&client, device)
                            .await
                            .unwrap_or(Limits::ASSUMED);
                        object_list::read_on(&client, device, limits, pace, &mut list, &observe)
                            .await
                    } => match read {
                        Ok(()) => Ended::Done,
                        Err(error) => Ended::Failed(format!("{error:#}")),
                    },
                    () = stop.notified() => Ended::Stopped,
                };
                finish(&state, device, list, ended);
            });
        }
    }
    Ok(progress(State(state), Path(device)).await)
}

/// Stops the running scan of the device's list. What has been read stays, for going on later.
pub async fn stop(State(state): State<Shared>, Path(device): Path<u32>) -> StatusCode {
    if let Some(job) = crate::locked(&state.list_scans)
        .get(&device)
        .filter(|job| job.running)
    {
        job.stop.notify_one();
    }
    StatusCode::NO_CONTENT
}

/// How far the scan of the device's list is, with the device as the device list shows it.
pub async fn progress(State(state): State<Shared>, Path(device): Path<u32>) -> Json<ListScanView> {
    let found = crate::locked(&state.devices)
        .iter()
        .find(|found| found.instance == device)
        .map(DeviceView::new);
    let scans = crate::locked(&state.list_scans);
    let job = scans.get(&device);
    let ended = job.and_then(|job| job.ended.clone());
    Json(ListScanView {
        state: match (job.is_some_and(|job| job.running), &ended) {
            (true, _) => "running",
            (false, Some(Ended::Done)) => "done",
            (false, Some(Ended::Stopped)) => "stopped",
            (false, Some(Ended::Failed(_))) => "failed",
            (false, None) => "idle",
        },
        read: job.map_or(0, |job| job.read),
        total: job.and_then(|job| job.total),
        pause_ms: job.map_or(0, |job| job.pause_ms),
        error: match ended {
            Some(Ended::Failed(reason)) => Some(reason),
            _ => None,
        },
        device: found,
    })
}

fn listed(state: &Shared, device: u32, read: usize, total: Option<usize>) {
    if let Some(job) = crate::locked(&state.list_scans).get_mut(&device) {
        job.read = read;
        job.total = total;
    }
    for found in crate::locked(&state.devices)
        .iter_mut()
        .filter(|found| found.instance == device)
    {
        found.objects.read = read;
        found.objects.total = total;
    }
}

fn finish(state: &Shared, device: u32, list: Partial, ended: Ended) {
    let error = match &ended {
        Ended::Done => None,
        Ended::Stopped => Some(STOPPED.to_string()),
        Ended::Failed(reason) => Some(reason.clone()),
    };
    let (read, total) = (list.objects.len(), list.count.map(|count| count as usize));
    set_object_list(state, device, ObjectList::of(list, error));
    if let Some(job) = crate::locked(&state.list_scans).get_mut(&device) {
        job.running = false;
        job.read = read;
        job.total = total;
        job.ended = Some(ended);
    }
}

/// The device's object list from now on, in the devices worked on and in the finished search
/// the device list shows.
pub(super) fn set_object_list(state: &Shared, device: u32, list: ObjectList) {
    let view = {
        let mut devices = crate::locked(&state.devices);
        let mut view = None;
        for found in devices.iter_mut().filter(|found| found.instance == device) {
            found.objects = list.clone();
            view.get_or_insert_with(|| DeviceView::new(found));
        }
        view
    };
    if let (Some(view), ScanStatus::Done(result)) = (view, &mut *crate::locked(&state.scan)) {
        result.replace_device(view);
    }
}
