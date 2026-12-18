//! Finding devices over HTTP: the adapters, a scan with its progress, and one device by address.

use crate::activity;
use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use super::ApiError;
use super::finished::{LastSearch, finish};
use super::json::{AdapterView, DeviceView, NoteView, phase_name};
use super::narrowing::{NarrowRequest, added_to, adds_note};
use super::session::{AppState, NetworkRequest, OpenLink, ScanStatus, Shared};
use crate::address::Address;
use crate::connection::{self, Client};
use crate::diagnosis::{self, Note};
use crate::failure;
use crate::interfaces::{self, Adapter, Subnet};
use crate::present;
use crate::scan::{self, Phase, Progress, ScanReport, Search};
use crate::waiting::Timing;

pub async fn adapters(State(state): State<Shared>) -> Result<Json<Vec<AdapterView>>, ApiError> {
    let adapters =
        interfaces::list(state.loopback).map_err(|error| ApiError::internal(error.to_string()))?;
    let default = interfaces::pick_default(&adapters);
    Ok(Json(
        adapters
            .iter()
            .map(|adapter| AdapterView::new(adapter, Some(adapter) == default))
            .collect(),
    ))
}

#[derive(Deserialize)]
pub struct ScanRequest {
    #[serde(flatten)]
    network: NetworkRequest,
    /// Ask every address of the subnet; on unless false.
    sweep: Option<bool>,
    /// Ask every address of this subnet instead of the adapter's, e.g. "192.168.10.0/24" behind a
    /// VPN.
    subnet: Option<String>,
    /// Ask only this IP, or IP:PORT, instead of the broadcast and the sweep: a device, or a
    /// router with the devices behind it.
    address: Option<String>,
    #[serde(flatten)]
    narrow: NarrowRequest,
    /// How long to wait for an answer and how often to ask again; the client's own without.
    #[serde(flatten)]
    timing: Timing,
}

impl ScanRequest {
    /// The narrowed search for a link without addresses to sweep, MS/TP or BACnet/SC: refused
    /// when the request names a subnet or address, which mean something on BACnet/IP only.
    fn without_addresses(&self) -> Result<Search, ApiError> {
        if self.subnet.is_some() || self.address.is_some() {
            return Err(ApiError::bad_request(
                "subnet and address are for BACnet/IP; bacnetio is on an MS/TP trunk or a BACnet/SC network",
            ));
        }
        self.narrow.search(None)
    }
}

/// A search on the connection bacnetio has, whatever adapter, port and BBMD the request names:
/// it never opens or changes a connection the person did not choose.
pub(super) async fn search_open(state: Shared, request: ScanRequest) -> Result<(), ApiError> {
    match state.open_link().await {
        None => Err(ApiError::conflict(
            "bacnetio has no open connection; search from bacnetio's page first, which opens the one the person chooses",
        )),
        Some(OpenLink::Ip(network)) => {
            let request = ScanRequest { network, ..request };
            start_scan(State(state), Json(request)).await?;
            Ok(())
        }
        #[cfg(not(target_os = "android"))]
        Some(OpenLink::Mstp(trunk, client)) => {
            super::serial::search_joined(state, &trunk, client, request.without_addresses()?)
        }
        #[cfg(feature = "sc")]
        Some(OpenLink::Sc(hubs, client)) => {
            super::sc::search_joined(state, &hubs, client, request.without_addresses()?)
        }
    }
}

/// What one scan asks, besides the connection.
struct ScanPlan {
    sweep: bool,
    port: u16,
    port_unavailable: Option<String>,
    search: Search,
    subnet: Option<Subnet>,
}

pub async fn start_scan(
    State(state): State<Shared>,
    Json(request): Json<ScanRequest>,
) -> Result<StatusCode, ApiError> {
    // all input is checked before the scan counts as running, so a bad request leaves no trace
    let (adapter, endpoint) = request.network.endpoint(state.loopback)?;
    let port = endpoint.port;
    let address = match request.address.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(text) => Some(Address::Ip(
            connection::parse_address(text).map_err(ApiError::bad_request)?,
        )),
    };
    let search = request.narrow.search(address)?;
    let subnet = match request.subnet.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(text) => Some(Subnet::parse(text).map_err(ApiError::bad_request)?),
    };
    let timing = request.timing.checked().map_err(ApiError::bad_request)?;
    let scope = request
        .subnet
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToString::to_string)
        .or_else(|| endpoint.bbmd.map(|bbmd| format!("BBMD {bbmd}")))
        .unwrap_or_else(|| adapter.ip.to_string());
    begin_scan(&state)?;
    let timings = state.timings(Some(&scope), timing);
    let (client, port_unavailable) = match state.connect(&endpoint, timings).await {
        Ok(opened) => opened,
        Err(error) => {
            let reason = failure::chain(&error);
            state.set_scan(ScanStatus::Failed(reason.clone()));
            return Err(ApiError::device(reason));
        }
    };
    let plan = ScanPlan {
        subnet,
        sweep: request.sweep.unwrap_or(true),
        port,
        port_unavailable,
        search: search.clone(),
    };
    spawn_scan(state, scope, search, |state| async move {
        scan_with(&state, &client, &adapter, plan).await
    });
    Ok(StatusCode::ACCEPTED)
}

