//! The client of a connection with bacnetio's own timer: it gives the requests to one device the
//! same names as the library's client, so every caller goes through the timer without knowing it;
//! everything else passes to the library's client unchanged.

use std::future::Future;
use std::ops::{Deref, DerefMut};
use std::sync::Mutex;
use std::time::Duration;

use bacnet_client::client::BACnetClient;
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
use bacnet_types::primitives::ObjectIdentifier;

use super::{RETRIES, Timing, Timings, is_timeout, no_answer};

/// The client of a connection, over any transport, so that a connection to an MS/TP trunk or a
/// BACnet/SC hub can take BACnet/IP's place (`docs/concept-mstp.md`).
pub struct Client {
    inner: BACnetClient<AnyTransport>,
    /// The link's wait when nothing is set.
    default_timeout_ms: u64,
    /// What the inner client was built with.
    timeout_ms: u64,
    timings: Mutex<Timings>,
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
    /// `inner` must have been built with `timings.client_timeout_ms(default_timeout_ms)` and
    /// [`RETRIES`].
    pub fn new(
        inner: BACnetClient<AnyTransport>,
        default_timeout_ms: u64,
        timings: Timings,
    ) -> Self {
        Client {
            inner,
            default_timeout_ms,
            timeout_ms: timings.client_timeout_ms(default_timeout_ms),
            timings: Mutex::new(timings),
        }
    }

    /// How long the inner client waits per answer part.
    pub fn timeout_ms(&self) -> u64 {
        self.timeout_ms
    }

    pub fn default_timeout_ms(&self) -> u64 {
        self.default_timeout_ms
    }

    pub fn timings(&self) -> Timings {
        crate::locked(&self.timings).clone()
    }

    /// Takes new values; a timeout longer than [`Client::timeout_ms`] is cut short by the inner
    /// client until the connection is opened again.
    pub fn set_timings(&self, timings: Timings) {
        *crate::locked(&self.timings) = timings;
    }

    /// Runs `request` as the client does without a value set for `device`; with one, each attempt
    /// within its timeout, as often as its retries allow.
    async fn ask<R, F>(&self, device: u32, request: impl Fn() -> F) -> Result<R, Error>
    where
        F: Future<Output = Result<R, Error>>,
    {
        let timing = crate::locked(&self.timings).of(device);
        self.ask_with(timing, request).await
    }

    async fn ask_with<R, F>(&self, timing: Timing, request: impl Fn() -> F) -> Result<R, Error>
    where
        F: Future<Output = Result<R, Error>>,
    {
        if !timing.is_set() {
            return request().await;
        }
        let wait = Duration::from_millis(timing.timeout_ms.unwrap_or(self.default_timeout_ms));
        let attempts = timing.retries.unwrap_or(u32::from(RETRIES)) + 1;
        for attempt in 1..=attempts {
            match tokio::time::timeout(wait, request()).await {
                // the inner client gave up first: it was built before this value was set
                Ok(Err(error)) if is_timeout(&error) && attempt < attempts => {}
                Ok(result) => return result,
                Err(_) => {}
            }
        }
        Err(no_answer())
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
        self.ask(device, || {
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
        self.ask(device, || {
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
        self.ask(device, || {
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
        self.ask(device, || {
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
        self.ask(device, || {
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
        self.ask(device, || {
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
        self.ask(device, || {
            self.inner
                .subscribe_cov_to_device(device, process, object, confirmed, lifetime)
        })
        .await
    }

    pub async fn get_alarm_summary_from_device(
        &self,
        device: u32,
    ) -> Result<GetAlarmSummaryAck, Error> {
        self.ask(device, || self.inner.get_alarm_summary_from_device(device))
            .await
    }

    pub async fn get_event_information_from_device(
        &self,
        device: u32,
        after: Option<ObjectIdentifier>,
    ) -> Result<GetEventInformationAck, Error> {
        self.ask(device, || {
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
        match self.device_at(mac).await {
            Some(device) => self.ask(device, request).await,
            None => self.ask_search(request).await,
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
        match self.device_at(mac).await {
            Some(device) => self.ask(device, request).await,
            None => self.ask_search(request).await,
        }
    }

    /// As [`Client::ask`] with only the values of the search, for a device not known by itself.
    async fn ask_search<R, F>(&self, request: impl Fn() -> F) -> Result<R, Error>
    where
        F: Future<Output = Result<R, Error>>,
    {
        let timing = crate::locked(&self.timings).search;
        self.ask_with(timing, request).await
    }
}
