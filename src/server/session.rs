//! The open BACnet connection and the scan running on it. One connection at a time: a new scan
//! on another adapter, port or BBMD, or on an MS/TP trunk, replaces it.

use std::collections::{HashMap, VecDeque};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::path::PathBuf;
#[cfg(not(target_os = "android"))]
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, Weak};

use anyhow::Context;
use serde::{Deserialize, Serialize};

use super::ApiError;
use super::json::ObjectRef;
use super::recording::Sampler;
use super::scanning::ScanView;
use crate::address::{Address, Link};
use crate::alarms;
#[cfg(not(target_os = "android"))]
use crate::connection::Trunk;
use crate::connection::{self, BACNET_PORT, Client, Connection, Endpoint};
use crate::failure;
use crate::interfaces::{self, Adapter};
use crate::points::Point;
use crate::record::Recording;
use crate::scan::{self, Device, Progress};
use crate::storage;
use crate::waiting::{Timing, Timings};
use crate::watch::Watch;
use crate::write::Journal;
use bacnet_client::client::{ReceivedCOVNotification, ReceivedEventNotification};
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::broadcast;

#[derive(Default)]
pub struct AppState {
    connection: tokio::sync::Mutex<Option<Open>>,
    pub(super) scan: Mutex<ScanStatus>,
    /// Ends a running search, keeping the devices found so far.
    pub(super) scan_stop: tokio::sync::Notify,
    /// The last reading of each device, for the CSV export.
    pub readings: Mutex<HashMap<u32, Vec<Point>>>,
    /// When each reading was made, milliseconds since 1970; none for one remembered by an older
    /// version.
    pub(super) read_times: Mutex<HashMap<u32, u64>>,
    /// Alarm messages received, the last [`KEPT_EVENTS`].
    pub(super) events: Mutex<VecDeque<EventView>>,
    /// How many alarm messages came since the start; the kept ones are capped, this is not.
    pub(super) events_received: std::sync::atomic::AtomicU64,
    /// The site remembered on disk, shown until a new search (site.rs).
    pub(super) site: Mutex<Option<super::site::Site>>,
    /// Readings running in the background or finished, with their request logs.
    pub reads: Mutex<HashMap<u32, super::reading::ReadJob>>,
    /// Scans of a device's object list on its own, running or finished.
    pub(super) list_scans: Mutex<HashMap<u32, super::object_lists::ListScan>>,
    /// The run over the object lists of many devices, running or finished.
    pub(super) list_run: Mutex<super::list_runs::ListRun>,
    pub journal: Mutex<Journal>,
    /// Values the devices report by COV.
    pub watch: Mutex<Watch>,
    /// Where the write log and the recording backup are kept; none means memory only.
    pub data_dir: Option<PathBuf>,
    /// The devices of the last finished scan, for the CSV export.
    pub devices: Mutex<Vec<Device>>,
    pub recording: Mutex<Recording>,
    /// The recording's backup file; locked from building the CSV to writing it (recording.rs).
    pub(super) recording_backup: Mutex<crate::recording_backup::Backup>,
    /// Why the last save of the recording failed, until one works; the page says so.
    pub(super) recording_save_failure: Mutex<Option<String>>,
    /// What a user waits for goes before the reading of a list (precedence.rs).
    pub precedence: crate::precedence::Precedence,
    pub sampler: Mutex<Option<Sampler>>,
    /// The loopback interface counts as an adapter (browser tests).
    pub loopback: bool,
    /// Where the web server listens; requests must name it (guard.rs). `None` in tests that call
    /// the router directly.
    pub web_address: Option<std::net::SocketAddr>,
    /// What listening to an MS/TP trunk last heard, and on which port: joining needs it
    /// (docs/concept-mstp.md).
    #[cfg(not(target_os = "android"))]
    pub(super) heard: Mutex<Option<(String, crate::mstp::Heard)>>,
    /// The trunk whose adapter was pulled out, until bacnetio is on a connection again or the page
    /// went the way back (docs/concept-mstp.md, "The adapter is pulled out").
    #[cfg(not(target_os = "android"))]
    lost_trunk: Mutex<Option<Trunk>>,
    /// The adapter is gone and bacnetio has been on no connection since, though the page went the
    /// way back: a recording shows the outage as a gap until a connection is open again.
    #[cfg(not(target_os = "android"))]
    adapter_outage: std::sync::atomic::AtomicBool,
    /// The certificates of the BACnet/SC site chosen in the search settings (docs/concept-sc.md).
    #[cfg(feature = "sc")]
    pub(super) sc: Mutex<crate::sc_certificates::Certificates>,
    /// bacnetio's own traffic, while a capture runs (docs/concept-toolbox.md part 3).
    pub(super) capture: Arc<crate::capture::Capture>,
    /// The connection the listed devices were found over; none for devices remembered by a site,
    /// which only the kind of link says where to reach.
    listed_on: Mutex<Option<Key>>,
    /// The timeout and retries of the last search, for a connection opened without one.
    search_timing: Mutex<Timing>,
    /// The secret in the address of every plugin file, new at each start (plugins.rs).
    pub(super) plugin_files: super::plugins::FilesToken,
    /// Held by every route that changes the plugins folder, so two installs of the same plugin
    /// (a double click, two tabs) or an install and a removal never mix their files.
    pub(super) plugin_writes: Mutex<()>,
    /// Whether an AI program may read through `/mcp`, and what it read (docs/concept-ai.md).
    pub(super) ai: super::ai_access::AiAccess,
    /// Every request to a device and what else happens on the network, across connections
    /// (docs/concept-traffic.md).
    pub activity: Arc<crate::activity::Activity>,
}