/// Marks a search as running; refused while one runs.
pub(super) fn begin_scan(state: &AppState) -> Result<(), ApiError> {
    let mut status = crate::locked(&state.scan);
    if matches!(*status, ScanStatus::Running(_)) {
        return Err(ApiError::conflict("a search is already running"));
    }
    // a search replaces the devices a running scan of an object list would write into
    if super::object_lists::any_runs(state) {
        return Err(ApiError::conflict(
            "an object list is being read; stop it or wait for it before searching",
        ));
    }
    *status = ScanStatus::Running(Progress::start());
    Ok(())
}

/// What a search found, with the notes on it.
pub(super) type Found = (ScanReport, Vec<Note>);

/// Runs a search in the background until it ends or is stopped, and remembers the site it found
/// under `scope`, the network or trunk it searched. A narrowed search only adds to that site: the
/// devices it finds are updated, the others stay.
pub(super) fn spawn_scan<F, W>(state: Shared, scope: String, search: Search, work: W)
where
    W: FnOnce(Shared) -> F + Send + 'static,
    F: std::future::Future<Output = anyhow::Result<Found>> + Send,
{
    let earlier = state.earlier_search(&scope);
    tokio::spawn(activity::carried(async move {
        let found = tokio::select! {
            result = work(Arc::clone(&state)) => result,
            () = state.scan_stop.notified() => Ok(found_so_far(&state)),
        };
        match found {
            Ok((report, mut notes)) => {
                if search.adds_to_site() {
                    notes.insert(0, adds_note(&search));
                }
                let view = finish(&state, scope, report, notes, earlier, &search).await;
                state.set_scan(ScanStatus::Done(view));
            }
            Err(error) => state.set_scan(ScanStatus::Failed(failure::chain(&error))),
        }
    }));
}

/// A stopped search ends like a finished one, with the devices it has found.
fn found_so_far(state: &AppState) -> Found {
    let devices = match &*crate::locked(&state.scan) {
        ScanStatus::Running(progress) => progress.devices.clone(),
        _ => Vec::new(),
    };
    let report = scan::ScanReport {
        devices,
        ..scan::ScanReport::default()
    };
    (report, Vec::new())
}

/// Stops the running search; without one there is nothing to do.
pub async fn stop(State(state): State<Shared>) -> StatusCode {
    let running = matches!(*crate::locked(&state.scan), ScanStatus::Running(_));
    if running {
        state.scan_stop.notify_one();
    }
    StatusCode::NO_CONTENT
}

#[derive(Deserialize)]
pub struct LocateRequest {
    #[serde(flatten)]
    network: NetworkRequest,
    /// IP, or IP:PORT when not the BACnet port.
    address: String,
    /// Needed only when the device refuses to tell it, or sits behind a router.
    instance: Option<u32>,
    /// With `mac`: the device sits behind the router at `address`, on this network.
    #[serde(rename = "network")]
    remote_network: Option<u16>,
    mac: Option<String>,
    #[serde(flatten)]
    timing: Timing,
}

/// Finds one device by its address, for when a scan does not reach it.
pub async fn locate(
    State(state): State<Shared>,
    Json(request): Json<LocateRequest>,
) -> Result<Json<DeviceView>, ApiError> {
    let address =
        connection::parse_address(request.address.trim()).map_err(ApiError::bad_request)?;
    if matches!(*crate::locked(&state.scan), ScanStatus::Running(_)) {
        return Err(ApiError::conflict("a search is already running"));
    }
    let (_, endpoint) = request.network.endpoint(state.loopback)?;
    let timing = request.timing.checked().map_err(ApiError::bad_request)?;
    let (client, _) = state
        .connect(&endpoint, state.timings(None, timing))
        .await
        .map_err(|error| ApiError::device(failure::chain(&error)))?;
    let found = match (
        request.remote_network,
        request.mac.as_deref().map(str::trim),
    ) {
        (Some(network), Some(mac)) if !mac.is_empty() => {
            let instance = request.instance.ok_or_else(|| {
                ApiError::bad_request("a device behind a router needs its device ID")
            })?;
            let mac = scan::parse_station(mac).map_err(ApiError::bad_request)?;
            scan::find_routed(&client, instance, address, network, mac).await
        }
        _ => scan::find_one(&client, request.instance, address).await,
    };
    let device = found.map_err(|error| ApiError::device(failure::chain(&error)))?;
    let view = DeviceView::new(&device);
    {
        let mut devices = crate::locked(&state.devices);
        devices.retain(|known| known.instance != device.instance);
        devices.push(device);
    }
    add_to_shown_search(&state, &view);
    // the list is the one of the connection that found the device
    state.list_on_open_connection().await;
    Ok(Json(view))
}

