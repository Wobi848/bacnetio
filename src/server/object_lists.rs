//! Scanning one device's object list on its own, in the background: with its progress, a pause
//! between requests for slow buses, a stop, and going on at the last entry read instead of
//! starting again (docs/concept.md section 13, item 4).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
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
use crate::{activity, failure};

/// Longest pause between two requests: a bus that needs more is not usable.
const MOST_PAUSE_MS: u64 = 10_000;
/// What the device list says of a list whose scan was stopped.
const STOPPED: &str = "the scan of the object list was stopped";
/// How often a reading that takes over a list from a run looks whether the scan has kept it.
const HAND_OVER_POLL: Duration = Duration::from_millis(20);

#[derive(Default)]
pub struct ListScan {
    running: bool,
    /// Started by a run over many devices (list_runs.rs), which a reading of the device ends.
    by_run: bool,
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
    let pace = pace_for(&state, device, request.pause_ms)?;
    let client = state.client_reaching(device).await?;
    {
        // the search lock first, as a starting search takes it: neither starts while the other runs
        let scan = crate::locked(&state.scan);
        if matches!(*scan, ScanStatus::Running(_)) {
            return Err(ApiError::conflict("a search is already running"));
        }
        if let Some(claim) = claim(&state, device, request.pause_ms, None)? {
            tokio::spawn(activity::carried(scan_list(
                Arc::clone(&state),
                device,
                client,
                pace,
                claim,
            )));
        }
    }
    Ok(progress(State(state), Path(device)).await)
}

/// Refuses a pause longer than [`MOST_PAUSE_MS`].
pub(super) fn check_pause(pause_ms: u64) -> Result<(), ApiError> {
    if pause_ms > MOST_PAUSE_MS {
        return Err(ApiError::bad_request(format!(
            "the pause between requests is 0 to {MOST_PAUSE_MS} ms, not {pause_ms}"
        )));
    }
    Ok(())
}

/// How the device's list is asked for: small on MS/TP, with the pause given.
pub(super) fn pace_for(state: &AppState, device: u32, pause_ms: u64) -> Result<Pace, ApiError> {
    check_pause(pause_ms)?;
    let devices = crate::locked(&state.devices);
    let found = devices
        .iter()
        .find(|found| found.instance == device)
        .ok_or_else(|| ApiError::not_found(format!("device {device} is not in this site")))?;
    Ok(Pace {
        small: scan::pace_of(found).small,
        pause: Duration::from_millis(pause_ms),
    })
}

/// A scan of a device's list, marked as running: where it starts and what stops it.
pub(super) struct Claim {
    list: Partial,
    stop: Arc<Notify>,
}

/// Marks the device's list as being scanned, `None` when that runs already. A run over many
/// devices gives its `stopping`: once that is set, no scan of it starts any more.
pub(super) fn claim(
    state: &AppState,
    device: u32,
    pause_ms: u64,
    stopping: Option<&AtomicBool>,
) -> Result<Option<Claim>, ApiError> {
    let known = crate::locked(&state.devices)
        .iter()
        .find(|found| found.instance == device)
        .map(|found| found.objects.known())
        .ok_or_else(|| ApiError::not_found(format!("device {device} is not in this site")))?;
    let mut scans = crate::locked(&state.list_scans);
    // checked under the lock the stop of a run takes too, so the stop misses no scan that starts
    if stopping.is_some_and(|stopping| stopping.load(Ordering::SeqCst)) {
        return Ok(None);
    }
    let job = scans.entry(device).or_default();
    if job.running {
        return Ok(None);
    }
    if super::reading::runs(state, device) {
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
        by_run: stopping.is_some(),
        read: list.objects.len(),
        total: list.count.map(|count| count as usize),
        pause_ms,
        ended: None,
        stop: Arc::default(),
    };
    Ok(Some(Claim {
        list,
        stop: Arc::clone(&job.stop),
    }))
}

