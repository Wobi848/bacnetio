//! The client of a connection with bacnetio's own timer: it gives the requests to one device the
//! same names as the library's client, so every caller goes through the timer without knowing it;
//! everything else passes to the library's client unchanged. TimeSynchronization (`write.rs`,
//! setting the clock) goes without the timer: it is unconfirmed, nothing answers it, so there is
//! nothing to wait for. Before each request to a device the client makes sure the library still
//! knows where the device is (`known.rs`). Each request goes into the activity
//! (`activity.rs`), the server's once it shares it ([`Client::record_into`]).

use std::collections::HashMap;
use std::future::Future;
use std::ops::{Deref, DerefMut};
use std::sync::{Arc, Mutex};

use bacnet_client::client::BACnetClient;
use bacnet_client::discovery::DiscoveredDevice;
use bacnet_client::log_reader::{LogCursor, LogPage};
use bacnet_services::alarm_event::{AcknowledgeAlarmRequest, GetEventInformationAck};
use bacnet_services::alarm_summary::GetAlarmSummaryAck;
use bacnet_services::file::{AtomicReadFileAck, FileAccessMethod};
use bacnet_services::read_property::ReadPropertyACK;
use bacnet_services::rpm::ReadPropertyMultipleACK;
use bacnet_transport::any::AnyTransport;
use bacnet_types::constructed::ReadAccessSpecification;
use bacnet_types::enums::{EnableDisable, PropertyIdentifier, ReinitializedState};
use bacnet_types::error::Error;
use bacnet_types::primitives::{Date, ObjectIdentifier, Time};

use super::known::{self, Known};
use super::timed::ask_timed;
use super::{Timing, Timings, Wait};
use crate::activity::{Activity, Asked};
use crate::failure::in_words;
use crate::present::object_text;
use crate::request_size::RequestSize;
use crate::windows_timer::TimerResolution;

/// The client of a connection, over any transport, so that a connection to an MS/TP trunk or a
/// BACnet/SC hub can take BACnet/IP's place (`docs/concept-mstp.md`).
pub struct Client {
    inner: BACnetClient<AnyTransport>,
    /// The link's wait when nothing is set.
    default: Wait,
    /// What the inner client was built with.
    timeout_ms: u64,
    timings: Mutex<Timings>,
    /// Where each device was last reached, for when the library's table loses it.
    known: Known,
    /// Where the requests are recorded: the client's own until the server shares its own, which
    /// outlives a connection.
    activity: Mutex<Arc<Activity>>,
    /// Objects per ReadPropertyMultiple that got an answer from each device after larger requests
    /// got none, for the next reading of the device not to wait for those timeouts again.
    request_sizes: Mutex<HashMap<u32, RequestSize>>,
    /// The fine system timer an MS/TP trunk needs (`windows_timer.rs`). Declared after `inner`, so
    /// it ends only once the transport, and with it the MAC loop, has gone, however long a scan
    /// still holds the client after its connection closed.
    #[allow(dead_code, reason = "held only to be dropped")]
    timer_resolution: Option<TimerResolution>,
}