pub type Shared = Arc<AppState>;

struct Open {
    key: Key,
    connection: Connection,
    opened: Opened,
}

impl Open {
    /// The computer slept so long that the BBMD has dropped bacnetio: its renewal stood still too,
    /// and until it comes a search would reach no one.
    fn registration_lapsed(&self) -> bool {
        matches!(self.key, Key::Ip(_, _, Some(_)))
            && self.opened.slept() >= connection::FOREIGN_DEVICE_TTL / 2
    }
}

/// When a connection was opened, by the clock and by the time the computer was awake.
struct Opened {
    clock: SystemTime,
    awake: Instant,
}

impl Opened {
    fn now() -> Opened {
        Opened {
            clock: SystemTime::now(),
            awake: Instant::now(),
        }
    }

    /// How long the computer slept since; nothing where the system counts sleep as time (Windows),
    /// whose renewals then come at once. A clock set forward looks the same and only costs a
    /// connection opened again.
    fn slept(&self) -> Duration {
        let by_clock = self.clock.elapsed().unwrap_or_default();
        by_clock.saturating_sub(self.awake.elapsed())
    }
}

/// What a connection was opened with: interface, port and BBMD, or an MS/TP trunk.
#[derive(Clone, PartialEq)]
enum Key {
    Ip(Ipv4Addr, u16, Option<SocketAddrV4>),
    #[cfg(not(target_os = "android"))]
    Mstp(Trunk),
    /// The hubs of a BACnet/SC network.
    #[cfg(feature = "sc")]
    Sc(crate::sc_connection::Hubs),
}

/// The open connection a search can go on.
pub(super) enum OpenLink {
    /// BACnet/IP: the adapter, port and BBMD of the connection.
    Ip(NetworkRequest),
    /// The MS/TP trunk bacnetio is on.
    #[cfg(not(target_os = "android"))]
    Mstp(Trunk, Arc<Client>),
    /// The BACnet/SC network bacnetio is on.
    #[cfg(feature = "sc")]
    Sc(crate::sc_connection::Hubs, Arc<Client>),
}

#[derive(Default)]
pub(super) enum ScanStatus {
    #[default]
    Idle,
    Running(Progress),
    Done(ScanView),
    Failed(String),
}

impl AppState {
    /// Keeps the reading of a device with the time it was made.
    pub(super) fn keep_reading(&self, device: u32, points: Vec<Point>, read_ms: u64) {
        crate::locked(&self.read_times).insert(device, read_ms);
        crate::locked(&self.readings).insert(device, points);
    }

    pub(super) fn read_time(&self, device: u32) -> Option<u64> {
        crate::locked(&self.read_times).get(&device).copied()
    }

    pub(super) fn forget_readings(&self) {
        crate::locked(&self.readings).clear();
        crate::locked(&self.read_times).clear();
    }

    /// Every write and release is appended here, so held values survive a restart.
    pub fn journal_file(&self) -> Option<PathBuf> {
        self.data_dir
            .as_ref()
            .map(|dir| dir.join(storage::JOURNAL_FILE))
    }

    /// State with the write log of earlier sessions, read from `data_dir`.
    pub fn with_data_dir(data_dir: PathBuf) -> anyhow::Result<Self> {
        let journal_file = data_dir.join(storage::JOURNAL_FILE);
        let (entries, unreadable) = storage::load(&journal_file)
            .with_context(|| format!("cannot read {}", journal_file.display()))?;
        if unreadable > 0 {
            crate::messages::notice!(
                "Note: {unreadable} line(s) of {} could not be read and were skipped.",
                journal_file.display()
            );
        }
        let mut journal = Journal::default();
        entries.into_iter().for_each(|entry| journal.record(entry));
        let site = super::site::load(&data_dir).unwrap_or_else(|reason| {
            crate::messages::notice!(
                "Note: the remembered site could not be read and starts empty: {reason}"
            );
            None
        });
        for problem in super::plugin_folder::finish_interrupted(&data_dir) {
            crate::messages::notice!(
                "Note: an interrupted plugin install could not be set right: {problem}"
            );
        }
        for problem in super::plugin_folder::move_old_plugins(&data_dir) {
            crate::messages::notice!(
                "Note: an installed plugin could not be moved into its folder: {problem}"
            );
        }
        if let Err(reason) = crate::recording_backup::set_aside(&data_dir) {
            crate::messages::notice!(
                "Note: the recording of the earlier session could not be set aside: {reason}"
            );
        }
        let state = AppState {
            ai: super::ai_access::AiAccess::load(&data_dir),
            site: Mutex::new(site),
            journal: Mutex::new(journal),
            recording_backup: Mutex::new(crate::recording_backup::Backup::in_folder(
                data_dir.clone(),
            )),
            data_dir: Some(data_dir),
            ..AppState::default()
        };
        super::remembered::restore(&state);
        #[cfg(feature = "sc")]
        super::sc::restore(&state);
        Ok(state)
    }

