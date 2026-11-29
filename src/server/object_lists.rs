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
use super::session::{AppState, ScanStatus, Shared};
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

impl ListScan {
    pub(super) fn is_running(&self) -> bool {
        self.running
    }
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
    let (known, small) = {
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
        // the search lock first, as a starting search takes it: neither starts while the other runs
        let scan = crate::locked(&state.scan);
        if matches!(*scan, ScanStatus::Running(_)) {
            return Err(ApiError::conflict("a search is already running"));
        }
        let mut scans = crate::locked(&state.list_scans);
        let job = scans.entry(device).or_default();
        if !job.running {
            if super::reading::runs(&state, device) {
                return Err(ApiError::conflict(format!(
                    "device {device} is being read; its object list comes with the reading"
                )));
            }
            // a complete list is read again from the start, and stays until the new one is complete
            let list = if known.is_complete() {
                Partial::default()
            } else {
                known
            };
            *job = ListScan {
                running: true,
                read: list.objects.len(),
                total: list.count.map(|count| count as usize),
                pause_ms: request.pause_ms,
                ended: None,
                stop: Arc::default(),
            };
            spawn_scan(Arc::clone(&state), device, client, pace, list, &job.stop);
        }
    }
    Ok(progress(State(state), Path(device)).await)
}

fn spawn_scan(
    state: Shared,
    device: u32,
    client: Arc<crate::connection::Client>,
    pace: Pace,
    mut list: Partial,
    stop: &Arc<Notify>,
) {
    let stop = Arc::clone(stop);
    tokio::spawn(async move {
        let observe = |event: Event<'_>| {
            if let Event::Listed { read, total } = event {
                listed(&state, device, &stop, read, total);
            }
        };
        let ended = tokio::select! {
            read = async {
                let limits = limits::read_limits(&client, device)
                    .await
                    .unwrap_or(Limits::ASSUMED);
                object_list::read_on(&client, device, limits, pace, &mut list, &observe).await
            } => match read {
                Ok(()) => Ended::Done,
                Err(error) => Ended::Failed(format!("{error:#}")),
            },
            () = stop.notified() => Ended::Stopped,
        };
        finish(&state, device, &stop, list, ended);
    });
}

/// Whether the list of any device is being scanned: a new search waits for it, as it replaces the
/// devices the scan writes into.
pub(super) fn any_runs(state: &AppState) -> bool {
    crate::locked(&state.list_scans)
        .values()
        .any(|job| job.running)
}

/// Stops every scan and forgets them, for another site: a scan stopped this way writes nothing.
pub(super) fn forget(state: &AppState) {
    for job in crate::locked(&state.list_scans).drain().map(|(_, job)| job) {
        job.stop.notify_one();
    }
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

fn listed(state: &Shared, device: u32, stop: &Arc<Notify>, read: usize, total: Option<usize>) {
    {
        let mut scans = crate::locked(&state.list_scans);
        // a scan forgotten for another site writes nothing into it
        let Some(job) = scans
            .get_mut(&device)
            .filter(|job| Arc::ptr_eq(&job.stop, stop))
        else {
            return;
        };
        job.read = read;
        job.total = total;
    }
    // a complete list read again stays as it is until the new one is complete
    for found in crate::locked(&state.devices)
        .iter_mut()
        .filter(|found| found.instance == device && found.objects.objects.is_none())
    {
        found.objects.read = read;
        found.objects.total = total;
    }
}

fn finish(state: &Shared, device: u32, stop: &Arc<Notify>, list: Partial, ended: Ended) {
    let mut scans = crate::locked(&state.list_scans);
    // a scan forgotten for another site writes nothing into it
    let Some(job) = scans
        .get_mut(&device)
        .filter(|job| Arc::ptr_eq(&job.stop, stop))
    else {
        return;
    };
    let error = match &ended {
        Ended::Done => None,
        Ended::Stopped => Some(STOPPED.to_string()),
        Ended::Failed(reason) => Some(reason.clone()),
    };
    job.running = false;
    job.read = list.objects.len();
    job.total = list.count.map(|count| count as usize);
    job.ended = Some(ended);
    drop(scans);
    settle(state, device, list, error);
}

/// The device's object list from now on, in the devices worked on and in the finished search
/// the device list shows. A list that did not come complete (`error`) does not replace a complete
/// one read before: reading a list again loses nothing when it stops.
pub(super) fn settle(state: &AppState, device: u32, list: Partial, error: Option<String>) {
    let list = ObjectList::of(list, error);
    let view = {
        let mut devices = crate::locked(&state.devices);
        let mut view = None;
        for found in devices.iter_mut().filter(|found| found.instance == device) {
            if list.error.is_none() || found.objects.objects.is_none() {
                found.objects = list.clone();
            }
            view.get_or_insert_with(|| DeviceView::new(found));
        }
        view
    };
    if let (Some(view), ScanStatus::Done(result)) = (view, &mut *crate::locked(&state.scan)) {
        result.replace_device(view);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::address::Address;
    use crate::scan::{Details, Device};
    use std::net::{Ipv4Addr, SocketAddrV4};

    /// A scan that was forgotten while an answer was on its way: it must not write its progress
    /// into a device of the same number in the site opened since.
    #[test]
    fn a_forgotten_scan_writes_no_progress_into_the_next_site() {
        const DEVICE: u32 = 18;
        let state: Shared = Arc::default();
        crate::locked(&state.devices).push(Device {
            instance: DEVICE,
            address: Address::Ip(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 47808)),
            remote: None,
            answered_who_is: true,
            details: Details::default(),
            objects: ObjectList::default(),
        });
        crate::locked(&state.list_scans).insert(DEVICE, ListScan::default());
        let forgotten = Arc::new(Notify::new());

        listed(&state, DEVICE, &forgotten, 97, Some(118));

        assert_eq!(
            crate::locked(&state.devices)[0].objects,
            ObjectList::default()
        );
        assert_eq!(crate::locked(&state.list_scans)[&DEVICE].read, 0);
        let current = Arc::clone(&crate::locked(&state.list_scans)[&DEVICE].stop);
        listed(&state, DEVICE, &current, 97, Some(118));
        assert_eq!(crate::locked(&state.devices)[0].objects.read, 97);
    }
}