/// The device found by its address belongs to the search shown, finished or remembered, so that the
/// filter in the server knows every device the page shows and the exports hold it.
fn add_to_shown_search(state: &AppState, device: &DeviceView) {
    if let ScanStatus::Done(view) = &mut *crate::locked(&state.scan) {
        view.add_located(device.clone());
        return;
    }
    if let Some(scan) = crate::locked(&state.site)
        .as_mut()
        .and_then(|site| site.scan.as_mut())
    {
        add_to_remembered(scan, device);
    }
}

fn add_to_remembered(scan: &mut serde_json::Value, device: &DeviceView) {
    let view = serde_json::to_value(device).expect("a device view is JSON");
    if let Some(devices) = scan["devices"].as_array_mut() {
        devices.retain(|known| known["instance"] != view["instance"]);
        devices.push(view.clone());
        devices.sort_by_key(|known| known["instance"].as_u64());
    }
    // a site saved before the device list had filters has no last search, which stays missing
    if let Some(found) = scan
        .get_mut("last_search")
        .and_then(|last| last.get_mut("found"))
        .and_then(|found| found.as_array_mut())
        && !found.contains(&view["instance"])
    {
        found.push(view["instance"].clone());
        found.sort_by_key(|id| id.as_u64());
    }
}

async fn scan_with(
    state: &AppState,
    client: &Arc<Client>,
    adapter: &Adapter,
    plan: ScanPlan,
) -> anyhow::Result<Found> {
    let (sweep, targets) = diagnosis::plan_search_sweep(
        &plan.search.reach,
        adapter,
        plan.subnet,
        plan.sweep,
        plan.port,
    );
    let report = scan::run_search(
        client,
        scan::DEFAULT_WHO_IS_WAIT,
        targets,
        &plan.search,
        &|progress| state.set_scan(ScanStatus::Running(progress)),
    )
    .await?;
    let context = diagnosis::Context {
        instances: plan.search.instances,
        ..diagnosis::Context::new(sweep, adapter, plan.port_unavailable)
    };
    let notes = diagnosis::notes(&report, &context);
    Ok((report, notes))
}

/// A search on a link that has no addresses to sweep, MS/TP or BACnet/SC: Who-Is alone, with no
/// notes but the warning on its routers.
pub(super) async fn search_link(
    state: &AppState,
    client: &Arc<Client>,
    who_is_wait: std::time::Duration,
    search: Search,
) -> anyhow::Result<Found> {
    let report = scan::run_search(client, who_is_wait, Vec::new(), &search, &|progress| {
        state.set_scan(ScanStatus::Running(progress))
    })
    .await?;
    let notes = diagnosis::shared_networks(
        report
            .routers
            .iter()
            .map(|router| (router.address.shown(), router.networks.as_slice())),
    );
    Ok((report, notes))
}

#[derive(Serialize, Clone)]
pub struct ScanView {
    devices: Vec<DeviceView>,
    notes: Vec<NoteView<Note>>,
    routers: Vec<RouterView>,
    /// Addresses that speak BACnet but refused to tell their device ID.
    refused: Vec<Refusal>,
    /// What the last search asked and which devices it found; none in a site saved before.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) last_search: Option<LastSearch>,
}

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct RouterView {
    address: String,
    networks: Vec<u16>,
}

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Refusal {
    address: String,
    reason: String,
}

impl ScanView {
    /// This view with the devices, routers and refusals of an earlier search it did not find again.
    pub(super) fn added_to(
        mut self,
        devices: Vec<DeviceView>,
        routers: Vec<RouterView>,
        refused: Vec<Refusal>,
    ) -> Self {
        self.devices = added_to(devices, self.devices, |device| device.instance);
        self.devices.sort_by_key(|device| device.instance);
        self.routers = added_to(routers, self.routers, |router| router.address.clone());
        self.refused = added_to(refused, self.refused, |refusal| refusal.address.clone());
        // a warning on the routers is one on the whole site, also those this search did not ask
        self.notes
            .retain(|note| !matches!(note.note, Note::NetworkShared { .. }));
        let shared = diagnosis::shared_networks(
            self.routers
                .iter()
                .map(|router| (router.address.clone(), router.networks.as_slice())),
        );
        self.notes.extend(shared.into_iter().map(NoteView::new));
        self
    }