    /// The client of the open connection; there is none before the first scan. It knows where the
    /// devices of the list on its link are, as the search or the site found them.
    pub async fn client(&self) -> Result<Arc<Client>, ApiError> {
        let client = match &*self.connection.lock().await {
            Some(open) => Arc::clone(&open.connection.client),
            // with devices listed, from memory or a connection since closed, there is no search to
            // start from nothing: the site needs its connection
            None => {
                #[cfg(not(target_os = "android"))]
                if let Some(trunk) = self.lost_trunk() {
                    return Err(ApiError::conflict(adapter_gone(&trunk)));
                }
                return Err(ApiError::conflict(
                    if crate::locked(&self.devices).is_empty() {
                        "search for devices first"
                    } else {
                        NOT_CONNECTED
                    },
                ));
            }
        };
        self.tell_listed(&client);
        Ok(client)
    }

    /// Whether the open connection is the one the listed devices were found over; for devices a
    /// site remembered, one of their kind of link. Without devices, whether one is open.
    pub(super) async fn site_connected(&self) -> bool {
        let current = self.connection.lock().await;
        let Some(open) = current.as_ref() else {
            return false;
        };
        let devices = crate::locked(&self.devices);
        if devices.is_empty() {
            return true;
        }
        match &*crate::locked(&self.listed_on) {
            Some(key) => *key == open.key,
            None => {
                let link = connection::link(&open.connection.client);
                devices.iter().any(|device| device.address.link() == link)
            }
        }
    }

    /// Notes that the devices now listed were found over the open connection.
    pub(super) async fn list_on_open_connection(&self) {
        let key = self
            .connection
            .lock()
            .await
            .as_ref()
            .map(|open| open.key.clone());
        *crate::locked(&self.listed_on) = key;
    }

    /// Notes that the devices now listed are a site's memory, found over no connection of now.
    pub(super) fn list_from_memory(&self) {
        *crate::locked(&self.listed_on) = None;
    }

    /// The client, for a request to `device`: refuses a device neither the client nor the list
    /// knows on this connection, in words, instead of the library's "not in device table".
    pub async fn client_reaching(&self, device: u32) -> Result<Arc<Client>, ApiError> {
        let client = self.client().await?;
        if client.known_device(device).await.is_none() {
            return Err(ApiError::conflict(not_known(device)));
        }
        self.aim_at_used(&client, device).await?;
        Ok(client)
    }

    /// Where several listed devices share `device`, makes requests by the ID go to the first of
    /// them, the one BACnetIO works with (docs/concept-duplicate-ids.md): the client holds one row
    /// per ID, and a read, a write and a recording must never reach different devices.
    pub async fn aim_at_used(&self, client: &Client, device: u32) -> Result<(), ApiError> {
        let link = connection::link(client);
        let used = {
            let devices = crate::locked(&self.devices);
            let mut sharing = devices
                .iter()
                .filter(|known| known.instance == device && known.address.link() == link);
            let first = sharing.next().cloned();
            first.filter(|_| sharing.next().is_some())
        };
        match used {
            Some(used) => scan::aim_at(client, &used)
                .await
                .map_err(|error| ApiError::device(failure::chain(&error))),
            None => Ok(()),
        }
    }

    /// Gives `client` where the listed devices of its link are, for a request to one that its
    /// table never held or lost; a device found over IP is not on the trunk, and its address
    /// means nothing there.
    fn tell_listed(&self, client: &Client) {
        let link = connection::link(client);
        let rows = crate::locked(&self.devices)
            .iter()
            .filter(|device| device.address.link() == link)
            .filter_map(scan::table_row)
            .collect();
        client.know_listed(rows);
    }

    /// The client, made ready for `device`: opens a connection on the default adapter if none is
    /// open, and finds the device at `address` or by Who-Is if the client does not know it. So
    /// values held from an earlier session can be released without a scan first.
    pub async fn client_for(
        self: &Arc<Self>,
        device: u32,
        address: Option<Address>,
    ) -> Result<Arc<Client>, ApiError> {
        let client = self.reachable_client(device, address).await?;
        if client.known_device(device).await.is_none() {
            scan::locate(&client, Some(device), address, scan::DEFAULT_WHO_IS_WAIT)
                .await
                .map_err(|error| ApiError::device(failure::chain(&error)))?;
        }
        self.aim_at_used(&client, device).await?;
        Ok(client)
    }

    /// As `client_for`, for a device whose communication bacnetio stopped: it answers nothing but
    /// the command to talk again, so it is taken as being at `address` without asking.
    pub async fn client_for_silent(
        self: &Arc<Self>,
        device: u32,
        address: Option<Address>,
    ) -> Result<Arc<Client>, ApiError> {
        let Some(address) = address else {
            return self.client_for(device, None).await;
        };
        let client = self.reachable_client(device, Some(address)).await?;
        if client.known_device(device).await.is_none() {
            client
                .add_device(device, &address.mac())
                .await
                .map_err(|error| ApiError::device(failure::words(&error)))?;
        }
        self.aim_at_used(&client, device).await?;
        Ok(client)
    }

