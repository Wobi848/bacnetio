//! The client of a connection with bacnetio's own timer: it gives the requests to one device the
//! same names as the library's client, so every caller goes through the timer without knowing it;
//! everything else passes to the library's client unchanged. TimeSynchronization (`write.rs`,
//! setting the clock) goes without the timer: it is unconfirmed, nothing answers it, so there is
//! nothing to wait for. Before each request to a device the client makes sure the library still
//! knows where the device is (`known.rs`).

use std::future::Future;
use std::ops::{Deref, DerefMut};
use std::sync::Mutex;
use std::time::Duration;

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
    /// Where each device was last reached, for when the library's table loses it.
    known: Known,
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
            known: Known::default(),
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

    /// The device as the library's table holds it, put back there first if the table lost it since
    /// the client last saw it: the library forgets a device ten minutes after its last I-Am.
    pub async fn known_device(&self, device: u32) -> Option<DiscoveredDevice> {
        if let Some(found) = self.inner.get_device(device).await {
            self.known.note(found.clone());
            return Some(found);
        }
        let last = self.known.get(device)?;
        if let Err(reason) = known::restore(&self.inner, &last).await {
            eprintln!("Warning: device {device} is not known again: {reason}");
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

    /// Runs `request` with the values set for `device`, see [`ask_timed`], once the library's
    /// table knows where `device` is.
    async fn ask<R, F>(&self, device: u32, request: impl Fn() -> F) -> Result<R, Error>
    where
        F: Future<Output = Result<R, Error>>,
    {
        self.known_device(device).await;
        let timing = crate::locked(&self.timings).of(device);
        ask_timed(timing, request).await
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
        ask_timed(timing, request).await
    }
}

/// Runs `request` as the client does when nothing is set. With a timeout set, each attempt ends
/// after it, for the whole answer, and is asked again as often as the retries allow (the client's
/// one retry without them). With only retries set, the client keeps its own wait and retry for each
/// answer part, and the whole request is asked again that often after the client found no answer:
/// a long answer in many segments still comes through as before.
///
/// An attempt cut short is dropped, and with it the client's transaction (bacnet-client frees it on
/// drop), so nothing of it is sent again.
async fn ask_timed<R, F>(timing: Timing, request: impl Fn() -> F) -> Result<R, Error>
where
    F: Future<Output = Result<R, Error>>,
{
    let Some(timeout_ms) = timing.timeout_ms else {
        let mut retries = timing.retries.unwrap_or(0);
        loop {
            match request().await {
                Err(error) if is_timeout(&error) && retries > 0 => retries -= 1,
                result => return result,
            }
        }
    };
    let wait = Duration::from_millis(timeout_ms);
    let attempts = timing.retries.unwrap_or(u32::from(RETRIES)) + 1;
    for attempt in 1..=attempts {
        match tokio::time::timeout(wait, request()).await {
            // the client gave up first: it was built before this value was set
            Ok(Err(error)) if is_timeout(&error) && attempt < attempts => {}
            Ok(result) => return result,
            Err(_) => {}
        }
    }
    Err(no_answer())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    /// A request that takes `took` per attempt and answers from attempt `answering` on; the client's
    /// own wait is `client_wait`, after which it reports no answer.
    async fn attempt(
        asked: &AtomicU32,
        took: Duration,
        client_wait: Duration,
        answering: u32,
    ) -> Result<u32, Error> {
        let attempt = asked.fetch_add(1, Ordering::SeqCst) + 1;
        if attempt < answering || took > client_wait {
            tokio::time::sleep(client_wait).await;
            return Err(no_answer());
        }
        tokio::time::sleep(took).await;
        Ok(attempt)
    }

    fn timing(timeout_ms: Option<u64>, retries: Option<u32>) -> Timing {
        Timing {
            timeout_ms,
            retries,
        }
    }

    /// Retries alone keep the client's wait per answer part: an answer that takes longer than the
    /// client's 2 s in all, as a long one in segments does, still comes through.
    #[tokio::test(start_paused = true)]
    async fn retries_alone_do_not_cut_a_long_answer_short() {
        let asked = AtomicU32::new(0);
        let answer = ask_timed(timing(None, Some(2)), || {
            attempt(&asked, Duration::from_secs(5), Duration::from_secs(60), 1)
        })
        .await;
        assert_eq!(answer.unwrap(), 1);
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn retries_alone_ask_again_after_the_client_found_no_answer() {
        let asked = AtomicU32::new(0);
        let answer = ask_timed(timing(None, Some(2)), || {
            attempt(&asked, Duration::ZERO, Duration::from_secs(2), 3)
        })
        .await;
        assert_eq!(answer.unwrap(), 3);
        let asked = AtomicU32::new(0);
        let answer = ask_timed(timing(None, Some(1)), || {
            attempt(&asked, Duration::ZERO, Duration::from_secs(2), 3)
        })
        .await;
        assert!(is_timeout(&answer.unwrap_err()));
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }

    /// A timeout set ends each attempt for the whole answer, even while the client would wait on.
    #[tokio::test(start_paused = true)]
    async fn a_timeout_ends_each_attempt_and_the_retries_ask_again() {
        let asked = AtomicU32::new(0);
        let slow = || attempt(&asked, Duration::from_secs(5), Duration::from_secs(60), 1);
        let answer = ask_timed(timing(Some(1000), Some(2)), slow).await;
        assert!(is_timeout(&answer.unwrap_err()));
        assert_eq!(asked.load(Ordering::SeqCst), 3);
        let answer = ask_timed(timing(Some(8000), Some(0)), slow).await;
        assert!(answer.is_ok());
    }
}
