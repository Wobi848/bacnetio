//! Reading the object lists of all devices, or of some, in one run in the background after the
//! search (docs/concept-search-stages.md section 2.2). Each list is read by the object list scan
//! of one device (object_lists.rs): with its pause, small requests on MS/TP, and going on where it
//! stopped. Eight devices at a time over BACnet/IP, one at a time on each MS/TP bus.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use super::ApiError;
use super::json::DeviceView;
use super::object_lists;
use super::session::{AppState, ScanStatus, Shared};
use crate::activity;
use crate::connection::Client;
use crate::object_list::Pace;
use crate::scan::{self, Bus};

#[derive(Default)]
pub struct ListRun {
    running: bool,
    /// The devices of the run, in the order of the device list.
    devices: Vec<u32>,
    /// Devices whose list has ended in this run: complete, failed or stopped.
    ended: usize,
    /// Devices whose list the run left alone, as it was scanned on its own or read with its
    /// device when its turn came: that list ends there, not in the run.
    skipped: Vec<u32>,
    /// Set by a stop: no further scan starts, the running ones end after the request in flight.
    /// Also tells this run apart from the next.
    stopping: Arc<AtomicBool>,
}

#[derive(Deserialize, Default)]
pub struct RunRequest {
    /// The devices whose lists are read; all devices of the site when left out.
    devices: Option<Vec<u32>>,
    /// Waited before each request for entries, in milliseconds.
    #[serde(default)]
    pause_ms: u64,
}

#[derive(Serialize)]
pub struct RunView {
    /// "idle", "running", "done" or "stopped".
    state: &'static str,
    /// Devices in the run, and those whose list has ended.
    total: usize,
    ended: usize,
    /// The devices whose list was being scanned or read already when their turn came: the run
    /// left them alone, so they are neither read nor ended by it.
    skipped: Vec<u32>,
    /// The devices of the run as the device list shows them, with their lists as read so far.
    devices: Vec<DeviceView>,
}

/// A device of the run whose list is still to be read.
struct Planned {
    device: u32,
    pace: Pace,
    bus: Option<Bus>,
}

/// Starts reading the lists of the devices asked for. A list that is complete counts as read at
/// once; one that stopped part way goes on after its last entry.
pub async fn start(
    State(state): State<Shared>,
    Json(request): Json<RunRequest>,
) -> Result<Json<RunView>, ApiError> {
    object_lists::check_pause(request.pause_ms)?;
    let (devices, planned) = plan(&state, request.devices, request.pause_ms)?;
    let client = state.client().await?;
    {
        // the search lock first, as a starting search takes it: neither starts while the other runs
        let scan = crate::locked(&state.scan);
        if matches!(*scan, ScanStatus::Running(_)) {
            return Err(ApiError::conflict("a search is already running"));
        }
        let mut run = crate::locked(&state.list_run);
        if run.running {
            return Err(ApiError::conflict(
                "the object lists are already being read",
            ));
        }
        let stopping = Arc::new(AtomicBool::new(false));
        *run = ListRun {
            running: true,
            ended: devices.len() - planned.len(),
            skipped: Vec::new(),
            devices,
            stopping: Arc::clone(&stopping),
        };
        tokio::spawn(activity::carried(read_lists(
            Arc::clone(&state),
            client,
            planned,
            request.pause_ms,
            stopping,
        )));
    }
    Ok(progress(State(state)).await)
}

/// The devices of the run and those of them whose list is still to be read. Refuses an empty
/// choice and a device the site does not have.
fn plan(
    state: &AppState,
    chosen: Option<Vec<u32>>,
    pause_ms: u64,
) -> Result<(Vec<u32>, Vec<Planned>), ApiError> {
    let found = crate::locked(&state.devices);
    let devices: Vec<u32> = match chosen {
        None => found.iter().map(|device| device.instance).collect(),
        Some(chosen) => {
            if chosen.is_empty() {
                return Err(ApiError::bad_request("no device chosen"));
            }
            if let Some(missing) = chosen
                .iter()
                .find(|instance| !found.iter().any(|device| device.instance == **instance))
            {
                return Err(ApiError::not_found(format!(
                    "device {missing} is not in this site"
                )));
            }
            found
                .iter()
                .map(|device| device.instance)
                .filter(|instance| chosen.contains(instance))
                .collect()
        }
    };
    // a device found at two addresses has one list
    let mut seen = HashSet::new();
    let devices: Vec<u32> = devices
        .into_iter()
        .filter(|instance| seen.insert(*instance))
        .collect();
    if devices.is_empty() {
        return Err(ApiError::conflict("the site has no devices"));
    }
    let planned = devices
        .iter()
        .filter_map(|instance| found.iter().find(|device| device.instance == *instance))
        .filter(|device| device.objects.objects.is_none())
        .map(|device| Planned {
            device: device.instance,
            pace: Pace {
                pause: std::time::Duration::from_millis(pause_ms),
                ..scan::pace_of(device)
            },
            bus: scan::mstp_bus(device),
        })
        .collect();
    Ok((devices, planned))
}