    /// The open client, or one on the default adapter, on the link the device was reached over.
    async fn reachable_client(
        self: &Arc<Self>,
        device: u32,
        address: Option<Address>,
    ) -> Result<Arc<Client>, ApiError> {
        #[cfg(not(target_os = "android"))]
        if matches!(address, None | Some(Address::Mstp(_)))
            && let Some(trunk) = self.lost_trunk()
        {
            return Err(ApiError::conflict(adapter_gone(&trunk)));
        }
        // a value held over a trunk is released over that trunk: bacnetio joins one only after
        // listening, never by itself (docs/concept-mstp.md); the same for an SC network
        if let Some(reason) = other_link(device, address, self.link().await) {
            return Err(ApiError::conflict(reason));
        }
        match self.client().await {
            Ok(client) => Ok(client),
            Err(_) => {
                let (_, endpoint) = NetworkRequest::default().endpoint(self.loopback)?;
                let search = *crate::locked(&self.search_timing);
                let timings = self.timings(None, search);
                Ok(self
                    .connect(&endpoint, timings)
                    .await
                    .map_err(|error| ApiError::device(failure::chain(&error)))?
                    .0)
            }
        }
    }

    /// Reuses the open connection if it has the same endpoint, else replaces it.
    pub(super) async fn connect(
        self: &Arc<Self>,
        endpoint: &Endpoint,
        timings: Timings,
    ) -> anyhow::Result<(Arc<Client>, Option<String>)> {
        let key = Key::Ip(endpoint.interface, endpoint.port, endpoint.bbmd);
        self.connect_with(key, timings, |timings| connection::open(endpoint, timings))
            .await
    }

    /// Joins the MS/TP trunk, or stays on it when already there with the same settings.
    #[cfg(not(target_os = "android"))]
    pub(super) async fn join(
        self: &Arc<Self>,
        trunk: &Trunk,
        timings: Timings,
    ) -> anyhow::Result<Arc<Client>> {
        let key = Key::Mstp(trunk.clone());
        let (client, _) = self
            .connect_with(key, timings, |timings| {
                connection::open_mstp(trunk, timings)
            })
            .await?;
        Ok(client)
    }

    /// Leaves the MS/TP trunk, closing its port; the trunk it was on, if bacnetio was on one.
    #[cfg(not(target_os = "android"))]
    pub(super) async fn leave(&self) -> anyhow::Result<Option<Trunk>> {
        // the way back from a pulled adapter: its port was closed when it was missed
        *crate::locked(&self.lost_trunk) = None;
        self.close_where(|key| match key {
            Key::Mstp(trunk) => Some(trunk.clone()),
            _ => None,
        })
        .await
    }

    /// The trunk whose adapter was pulled out, while bacnetio is on no connection since.
    #[cfg(not(target_os = "android"))]
    pub(super) fn lost_trunk(&self) -> Option<Trunk> {
        crate::locked(&self.lost_trunk).clone()
    }

    /// Whether a recording has to show gaps: the adapter was lost and no connection is open since.
    pub(crate) fn adapter_outage(&self) -> bool {
        #[cfg(not(target_os = "android"))]
        return self.adapter_outage.load(Ordering::Relaxed);
        #[cfg(target_os = "android")]
        false
    }

    /// Ends the connection to the trunk when its adapter is gone: the page and requests say so
    /// from then on, the log gets an entry and the dead port is closed, so that the adapter has
    /// its name again when it is plugged in. Never joins again: listening comes first
    /// (docs/concept-mstp.md). Returns whether it ended one now.
    #[cfg(not(target_os = "android"))]
    pub(super) async fn retire_lost_adapter(self: &Arc<Self>) -> bool {
        let open = {
            let mut current = self.connection.lock().await;
            let lost = matches!(
                &*current,
                Some(Open { key: Key::Mstp(_), connection, .. }) if crate::mstp::adapter_lost(&connection.client)
            );
            let Some(open) = current.take_if(|_| lost) else {
                return false;
            };
            if let Key::Mstp(trunk) = &open.key {
                *crate::locked(&self.lost_trunk) = Some(trunk.clone());
                self.adapter_outage.store(true, Ordering::Relaxed);
                *crate::locked(&self.heard) = None;
                super::serial::log_adapter_lost(self, trunk);
            }
            open
        };
        // requests under way fail by themselves; closing must not hold the next ones back
        tokio::spawn(async move {
            if let Err(error) = open.connection.close_when_idle(REQUESTS_END_WAIT).await {
                crate::messages::notice!(
                    "Warning: cannot close the serial port of the lost adapter: {error:#}"
                );
            }
        });
        true
    }

    /// Joins the hub of a BACnet/SC network, or stays on it when already there.
    #[cfg(feature = "sc")]
    pub(super) async fn join_sc(
        self: &Arc<Self>,
        hubs: &crate::sc_connection::Hubs,
        tls: bacnet_transport::sc_tls::ScNodeTlsConfig,
        identity: crate::sc_identity::Identity,
        timings: Timings,
    ) -> anyhow::Result<Arc<Client>> {
        let key = Key::Sc(hubs.clone());
        let (client, _) = self
            .connect_with(key, timings, |timings| {
                crate::sc_connection::open_sc(hubs, tls, identity, timings)
            })
            .await?;
        Ok(client)
    }

    /// Leaves the SC network; its hubs, if bacnetio was on one.
    #[cfg(feature = "sc")]
    pub(super) async fn leave_sc(&self) -> anyhow::Result<Option<crate::sc_connection::Hubs>> {
        self.close_where(|key| match key {
            Key::Sc(hubs) => Some(hubs.clone()),
            _ => None,
        })
        .await
    }