/// Scans the claimed list until it is complete, fails or is stopped. A stop lets a request in
/// flight end first, so that its answer is kept; in the pause between two requests it ends at once.
pub(super) async fn scan_list(
    state: Shared,
    device: u32,
    client: Arc<crate::connection::Client>,
    pace: Pace,
    claim: Claim,
) {
    let Claim { mut list, stop } = claim;
    let asking = AtomicBool::new(false);
    let answered = Notify::new();
    let observe = |event: Event<'_>| match event {
        Event::Listed { read, total } => listed(&state, device, &stop, read, total),
        Event::Asking => asking.store(true, Ordering::SeqCst),
        Event::Request(_) => {
            asking.store(false, Ordering::SeqCst);
            answered.notify_waiters();
        }
        Event::Values { .. } => {}
    };
    let ended = tokio::select! {
        read = async {
            let limits = limits::read_limits(&client, device)
                .await
                .unwrap_or(Limits::ASSUMED);
            object_list::read_on(&client, device, limits, pace, &mut list, &observe).await
        } => match read {
            Ok(()) => Ended::Done,
            Err(error) => Ended::Failed(failure::chain(&error)),
        },
        () = async {
            stop.notified().await;
            // the read runs in this task too: nothing changes between looking and waiting
            if asking.load(Ordering::SeqCst) {
                answered.notified().await;
            }
        } => Ended::Stopped,
    };
    // the answer the stop waited for may have completed the list
    let ended = if list.is_complete() {
        Ended::Done
    } else {
        ended
    };
    finish(&state, device, &stop, list, ended);
}

/// Stops the scans a run over many devices started; each keeps what it read.
pub(super) fn stop_run_scans(state: &AppState) {
    for job in crate::locked(&state.list_scans)
        .values()
        .filter(|job| job.running && job.by_run)
    {
        job.stop.notify_one();
    }
}

/// Stops the scan of the device's list that a run started, and waits until it kept what it read:
/// a device opened during a run reads its list itself, going on where the scan stopped.
pub(super) async fn hand_over(state: &AppState, device: u32) {
    loop {
        {
            let scans = crate::locked(&state.list_scans);
            match scans.get(&device) {
                Some(job) if job.running && job.by_run => job.stop.notify_one(),
                _ => return,
            }
        }
        tokio::time::sleep(HAND_OVER_POLL).await;
    }
}

/// Whether the list of any device is being scanned, alone or in a run: a new search waits for
/// it, as it replaces the devices the scan writes into.
pub(super) fn any_runs(state: &AppState) -> bool {
    super::list_runs::runs(state)
        || crate::locked(&state.list_scans)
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
    let Some(view) = view else {
        return;
    };
    if let ScanStatus::Done(result) = &mut *crate::locked(&state.scan) {
        result.replace_device(view.clone());
    }
    keep_with_site(state, &view);
}

/// The device's list as it is now, in the site remembered: the site keeps how many entries of
/// each type it has, so that is still known after a restart.
fn keep_with_site(state: &AppState, view: &DeviceView) {
    let objects = serde_json::to_value(&view.objects).expect("an object list is JSON");
    let remembered = crate::locked(&state.site)
        .as_ref()
        .and_then(|site| site.scan.as_ref()?["devices"].as_array())
        .is_some_and(|devices| {
            devices
                .iter()
                .any(|device| is_device(device, view.instance))
        });
    if !remembered {
        return;
    }
    state.remember(|site| {
        if let Some(device) = site
            .scan
            .as_mut()
            .and_then(|scan| remembered_device(scan, view.instance))
        {
            device["objects"] = objects;
        }
    });
}

fn remembered_device(
    scan: &mut serde_json::Value,
    instance: u32,
) -> Option<&mut serde_json::Value> {
    scan["devices"]
        .as_array_mut()?
        .iter_mut()
        .find(|device| is_device(device, instance))
}

fn is_device(remembered: &serde_json::Value, instance: u32) -> bool {
    remembered["instance"].as_u64() == Some(u64::from(instance))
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