/// Reads the planned lists, [`scan::LISTS_PARALLEL`] at a time and one at a time on each MS/TP
/// bus: a slow bus only gets slower with every request more on it.
async fn read_lists(
    state: Shared,
    client: Arc<Client>,
    planned: Vec<Planned>,
    pause_ms: u64,
    stopping: Arc<AtomicBool>,
) {
    let all = Arc::new(Semaphore::new(scan::LISTS_PARALLEL));
    let mut buses: HashMap<Bus, Arc<Semaphore>> = HashMap::new();
    let mut lists = JoinSet::new();
    for planned in planned {
        let bus = planned.bus.map(|bus| {
            Arc::clone(
                buses
                    .entry(bus)
                    .or_insert_with(|| Arc::new(Semaphore::new(1))),
            )
        });
        lists.spawn(activity::carried(read_one(
            Arc::clone(&state),
            Arc::clone(&client),
            planned,
            pause_ms,
            (Arc::clone(&all), bus),
            Arc::clone(&stopping),
        )));
    }
    while lists.join_next().await.is_some() {}
    let mut run = crate::locked(&state.list_run);
    // a run forgotten for another site writes nothing into it
    if Arc::ptr_eq(&run.stopping, &stopping) {
        run.running = false;
    }
}

/// Reads one list once its turn has come, on its bus and among all.
async fn read_one(
    state: Shared,
    client: Arc<Client>,
    planned: Planned,
    pause_ms: u64,
    (all, bus): (Arc<Semaphore>, Option<Arc<Semaphore>>),
    stopping: Arc<AtomicBool>,
) {
    // the bus first, so that a device waiting for its bus keeps no other device waiting
    let _bus = match &bus {
        Some(bus) => Some(bus.acquire().await.expect("semaphore is never closed")),
        None => None,
    };
    let _turn = all.acquire().await.expect("semaphore is never closed");
    // among devices that share an ID, the list of the one BACnetIO works with
    // (not aimed: reading would reach another device of the ID, so the list is left for the next run)
    let aimed = state.aim_at_used(&client, planned.device).await.is_ok();
    let claimed = if aimed {
        object_lists::claim(&state, planned.device, pause_ms, Some(&stopping))
    } else {
        Ok(None)
    };
    let read = match claimed {
        Ok(Some(claim)) => {
            object_lists::scan_list(
                Arc::clone(&state),
                planned.device,
                client,
                planned.pace,
                claim,
            )
            .await;
            true
        }
        // stopped before its turn: the next run goes on with it
        Ok(None) if stopping.load(Ordering::SeqCst) => return,
        // its list is scanned on its own already, or comes with the reading of the device
        Ok(None) | Err(_) => false,
    };
    let mut run = crate::locked(&state.list_run);
    if !Arc::ptr_eq(&run.stopping, &stopping) {
        return;
    }
    if read {
        run.ended += 1;
    } else {
        run.skipped.push(planned.device);
    }
}

/// Whether a run is reading lists: a new search waits for it.
pub(super) fn runs(state: &AppState) -> bool {
    crate::locked(&state.list_run).running
}

/// Stops the run and forgets it, for another site: a run stopped this way writes nothing.
pub(super) fn forget(state: &AppState) {
    let run = std::mem::take(&mut *crate::locked(&state.list_run));
    run.stopping.store(true, Ordering::SeqCst);
}

/// Stops the run: no further list starts, each running one ends after the request in flight and
/// keeps what it read.
pub async fn stop(State(state): State<Shared>) -> StatusCode {
    {
        let run = crate::locked(&state.list_run);
        if !run.running {
            return StatusCode::NO_CONTENT;
        }
        run.stopping.store(true, Ordering::SeqCst);
    }
    object_lists::stop_run_scans(&state);
    StatusCode::NO_CONTENT
}

/// How far the run is, with its devices as the device list shows them.
pub async fn progress(State(state): State<Shared>) -> Json<RunView> {
    let (state_name, total, ended, skipped, instances) = {
        let run = crate::locked(&state.list_run);
        let name = match (run.running, run.stopping.load(Ordering::SeqCst)) {
            (true, _) => "running",
            _ if run.devices.is_empty() => "idle",
            (false, true) => "stopped",
            (false, false) => "done",
        };
        (
            name,
            run.devices.len(),
            run.ended,
            run.skipped.clone(),
            run.devices.clone(),
        )
    };
    let found = crate::locked(&state.devices);
    let devices = instances
        .iter()
        .filter_map(|instance| found.iter().find(|device| device.instance == *instance))
        .map(DeviceView::new)
        .collect();
    Json(RunView {
        state: state_name,
        total,
        ended,
        skipped,
        devices,
    })
}