    /// The hubs of the SC network bacnetio is on, with the state of the connection.
    #[cfg(feature = "sc")]
    pub(super) async fn sc_network(
        &self,
    ) -> Option<(
        crate::sc_connection::Hubs,
        Option<crate::sc_connection::HubStatus>,
    )> {
        match &*self.connection.lock().await {
            Some(Open {
                key: Key::Sc(hubs),
                connection,
                ..
            }) => Some((
                hubs.clone(),
                crate::sc_connection::hub_status(&connection.client),
            )),
            _ => None,
        }
    }

    /// Closes the connection when `which` picks it, once its requests have ended.
    async fn close_where<T>(&self, which: impl Fn(&Key) -> Option<T>) -> anyhow::Result<Option<T>> {
        let mut current = self.connection.lock().await;
        let Some(found) = current.as_ref().and_then(|open| which(&open.key)) else {
            return Ok(None);
        };
        if let Some(open) = current.take() {
            open.connection.close_when_idle(REQUESTS_END_WAIT).await?;
        }
        Ok(Some(found))
    }

    /// The open connection as a search on it needs it; `None` when none is open.
    pub(super) async fn open_link(&self) -> Option<OpenLink> {
        let current = self.connection.lock().await;
        let open = current.as_ref()?;
        Some(match &open.key {
            Key::Ip(interface, port, bbmd) => OpenLink::Ip(NetworkRequest {
                interface: Some(*interface),
                port: Some(*port),
                bbmd: bbmd.map(|bbmd| bbmd.to_string()),
            }),
            #[cfg(not(target_os = "android"))]
            Key::Mstp(trunk) => OpenLink::Mstp(trunk.clone(), Arc::clone(&open.connection.client)),
            #[cfg(feature = "sc")]
            Key::Sc(hubs) => OpenLink::Sc(hubs.clone(), Arc::clone(&open.connection.client)),
        })
    }

    /// The adapter's address of the open BACnet/IP connection.
    #[cfg(target_os = "android")]
    pub(super) async fn open_interface(&self) -> Option<Ipv4Addr> {
        match self.connection.lock().await.as_ref()?.key {
            Key::Ip(interface, ..) => Some(interface),
            #[cfg(feature = "sc")]
            Key::Sc(_) => None,
        }
    }

    /// The kind of link bacnetio is on; BACnet/IP also when no connection is open, as one on the
    /// default adapter is opened then.
    async fn link(&self) -> Link {
        match &*self.connection.lock().await {
            #[cfg(not(target_os = "android"))]
            Some(Open {
                key: Key::Mstp(_), ..
            }) => Link::Mstp,
            #[cfg(feature = "sc")]
            Some(Open {
                key: Key::Sc(_), ..
            }) => Link::Sc,
            _ => Link::Ip,
        }
    }

    /// The trunk bacnetio is on, if it is on one.
    #[cfg(not(target_os = "android"))]
    pub(super) async fn trunk(&self) -> Option<Trunk> {
        self.on_trunk(|trunk, _| trunk.clone()).await
    }

    /// The trunk bacnetio is on with how it kept the ring's timing so far, if it is on one.
    #[cfg(not(target_os = "android"))]
    pub(super) async fn trunk_timing(&self) -> Option<(Trunk, Option<crate::mstp::TokenTiming>)> {
        self.on_trunk(|trunk, connection| {
            (trunk.clone(), crate::mstp::token_timing(&connection.client))
        })
        .await
    }

    /// What `read` takes from the trunk bacnetio is on and its connection, if it is on one.
    #[cfg(not(target_os = "android"))]
    async fn on_trunk<T>(&self, read: impl FnOnce(&Trunk, &Connection) -> T) -> Option<T> {
        match &*self.connection.lock().await {
            Some(Open {
                key: Key::Mstp(trunk),
                connection,
                ..
            }) => Some(read(trunk, connection)),
            _ => None,
        }
    }

    /// Reuses the open connection with `key` when its client waits as long as `timings` need,
    /// else opens a new one: the client's timeout is fixed when it is built.
    async fn connect_with<F>(
        self: &Arc<Self>,
        key: Key,
        timings: Timings,
        open: impl FnOnce(Timings) -> F,
    ) -> anyhow::Result<(Arc<Client>, Option<String>)>
    where
        F: std::future::Future<Output = anyhow::Result<Connection>>,
    {
        *crate::locked(&self.search_timing) = timings.search;
        let mut current = self.connection.lock().await;
        if let Some(open) = current
            .as_ref()
            .filter(|open| open.key == key && !open.registration_lapsed())
        {
            let client = &open.connection.client;
            if client.timeout_ms() == timings.client_timeout_ms(client.default_timeout_ms()) {
                client.set_timings(timings);
                return Ok((Arc::clone(client), open.connection.port_unavailable.clone()));
            }
        }
        // the same network opened again with another timeout keeps knowing its devices: a search
        // on it need not hear them all again for them to be read
        let mut known = Vec::new();
        if let Some(old) = current.take() {
            if old.key == key {
                known = old.connection.client.known_devices().await;
            }
            old.connection.close_when_idle(REQUESTS_END_WAIT).await?;
            // a search over IP leaves the trunk as the button does, and the log says so; on the
            // same trunk or hub with another timeout bacnetio stays
            #[cfg(not(target_os = "android"))]
            if let Key::Mstp(trunk) = &old.key
                && old.key != key
            {
                super::serial::log_trunk(self, trunk, "Left");
            }
            #[cfg(feature = "sc")]
            if let Key::Sc(hubs) = &old.key
                && old.key != key
            {
                super::sc::log_hub(self, &hubs.primary, "Left");
            }
        }
        let connection = open(timings).await?;
        connection.client.take_over(known);
        // a device reports to the connection it was asked over: the subscriptions of the old one
        // are gone with it
        crate::locked(&self.watch).forget_subscriptions();
        connection.client.record_into(Arc::clone(&self.activity));
        self.capture.follow(&connection.client);
        tokio::spawn(follow_notifications(
            Arc::clone(self),
            connection.client.cov_notifications(),
        ));
        tokio::spawn(follow_events(
            Arc::clone(self),
            connection.client.event_notifications(),
        ));
        tokio::spawn(keep_devices_known(
            Arc::clone(self),
            Arc::downgrade(&connection.client),
            connection::link(&connection.client),
        ));
        let found = (
            Arc::clone(&connection.client),
            connection.port_unavailable.clone(),
        );
        #[cfg(not(target_os = "android"))]
        {
            *crate::locked(&self.lost_trunk) = None;
            self.adapter_outage.store(false, Ordering::Relaxed);
            if matches!(key, Key::Mstp(_)) {
                tokio::spawn(watch_adapter(
                    Arc::clone(self),
                    Arc::downgrade(&connection.client),
                ));
            }
        }
        *current = Some(Open {
            key,
            connection,
            opened: Opened::now(),
        });
        Ok(found)
    }