    /// A device found by its address: in the list, and found by the last search.
    pub(super) fn add_located(&mut self, view: DeviceView) {
        let instance = view.instance;
        self.devices = added_to(std::mem::take(&mut self.devices), vec![view], |device| {
            device.instance
        });
        self.devices.sort_by_key(|device| device.instance);
        if let Some(last_search) = &mut self.last_search {
            last_search.add_located(instance);
        }
    }

    /// The device as it is now, in place of how the search found it.
    pub(super) fn replace_device(&mut self, view: DeviceView) {
        for device in self
            .devices
            .iter_mut()
            .filter(|device| device.instance == view.instance)
        {
            *device = view.clone();
        }
    }

    pub(super) fn new(report: &ScanReport, notes: Vec<Note>) -> Self {
        ScanView {
            last_search: None,
            devices: report.devices.iter().map(DeviceView::new).collect(),
            notes: notes.into_iter().map(NoteView::new).collect(),
            routers: report
                .routers
                .iter()
                .map(|router| RouterView {
                    address: present::address_text(router.address),
                    networks: router.networks.clone(),
                })
                .collect(),
            refused: report
                .refused
                .iter()
                .map(|(address, reason)| Refusal {
                    address: present::address_text(*address),
                    reason: reason.clone(),
                })
                .collect(),
        }
    }
}

#[derive(Serialize)]
pub struct ScanState {
    state: &'static str,
    phase: Option<&'static str>,
    /// Addresses asked so far and in all, while sweeping.
    asked: usize,
    total: usize,
    found: usize,
    error: Option<String>,
    /// The devices found so far, while the scan runs; when it is done they are in `result`.
    #[serde(skip_serializing_if = "Option::is_none")]
    devices: Option<Vec<DeviceView>>,
    #[serde(flatten)]
    result: Option<ScanView>,
}

/// The scan as the interface follows it; before the first search the remembered site, marked
/// with `remembered_ms`. `connected` says whether its devices can be asked now.
pub async fn scan_state(State(state): State<Shared>) -> Json<serde_json::Value> {
    // a running search holds the connection while it opens it: asking for it would stall the poll
    let running = matches!(*crate::locked(&state.scan), ScanStatus::Running(_));
    let connected = running || state.site_connected().await;
    let mut scan = remembered_scan(&state).unwrap_or_else(|| {
        let status = crate::locked(&state.scan);
        serde_json::to_value(scan_view(&status)).expect("scan state is JSON")
    });
    scan["connected"] = connected.into();
    Json(scan)
}

/// The remembered site's search, while no search has run, with the object lists as they are now.
fn remembered_scan(state: &AppState) -> Option<serde_json::Value> {
    let mut scan = {
        let status = crate::locked(&state.scan);
        if !matches!(*status, ScanStatus::Idle) {
            return None;
        }
        let site = crate::locked(&state.site);
        let site = site.as_ref()?;
        let mut scan = site.scan.clone()?;
        scan["remembered_ms"] = site.saved_ms.into();
        scan
    };
    super::remembered::working_lists(state, &mut scan);
    Some(scan)
}

pub(super) fn scan_view(status: &ScanStatus) -> ScanState {
    let mut view = ScanState {
        state: "idle",
        phase: None,
        asked: 0,
        total: 0,
        found: 0,
        error: None,
        devices: None,
        result: None,
    };
    match status {
        ScanStatus::Idle => {}
        ScanStatus::Running(progress) => {
            view.state = "running";
            view.phase = Some(phase_name(progress.phase));
            view.found = progress.found;
            view.devices = Some(progress.devices.iter().map(DeviceView::new).collect());
            if let Phase::Sweep { asked, total } = progress.phase {
                (view.asked, view.total) = (asked, total);
            }
        }
        ScanStatus::Done(result) => {
            view.state = "done";
            view.found = result.devices.len();
            view.result = Some(result.clone());
        }
        ScanStatus::Failed(reason) => {
            view.state = "failed";
            view.error = Some(reason.clone());
        }
    }
    view
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Device;
    use serde_json::json;

    fn device(instance: u32) -> DeviceView {
        DeviceView::new(&Device {
            instance,
            address: Address::Ip("10.0.0.1:47808".parse().unwrap()),
            remote: None,
            answered_who_is: true,
            details: Default::default(),
            objects: Default::default(),
        })
    }

    #[test]
    fn a_device_added_to_a_site_without_a_last_search_leaves_it_missing() {
        let mut scan = json!({ "state": "done", "devices": [] });
        add_to_remembered(&mut scan, &device(7));
        assert_eq!(scan["devices"][0]["instance"], 7);
        assert!(scan.get("last_search").is_none(), "{scan}");
    }

    #[test]
    fn a_device_added_to_a_remembered_search_counts_as_found() {
        let mut scan = json!({ "devices": [], "last_search": { "found": [3] } });
        add_to_remembered(&mut scan, &device(7));
        assert_eq!(scan["last_search"]["found"], json!([3, 7]));
    }
}