impl Deref for Client {
    type Target = BACnetClient<AnyTransport>;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl DerefMut for Client {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl Client {
    /// `inner` must have been built with `timings.client_timeout_ms(default.timeout_ms)` and
    /// `default.retries`.
    pub fn new(inner: BACnetClient<AnyTransport>, default: Wait, timings: Timings) -> Self {
        Client {
            inner,
            default,
            timeout_ms: timings.client_timeout_ms(default.timeout_ms),
            timings: Mutex::new(timings),
            known: Known::default(),
            activity: Mutex::default(),
            request_sizes: Mutex::default(),
            timer_resolution: None,
        }
    }

    /// Holds `timer_resolution` for as long as the client lives.
    pub fn holding(self, timer_resolution: TimerResolution) -> Self {
        Client {
            timer_resolution: Some(timer_resolution),
            ..self
        }
    }

    /// What is learned of how many objects `device` answers per ReadPropertyMultiple.
    pub(crate) fn request_size(&self, device: u32) -> RequestSize {
        crate::locked(&self.request_sizes)
            .get(&device)
            .cloned()
            .unwrap_or_default()
    }

    pub(crate) fn remember_request_size(&self, device: u32, size: RequestSize) {
        crate::locked(&self.request_sizes).insert(device, size);
    }

    /// The inner client's wait per answer part, and its retries.
    fn client_wait(&self) -> Wait {
        Wait {
            timeout_ms: self.timeout_ms,
            ..self.default
        }
    }

    /// How often a request to `device` is sent before it counts as unanswered.
    pub fn tries(&self, device: u32) -> u32 {
        let timing = crate::locked(&self.timings).of(device);
        timing.patience(self.client_wait()).retries + 1
    }

    /// Records the requests from now on in `activity`.
    pub fn record_into(&self, activity: Arc<Activity>) {
        *crate::locked(&self.activity) = activity;
    }

    pub fn activity(&self) -> Arc<Activity> {
        Arc::clone(&crate::locked(&self.activity))
    }

    /// How long the inner client waits per answer part.
    pub fn timeout_ms(&self) -> u64 {
        self.timeout_ms
    }

    pub fn default_timeout_ms(&self) -> u64 {
        self.default.timeout_ms
    }

    pub fn timings(&self) -> Timings {
        crate::locked(&self.timings).clone()
    }

    /// Takes new values; a timeout longer than [`Client::timeout_ms`] is cut short by the inner
    /// client until the connection is opened again.
    pub fn set_timings(&self, timings: Timings) {
        *crate::locked(&self.timings) = timings;
    }

    /// The device as the library's table holds it, put back there first if the table lost it since
    /// the client last saw it: the library forgets a device ten minutes after its last I-Am.
    pub async fn known_device(&self, device: u32) -> Option<DiscoveredDevice> {
        if let Some(found) = self.inner.get_device(device).await {
            if let Some(anew) = self.known.found_anew_over(&found) {
                // the library still holds the older finding of the device
                if let Err(reason) = self.restore(&anew).await {
                    crate::messages::notice!(
                        "Warning: device {device} is still asked at its former place: {reason}"
                    );
                    return Some(found);
                }
                return Some(anew);
            }
            self.known.note(found.clone());
            return Some(found);
        }
        let last = self.known.get(device)?;
        if let Err(reason) = known::restore(&self.inner, &last).await {
            crate::messages::notice!("Warning: device {device} is not known again: {reason}");
        }
        self.inner.get_device(device).await
    }

    /// Puts `device` into the library's table as it was last known, with the limits it announced
    /// where the library takes them.
    pub async fn restore(&self, device: &DiscoveredDevice) -> Result<(), Error> {
        self.known.note(device.clone());
        known::restore(&self.inner, device).await
    }

    /// Every device this client reached or heard, for a new connection to the same network to know
    /// them too ([`Client::take_over`]).
    pub async fn known_devices(&self) -> Vec<DiscoveredDevice> {
        for device in self.inner.discovered_devices().await {
            self.known.note(device);
        }
        self.known.all()
    }

    /// Knows `devices` from the connection this one replaces; they go into the library's table at
    /// the first request to each.
    pub fn take_over(&self, devices: Vec<DiscoveredDevice>) {
        for device in devices {
            self.known.note(device);
        }
    }

    /// Knows where `devices` are from the search or the site. They go into the library's table at
    /// the first request to each, so a device the table never held or lost is asked at that
    /// address, not by a Who-Is that a router may not pass on (field test 15 December). A device
    /// the list found anew wins over the row the client noted earlier, see [`Known::note_listed`].
    pub fn know_listed(&self, devices: Vec<DiscoveredDevice>) {
        self.known.note_listed(devices);
    }

    /// Runs `request` with the values set for `device`, see [`ask_timed`], once the library's
    /// table knows where `device` is.
    async fn ask<R, F>(
        &self,
        device: u32,
        asked: Asked,
        request: impl Fn() -> F,
    ) -> Result<R, Error>
    where
        F: Future<Output = Result<R, Error>>,
    {
        self.known_device(device).await;
        let timing = crate::locked(&self.timings).of(device);
        self.recorded(Some(device), asked, timing, request).await
    }

    /// As [`Client::ask`] with only the values of the search, for a device not known by itself.
    async fn ask_search<R, F>(&self, asked: Asked, request: impl Fn() -> F) -> Result<R, Error>
    where
        F: Future<Output = Result<R, Error>>,
    {
        let timing = crate::locked(&self.timings).search;
        self.recorded(None, asked, timing, request).await
    }

    /// Runs `request` timed and records it in the activity, as stopped when it is dropped first.
    async fn recorded<R, F>(
        &self,
        device: Option<u32>,
        asked: Asked,
        timing: Timing,
        request: impl Fn() -> F,
    ) -> Result<R, Error>
    where
        F: Future<Output = Result<R, Error>>,
    {
        let activity = self.activity();
        let id = activity.asking(device, asked, timing.patience(self.client_wait()));
        let mut open = Open {
            activity: &activity,
            id: Some(id),
        };
        let result = ask_timed(
            timing,
            self.default.retries,
            &|| activity.asked_again(id),
            request,
        )
        .await;
        open.id = None;
        activity.ended(id, result.as_ref().err());
        result
    }

    /// The device known at `mac`, to find its values for a request by address; none when several
    /// share it behind a router.
    async fn device_at(&self, mac: &[u8]) -> Option<u32> {
        let devices = self.inner.discovered_devices().await;
        let mut at = devices
            .iter()
            .filter(|device| device.mac_address.as_slice() == mac);
        match (at.next(), at.next()) {
            (Some(device), None) => Some(device.object_identifier.instance_number()),
            _ => None,
        }
    }

    pub async fn read_property_from_device(
        &self,
        device: u32,
        object: ObjectIdentifier,
        property: PropertyIdentifier,
        array_index: Option<u32>,
    ) -> Result<ReadPropertyACK, Error> {
        let asked = Asked::property("ReadProperty", object, property, array_index);
        self.ask(device, asked, || {
            self.inner
                .read_property_from_device(device, object, property, array_index)
        })
        .await
    }

    pub async fn read_property_multiple_from_device(
        &self,
        device: u32,
        specs: Vec<ReadAccessSpecification>,
    ) -> Result<ReadPropertyMultipleACK, Error> {
        self.ask(device, Asked::properties(&specs), || {
            self.inner
                .read_property_multiple_from_device(device, specs.clone())
        })
        .await
    }

    pub async fn write_property_to_device(
        &self,
        device: u32,
        object: ObjectIdentifier,
        property: PropertyIdentifier,
        array_index: Option<u32>,
        value: Vec<u8>,
        priority: Option<u8>,
    ) -> Result<(), Error> {
        let mut asked = Asked::property("WriteProperty", object, property, array_index);
        if let Some(priority) = priority {
            asked.what.push_str(&format!(" @{priority}"));
        }
        self.ask(device, asked, || {
            self.inner.write_property_to_device(
                device,
                object,
                property,
                array_index,
                value.clone(),
                priority,
            )
        })
        .await
    }

    pub async fn reinitialize_device_from_device(
        &self,
        device: u32,
        state: ReinitializedState,
        password: Option<String>,
    ) -> Result<(), Error> {
        let asked = Asked::new("ReinitializeDevice", in_words(state.name(), state.to_raw()));
        self.ask(device, asked, || {
            self.inner
                .reinitialize_device_from_device(device, state, password.clone())
        })
        .await
    }

    pub async fn device_communication_control_from_device(
        &self,
        device: u32,
        state: EnableDisable,
        minutes: Option<u16>,
        password: Option<String>,
    ) -> Result<(), Error> {
        let mut what = in_words(state.name(), state.to_raw());
        if let Some(minutes) = minutes {
            what.push_str(&format!(", {minutes} minutes"));
        }
        let asked = Asked::new("DeviceCommunicationControl", what);
        self.ask(device, asked, || {
            self.inner.device_communication_control_from_device(
                device,
                state,
                minutes,
                password.clone(),
            )
        })
        .await
    }

    pub async fn acknowledge_alarm_request_from_device(
        &self,
        device: u32,
        request: &AcknowledgeAlarmRequest,
    ) -> Result<(), Error> {
        let asked = Asked::new(
            "AcknowledgeAlarm",
            object_text(request.event_object_identifier),
        );
        self.ask(device, asked, || {
            self.inner
                .acknowledge_alarm_request_from_device(device, request)
        })
        .await
    }

    pub async fn subscribe_cov_to_device(
        &self,
        device: u32,
        process: u32,
        object: ObjectIdentifier,
        confirmed: bool,
        lifetime: Option<u32>,
    ) -> Result<(), Error> {
        let asked = Asked::new("SubscribeCOV", object_text(object));
        self.ask(device, asked, || {
            self.inner
                .subscribe_cov_to_device(device, process, object, confirmed, lifetime)
        })
        .await
    }

    pub async fn time_synchronization_from_device(
        &self,
        device: u32,
        date: Date,
        time: Time,
    ) -> Result<(), Error> {
        self.known_device(device).await;
        self.inner
            .time_synchronization_from_device(device, date, time)
            .await
    }

    pub async fn get_alarm_summary_from_device(
        &self,
        device: u32,
    ) -> Result<GetAlarmSummaryAck, Error> {
        let asked = Asked::new("GetAlarmSummary", "");
        self.ask(device, asked, || {
            self.inner.get_alarm_summary_from_device(device)
        })
        .await
    }

    pub async fn get_event_information_from_device(
        &self,
        device: u32,
        after: Option<ObjectIdentifier>,
    ) -> Result<GetEventInformationAck, Error> {
        let what = after.map(|after| format!("after {}", object_text(after)));
        let asked = Asked::new("GetEventInformation", what.unwrap_or_default());
        self.ask(device, asked, || {
            self.inner.get_event_information_from_device(device, after)
        })
        .await
    }

    pub async fn read_log_page(
        &self,
        mac: &[u8],
        log: ObjectIdentifier,
        cursor: LogCursor,
        page_size: u16,
    ) -> Result<LogPage, Error> {
        let request = || self.inner.read_log_page(mac, log, cursor, page_size);
        let asked = Asked::new(
            "ReadRange",
            format!("{}, {page_size} records", object_text(log)),
        );
        match self.device_at(mac).await {
            Some(device) => self.ask(device, asked, request).await,
            None => self.ask_search(asked, request).await,
        }
    }

    pub async fn atomic_read_file_decoded(
        &self,
        mac: &[u8],
        file: ObjectIdentifier,
        access: FileAccessMethod,
    ) -> Result<AtomicReadFileAck, Error> {
        let request = || {
            self.inner
                .atomic_read_file_decoded(mac, file, access.clone())
        };
        let asked = Asked::new("AtomicReadFile", object_text(file));
        match self.device_at(mac).await {
            Some(device) => self.ask(device, asked, request).await,
            None => self.ask_search(asked, request).await,
        }
    }
}

/// A request recorded as open; marked stopped in the activity when dropped before it ended.
struct Open<'a> {
    activity: &'a Activity,
    id: Option<u64>,
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        if let Some(id) = self.id {
            self.activity.stopped(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::connection::{self, Endpoint};

    static ENDED: AtomicUsize = AtomicUsize::new(0);

    /// The timer resolution an MS/TP client holds ends with the client, not before and not never.
    #[tokio::test]
    async fn the_timer_resolution_ends_with_the_client() {
        let endpoint = Endpoint {
            interface: Ipv4Addr::LOCALHOST,
            broadcast: Ipv4Addr::LOCALHOST,
            port: 48_980,
            bbmd: None,
        };
        let connection = connection::open(&endpoint, Timings::default())
            .await
            .unwrap();
        let mut client = Arc::into_inner(connection.client).unwrap();
        let guard = TimerResolution::raised(
            || true,
            || {
                ENDED.fetch_add(1, Ordering::SeqCst);
            },
        );
        client = client.holding(guard);
        assert_eq!(ENDED.load(Ordering::SeqCst), 0);
        client.stop().await.unwrap();
        drop(client);
        assert_eq!(ENDED.load(Ordering::SeqCst), 1);
    }
}