    /// The client of the connection open now, if there is one.
    pub(super) async fn open_client(&self) -> Option<Arc<Client>> {
        self.connection
            .lock()
            .await
            .as_ref()
            .map(|open| Arc::clone(&open.connection.client))
    }

    /// What a search waits with: `search` from its settings, and the values of the devices of the
    /// site kept for `scope`, the network it searches; the site shown without one.
    pub(super) fn timings(&self, scope: Option<&str>, search: Timing) -> Timings {
        let devices = match scope {
            Some(scope) => self.kept_choices(scope).timings().clone(),
            None => crate::locked(&self.site)
                .as_ref()
                .map(|site| site.timings.clone())
                .unwrap_or_default(),
        };
        Timings { search, devices }
    }

    /// Gives the open client the values of the devices of the site shown, after they changed or
    /// another site was opened. Whether a timeout is longer than the open client waits, so that it
    /// applies in full only from the next search.
    pub(super) async fn share_timings(&self) -> bool {
        let Some(client) = self.open_client().await else {
            return false;
        };
        let mut timings = client.timings();
        timings.devices = self.timings(None, Timing::default()).devices;
        let needed = timings.client_timeout_ms(client.default_timeout_ms());
        client.set_timings(timings);
        client.timeout_ms() < needed
    }

    pub(super) fn set_scan(&self, status: ScanStatus) {
        *crate::locked(&self.scan) = status;
    }
}

/// Why nothing can be read from the devices listed while no connection is open, and what to do.
pub(super) const NOT_CONNECTED: &str = "connect to the site first: bacnetio is not connected; \
    search again from bacnetio's page (on an MS/TP trunk, listen to it and join it there)";

/// How long closing a connection waits for the requests under way; new ones wait for the lock.
const REQUESTS_END_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// Alarm messages kept, the latest ones: a chattering device must not fill the memory.
const KEPT_EVENTS: usize = 500;
const KEEP_KNOWN_EVERY: std::time::Duration = std::time::Duration::from_secs(60);
/// Well before the client's 10 minutes, so a lost answer still leaves a second try.
const ASK_AGAIN_AFTER: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// One alarm message from a device: it reports an object changing state, unasked.
#[derive(Clone, Serialize)]
pub struct EventView {
    /// Seconds since 1970-01-01 UTC, when bacnetio received it.
    time: u64,
    device: u32,
    #[serde(flatten)]
    object: ObjectRef,
    from: String,
    to: String,
    text: Option<String>,
}

/// Collects the alarm messages until the connection closes. Devices send them to computers listed in
/// their notification classes, so this may stay empty.
async fn follow_events(state: Shared, mut events: broadcast::Receiver<ReceivedEventNotification>) {
    loop {
        match events.recv().await {
            Ok(received) => {
                let event = received.notification;
                let view = EventView {
                    time: crate::unix_time::seconds(SystemTime::now()),
                    device: event.initiating_device_identifier.instance_number(),
                    object: ObjectRef::new(event.event_object_identifier),
                    from: alarms::state_text(event.from_state),
                    to: alarms::state_text(event.to_state),
                    text: event.message_text.clone(),
                };
                let mut kept = crate::locked(&state.events);
                if kept.len() == KEPT_EVENTS {
                    kept.pop_front();
                }
                kept.push_back(view);
                state
                    .events_received
                    .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            // missed some under load; the device's alarm list still has them
            Err(broadcast::error::RecvError::Lagged(_)) => {}
            Err(broadcast::error::RecvError::Closed) => return,
        }
    }
}

/// Keeps the live values up to date until the connection closes.
async fn follow_notifications(
    state: Shared,
    mut notifications: broadcast::Receiver<ReceivedCOVNotification>,
) {
    loop {
        match notifications.recv().await {
            Ok(received) => {
                let time = SystemTime::now();
                let notification = &received.notification;
                let device = notification.initiating_device_identifier.instance_number();
                let object = notification.monitored_object_identifier;
                state.activity.cov(device);
                let value = {
                    let mut watch = crate::locked(&state.watch);
                    watch.apply(notification, time);
                    watch
                        .reported(device, object)
                        .and_then(|live| crate::record::number(&live.value))
                };
                if crate::locked(&state.sampler).is_some() {
                    crate::locked(&state.recording).record_report(device, object, time, value);
                }
            }
            // missed some; the next notification brings the current value again
            Err(broadcast::error::RecvError::Lagged(_)) => {}
            Err(broadcast::error::RecvError::Closed) => return,
        }
    }
}

/// The client forgets a device 10 minutes after its last I-Am, answers to requests do not count,
/// and then every request to it fails. Before that, ask each known device again; note one that
/// only answers at its address again, and one behind a router again at the address it was found
/// at: a router need not pass a Who-Is on (field test 15 December), and the requests to the device
/// show whether it is still there. A local device that no longer answers is forgotten.
/// Holds the client only weakly between rounds, so a search on another adapter can close it.
/// Only devices of the client's own link: a device found over IP is not on the trunk, and its
/// address means nothing there.
async fn keep_devices_known(state: Shared, client: Weak<Client>, link: Link) {
    let mut ticks = tokio::time::interval(KEEP_KNOWN_EVERY);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        ticks.tick().await;
        let current = state.client().await.ok();
        let Some(client) = current.filter(|current| Arc::as_ptr(current) == client.as_ptr()) else {
            return;
        };
        let known: Vec<(u32, Renewal)> = crate::locked(&state.devices)
            .iter()
            .filter(|device| device.address.link() == link)
            .map(|device| (device.instance, Renewal::of(device)))
            .collect();
        for (instance, renewal) in known {
            let fresh = client
                .get_device(instance)
                .await
                .is_some_and(|found| found.last_seen.elapsed() < ASK_AGAIN_AFTER);
            if fresh {
                continue;
            }
            match renewal {
                Renewal::WhoIs => scan::ask_again(&client, instance).await,
                Renewal::AtAddress(address) => {
                    let _ = client.add_device(instance, &address.mac()).await;
                }
                Renewal::ThroughRouter => {
                    // put back from where it was reached if the table lost it, then noted afresh
                    if let Some(row) = client.known_device(instance).await
                        && let Err(reason) = client.restore(&row).await
                    {
                        crate::messages::notice!(
                            "Warning: device {instance} is not known again: {reason}"
                        );
                    }
                }
            }
        }
    }
}

/// How [`keep_devices_known`] keeps a device in the client's table.
enum Renewal {
    /// It answers Who-Is: asked again.
    WhoIs,
    /// It only answers at its address: noted there again.
    AtAddress(Address),
    /// Behind a router: noted again at the address it was reached at.
    ThroughRouter,
}

impl Renewal {
    fn of(device: &Device) -> Self {
        if device.remote.is_some() {
            Renewal::ThroughRouter
        } else if device.answered_who_is {
            Renewal::WhoIs
        } else {
            Renewal::AtAddress(device.address)
        }
    }
}

/// How often the adapter of a trunk is looked at: a count in the transport, no request.
#[cfg(not(target_os = "android"))]
const ADAPTER_CHECK_EVERY: std::time::Duration = std::time::Duration::from_millis(500);

/// Looks at the adapter of the trunk bacnetio joined until it is pulled out or the connection
/// ends, so the loss is noticed with no page open and no request under way. Holds the client only
/// weakly, so that closing it is not held back.
#[cfg(not(target_os = "android"))]
async fn watch_adapter(state: Shared, client: Weak<Client>) {
    loop {
        tokio::time::sleep(ADAPTER_CHECK_EVERY).await;
        if client.strong_count() == 0 || state.retire_lost_adapter().await {
            return;
        }
    }
}

/// Why nothing can be asked on a trunk whose adapter was pulled out, and the way back.
#[cfg(not(target_os = "android"))]
pub(super) fn adapter_gone(trunk: &Trunk) -> String {
    format!(
        "the adapter on {} is gone: plug it in, then listen to the trunk and join it again",
        trunk.port
    )
}

/// A device neither the client nor the list knows on the connection open now.
fn not_known(device: u32) -> String {
    format!("device {device} is not known on this connection: search for it first")
}

/// Why `device`, last reached at `address`, cannot be reached on the link bacnetio is on now: it
/// sits on an MS/TP trunk or a BACnet/SC network and bacnetio is not there, or the other way round.
fn other_link(device: u32, address: Option<Address>, link: Link) -> Option<String> {
    let address = address.filter(|address| address.link() != link)?;
    Some(match (address, link) {
        (Address::Mstp(station), _) => format!(
            "device {device} sits on an MS/TP trunk as station {station}: listen to the trunk \
             and join it first"
        ),
        (Address::Sc(_), _) => format!(
            "device {device} is on a BACnet/SC network as {}: connect to its hub first",
            address.shown()
        ),
        (Address::Ip(_), Link::Mstp) => {
            format!(
                "device {device} is on BACnet/IP: leave the trunk and search on BACnet/IP first"
            )
        }
        (Address::Ip(_), _) => format!(
            "device {device} is on BACnet/IP: leave the SC network and search on BACnet/IP first"
        ),
    })
}

/// Adapter, port and BBMD of a request; all optional.
#[derive(Deserialize, Default)]
pub struct NetworkRequest {
    /// IP of the adapter; the default one if missing.
    interface: Option<Ipv4Addr>,
    port: Option<u16>,
    /// IP or IP:PORT.
    bbmd: Option<String>,
}

impl NetworkRequest {
    pub(super) fn endpoint(&self, loopback: bool) -> Result<(Adapter, Endpoint), ApiError> {
        let bbmd = match self.bbmd.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(text) => Some(connection::parse_address(text).map_err(ApiError::bad_request)?),
        };
        let adapter =
            interfaces::choose(self.interface, loopback).map_err(ApiError::bad_request)?;
        let endpoint = Endpoint {
            interface: adapter.ip,
            broadcast: adapter.broadcast(),
            port: self.port.unwrap_or(BACNET_PORT),
            bbmd,
        };
        Ok((adapter, endpoint))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint(port: u16) -> Endpoint {
        Endpoint {
            interface: Ipv4Addr::LOCALHOST,
            broadcast: Ipv4Addr::new(127, 255, 255, 255),
            port,
            bbmd: None,
        }
    }

    #[test]
    fn a_device_is_reached_only_over_the_link_it_was_written_on() {
        let station = Some(Address::Mstp(5));
        let ip = Some(Address::Ip("10.0.0.20:47808".parse().unwrap()));
        assert!(
            other_link(2005, station, Link::Ip)
                .unwrap()
                .contains("sits on an MS/TP trunk as station 5")
        );
        assert_eq!(other_link(2005, station, Link::Mstp), None);
        assert!(
            other_link(3001, ip, Link::Mstp)
                .unwrap()
                .contains("leave the trunk")
        );
        assert_eq!(other_link(3001, ip, Link::Ip), None);
        // behind a router no address is kept: the open connection is tried
        assert_eq!(other_link(3001, None, Link::Mstp), None);
        // an SC device only over its network, and IP devices not from there
        let sc = Some(Address::Sc([0x20, 0, 0, 0, 0, 1]));
        assert_eq!(
            other_link(5001, sc, Link::Ip).unwrap(),
            "device 5001 is on a BACnet/SC network as SC 20:00:00:00:00:01: connect to its hub first"
        );
        assert_eq!(other_link(5001, sc, Link::Sc), None);
        assert!(
            other_link(3001, ip, Link::Sc)
                .unwrap()
                .contains("leave the SC network")
        );
    }

    /// The tasks that follow a connection must not keep it open: a search on another adapter or
    /// port has to close it ("a request is still running" otherwise, field test 2 November).
    #[tokio::test]
    async fn a_search_elsewhere_replaces_the_connection() {
        let state = Arc::new(AppState::default());
        state
            .connect(&endpoint(47_891), Timings::default())
            .await
            .unwrap();
        tokio::task::yield_now().await;
        state
            .connect(&endpoint(47_892), Timings::default())
            .await
            .unwrap();
    }

    /// The client's timeout is fixed when it is built: a search that needs a longer one opens the
    /// connection again, one with the same values or only other retries keeps it.
    #[tokio::test]
    async fn a_search_that_waits_longer_opens_the_connection_again() {
        let state = Arc::new(AppState::default());
        let longer = |timeout_ms, retries| Timings {
            search: Timing {
                timeout_ms,
                retries,
            },
            ..Timings::default()
        };
        let (first, _) = state
            .connect(&endpoint(47_893), Timings::default())
            .await
            .unwrap();
        let (same, _) = state
            .connect(&endpoint(47_893), longer(None, Some(3)))
            .await
            .unwrap();
        assert!(Arc::ptr_eq(&first, &same), "only the retries changed");
        drop((first, same));
        let (again, _) = state
            .connect(&endpoint(47_893), longer(Some(5000), None))
            .await
            .unwrap();
        assert_eq!(again.timeout_ms(), 5000);
    }

    #[test]
    fn a_bbmd_forgets_bacnetio_after_a_long_sleep() {
        let opened = |seconds| Opened {
            clock: SystemTime::now() - Duration::from_secs(seconds),
            awake: Instant::now(),
        };
        assert!(opened(0).slept() < Duration::from_secs(1));
        assert!(opened(3600).slept() > connection::FOREIGN_DEVICE_TTL);
    }

    /// Devices found over one connection are not reachable over another of the same kind: another
    /// adapter, port or BBMD. A site's memory only needs a connection of its kind of link.
    #[tokio::test]
    async fn listed_devices_are_connected_only_over_the_connection_that_found_them() {
        let state = Arc::new(AppState::default());
        crate::locked(&state.devices).push(crate::scan::Device {
            instance: 18,
            address: Address::Ip("127.0.0.1:47808".parse().unwrap()),
            remote: None,
            answered_who_is: true,
            details: Default::default(),
            objects: Default::default(),
        });
        assert!(!state.site_connected().await, "no connection is open");
        state
            .connect(&endpoint(47_894), Timings::default())
            .await
            .unwrap();
        assert!(state.site_connected().await, "remembered, its kind of link");
        state.list_on_open_connection().await;
        assert!(state.site_connected().await);
        state
            .connect(&endpoint(47_895), Timings::default())
            .await
            .unwrap();
        assert!(!state.site_connected().await, "found over the other one");
        state.list_from_memory();
        assert!(state.site_connected().await);
    }
}
