//! Simulated devices and a client, talking over real UDP on the loopback interface.
//!
//! A Who-Is goes to the client's own port, so devices on other ports never hear it: like a
//! firewall that drops broadcast answers, only asking directly finds them.
//!
//! Ports of tests stay below 49152: from there on Windows hands them out itself and refuses some
//! (error 10013), so a test would fail now and then.

// each test file uses only some of these helpers
#![allow(dead_code)]

// only in tests: it starts the test build of bacnetio, which an example such as simulated_site
// (that takes these helpers too) does not have
#[cfg(test)]
pub mod pty_trunk;
pub mod routed_station;

use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode};
use bacnet_objects::device_identity::{DeviceIdentity, build_database_with_extra};
use bacnet_objects::traits::BACnetObject;
use bacnet_server::server::BACnetServer;
use bacnet_transport::bbmd::ForeignDevicePolicy;
use bacnet_transport::bip::{BbmdOptions, BipMode, BipTransport};
use bacnet_types::enums::Segmentation;
use bacnetio::connection::{self, Connection, Endpoint};
use bacnetio::server::{self, AppState};
use bacnetio::waiting::{Timing, Timings};
use serde_json::Value;
use tower::ServiceExt;

pub const LOOPBACK: Ipv4Addr = Ipv4Addr::LOCALHOST;
const LOOPBACK_BROADCAST: Ipv4Addr = Ipv4Addr::new(127, 255, 255, 255);

pub async fn simulated_device(
    instance: u32,
    name: &str,
    port: u16,
    segmentation: Segmentation,
    objects: Vec<Box<dyn BACnetObject>>,
) -> BACnetServer<BipTransport> {
    const ETHERNET_APDU: u16 = 1476;
    simulated_device_taking(instance, name, port, segmentation, ETHERNET_APDU, objects).await
}

/// A device that takes and sends at most `max_apdu` octets in one piece.
pub async fn simulated_device_taking(
    instance: u32,
    name: &str,
    port: u16,
    segmentation: Segmentation,
    max_apdu: u16,
    objects: Vec<Box<dyn BACnetObject>>,
) -> BACnetServer<BipTransport> {
    let identity = DeviceIdentity::new(instance, 42)
        .unwrap()
        .with_max_apdu(max_apdu)
        .unwrap()
        .with_name(name)
        .with_segmentation(segmentation);
    let database = build_database_with_extra(&identity, objects).unwrap();
    BACnetServer::bip_builder()
        .interface(LOOPBACK)
        .port(port)
        .broadcast_address(LOOPBACK_BROADCAST)
        .device(identity)
        .database(database)
        .build()
        .await
        .unwrap()
}

/// A device that is also a BBMD, accepting foreign devices or not.
pub async fn simulated_bbmd(
    instance: u32,
    port: u16,
    accepts_foreign_devices: bool,
) -> BACnetServer<BipTransport> {
    let identity = DeviceIdentity::new(instance, 42).unwrap().with_name("BBMD");
    let database = build_database_with_extra(&identity, Vec::new()).unwrap();
    let options = BbmdOptions {
        foreign_device_policy: accepts_foreign_devices.then(ForeignDevicePolicy::default),
        ..BbmdOptions::default()
    };
    BACnetServer::bip_builder()
        .interface(LOOPBACK)
        .port(port)
        .broadcast_address(LOOPBACK_BROADCAST)
        .mode(BipMode::Bbmd(options))
        .device(identity)
        .database(database)
        .build()
        .await
        .unwrap()
}

pub async fn connect(port: u16) -> Connection {
    connect_via(port, None).await.unwrap()
}

pub async fn connect_via(port: u16, bbmd: Option<SocketAddrV4>) -> anyhow::Result<Connection> {
    open(port, bbmd, Timings::default()).await
}

/// A client that waits for answers as `timings` say.
pub async fn connect_waiting(port: u16, timings: Timings) -> Connection {
    open(port, None, timings).await.unwrap()
}

async fn open(
    port: u16,
    bbmd: Option<SocketAddrV4>,
    timings: Timings,
) -> anyhow::Result<Connection> {
    let endpoint = Endpoint {
        interface: LOOPBACK,
        broadcast: LOOPBACK_BROADCAST,
        port,
        bbmd,
    };
    connection::open(&endpoint, timings).await
}

/// A client that gives up on `device` after half a second without asking again, so a broken link
/// fails fast; it reaches the device at the port `link`.
pub async fn impatient(port: u16, device: u32, link: u16) -> Connection {
    let mut timings = Timings::default();
    timings.devices.insert(
        device,
        Timing {
            timeout_ms: Some(500),
            retries: Some(0),
        },
    );
    let connection = connect_waiting(port, timings).await;
    connection
        .client
        .add_device(device, &bacnetio::address::Address::Ip(at(link)).mac())
        .await
        .unwrap();
    connection
}

pub fn at(port: u16) -> SocketAddrV4 {
    SocketAddrV4::new(LOOPBACK, port)
}

/// A slow link in front of the device on `device_port`, such as a busy MS/TP trunk behind a
/// router: requests to `port` reach the device at once, its answers come back after `delay`.
pub async fn slow_link(port: u16, device_port: u16, delay: std::time::Duration) {
    relay(port, device_port, delay, passes(), passes()).await;
}

/// A link in front of the device on `device_port` that loses the first `lost` requests sent to
/// `port`; how many requests came, lost or passed on.
pub async fn lossy_link(
    port: u16,
    device_port: u16,
    lost: usize,
) -> Arc<std::sync::atomic::AtomicUsize> {
    relay(
        port,
        device_port,
        std::time::Duration::ZERO,
        Box::new(move |number, _| number < lost),
        passes(),
    )
    .await
}

/// A link in front of the device on `device_port` that loses every request sent to `port` while
/// the switch it gives is on, as a trunk where the device stops answering part way; and how many
/// requests came.
pub async fn breaking_link(
    port: u16,
    device_port: u16,
) -> (Arc<std::sync::atomic::AtomicUsize>, Arc<AtomicBool>) {
    let cut = Arc::new(AtomicBool::new(false));
    let requests = relay(
        port,
        device_port,
        std::time::Duration::ZERO,
        cutting(&cut),
        passes(),
    )
    .await;
    (requests, cut)
}

/// A slow link that also breaks while the switch it gives is on: a trunk at 9600 baud whose
/// device stops answering part way.
pub async fn slow_breaking_link(
    port: u16,
    device_port: u16,
    delay: std::time::Duration,
) -> (Arc<std::sync::atomic::AtomicUsize>, Arc<AtomicBool>) {
    let cut = Arc::new(AtomicBool::new(false));
    let requests = relay(port, device_port, delay, cutting(&cut), passes()).await;
    (requests, cut)
}

/// Whether a link loses a packet: given the number of the request (from 0) and the packet.
pub type Losing = Box<dyn Fn(usize, &[u8]) -> bool + Send + Sync>;

/// A link in front of the device on `device_port` that loses the requests and the answers the
/// two tests pick, as a device that never answers some requests; how many requests came.
pub async fn picky_link(
    port: u16,
    device_port: u16,
    lose_request: Losing,
    lose_answer: Losing,
) -> Arc<std::sync::atomic::AtomicUsize> {
    relay(
        port,
        device_port,
        std::time::Duration::ZERO,
        lose_request,
        lose_answer,
    )
    .await
}

fn passes() -> Losing {
    Box::new(|_, _| false)
}

fn cutting(cut: &Arc<AtomicBool>) -> Losing {
    let cut = Arc::clone(cut);
    Box::new(move |_, _| cut.load(std::sync::atomic::Ordering::SeqCst))
}

async fn relay(
    port: u16,
    device_port: u16,
    delay: std::time::Duration,
    lose_request: Losing,
    lose_answer: Losing,
) -> Arc<std::sync::atomic::AtomicUsize> {
    let socket = tokio::net::UdpSocket::bind(at(port)).await.unwrap();
    let device = std::net::SocketAddr::V4(at(device_port));
    relay_on(socket, device, delay, None, lose_request, lose_answer)
}

/// A trunk several devices hang on: one answer leaves it at a time, each `delay` after the one
/// before, as on MS/TP at 9600 baud where the token passes to one station after the other.
#[derive(Clone)]
pub struct Trunk {
    free_at: Arc<std::sync::Mutex<tokio::time::Instant>>,
}

impl Default for Trunk {
    fn default() -> Self {
        Self {
            free_at: Arc::new(std::sync::Mutex::new(tokio::time::Instant::now())),
        }
    }
}

impl Trunk {
    /// How long an answer that arrives now waits until it has crossed the trunk.
    fn crossing(&self, delay: Duration) -> Duration {
        let now = tokio::time::Instant::now();
        let mut free_at = self.free_at.lock().unwrap();
        let leaves = (*free_at).max(now) + delay;
        *free_at = leaves;
        leaves - now
    }
}

/// The relay on a socket already bound, in front of the device at `device`: requests the client
/// sends it reach the device unless `lose_request` says no, answers come back after `delay`, one
/// at a time when a `trunk` is given.
fn relay_on(
    socket: tokio::net::UdpSocket,
    device: std::net::SocketAddr,
    delay: std::time::Duration,
    trunk: Option<Trunk>,
    lose_request: Losing,
    lose_answer: Losing,
) -> Arc<std::sync::atomic::AtomicUsize> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let socket = Arc::new(socket);
    let requests = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&requests);
    tokio::spawn(async move {
        let mut asking = None;
        let mut buffer = [0u8; 2048];
        loop {
            let Ok((length, from)) = socket.recv_from(&mut buffer).await else {
                return;
            };
            let packet = buffer[..length].to_vec();
            if from != device {
                asking = Some(from);
                if !lose_request(counted.fetch_add(1, Ordering::SeqCst), &packet) {
                    let _ = socket.send_to(&packet, device).await;
                }
                continue;
            }
            let Some(client) = asking else { continue };
            if lose_answer(0, &packet) {
                continue;
            }
            let wait = trunk.as_ref().map_or(delay, |trunk| trunk.crossing(delay));
            let socket = Arc::clone(&socket);
            tokio::spawn(async move {
                tokio::time::sleep(wait).await;
                let _ = socket.send_to(&packet, client).await;
            });
        }
    });
    requests
}

/// A device behind [`simulated_router`]: its network, its station there and its device ID.
#[derive(Clone, Copy)]
pub struct Behind {
    pub network: u16,
    pub station: u8,
    pub instance: u32,
}

/// What the devices behind a router do with a confirmed request: refuse it, or answer it.
#[derive(Clone, Copy, PartialEq)]
enum Answering {
    Refuses,
    /// ReadProperty gives a text naming the router and the station, the object list the device
    /// object alone, WriteProperty is acknowledged; everything else is refused.
    Answers,
}

/// A BACnet router on loopback, made by hand, that is a BBMD too: a client registered at it as a
/// foreign device has its broadcasts reach it, as they would reach a router on its subnet. The
/// devices behind it answer Who-Is for their network, or for every network, through it, and refuse
/// every request with a Reject, so their details fail at once. It answers
/// Who-Is-Router-To-Network with the networks it reaches.
pub struct SimulatedRouter {
    task: tokio::task::JoinHandle<()>,
    behind: std::sync::Arc<std::sync::Mutex<Vec<Behind>>>,
    asked: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    silent_to_who_is: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl SimulatedRouter {
    /// The station of each confirmed request it was given for a device behind it, in order.
    pub fn asked(&self) -> Vec<u8> {
        self.asked.lock().unwrap().clone()
    }

    /// Other devices behind it from now on, as when a station was readdressed.
    pub fn set_behind(&self, behind: Vec<Behind>) {
        *self.behind.lock().unwrap() = behind;
    }

    /// Passes no Who-Is on from now on, as the router of the field test of 15 December: the
    /// devices behind it still answer requests.
    pub fn stop_passing_who_is(&self) {
        self.silent_to_who_is
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

impl Drop for SimulatedRouter {
    fn drop(&mut self) {
        self.task.abort();
    }
}

const BVLC_RESULT: u8 = 0x00;
const BVLC_FORWARDED: u8 = 0x04;
const BVLC_REGISTER_FOREIGN_DEVICE: u8 = 0x05;
const BVLC_DISTRIBUTE_BROADCAST: u8 = 0x09;
const BVLC_UNICAST: u8 = 0x0A;
const GLOBAL_NETWORK: u16 = 0xFFFF;

pub async fn simulated_router(port: u16, behind: Vec<Behind>) -> SimulatedRouter {
    start_router(LOOPBACK, port, behind, Answering::Refuses, Vec::new(), None).await
}

/// A router whose devices answer reads and writes, see [`Answering::Answers`]. A broadcast it gets
/// as the client's BBMD also goes to the routers on `neighbours`, as to the others on its subnet.
pub async fn answering_router(
    port: u16,
    behind: Vec<Behind>,
    neighbours: Vec<u16>,
) -> SimulatedRouter {
    let neighbours = neighbours.into_iter().map(at).collect();
    start_router(LOOPBACK, port, behind, Answering::Answers, neighbours, None).await
}

/// A router whose devices answer reads and writes, bound to its own `interface` address like the
/// simulated devices of `examples/`, so several routers share one port. A broadcast it gets as a
/// BBMD also goes to the `neighbours`.
pub async fn answering_router_on(
    interface: Ipv4Addr,
    port: u16,
    behind: Vec<Behind>,
    neighbours: Vec<SocketAddrV4>,
) -> SimulatedRouter {
    start_router(
        interface,
        port,
        behind,
        Answering::Answers,
        neighbours,
        None,
    )
    .await
}

/// A router like [`answering_router_on`] whose devices behind it are the `stations`: they answer
/// every confirmed request the way a device of the BACnet library does, and each is as slow and
/// as lossy as its station says. The devices behind it that are not stations are as before. Who-Is
/// for the stations is answered from `behind`, so it lists them too.
pub async fn routing_router_on(
    interface: Ipv4Addr,
    port: u16,
    behind: Vec<Behind>,
    neighbours: Vec<SocketAddrV4>,
    stations: routed_station::Stations,
) -> SimulatedRouter {
    let stations = Some(Arc::new(stations));
    start_router(
        interface,
        port,
        behind,
        Answering::Answers,
        neighbours,
        stations,
    )
    .await
}

/// The name a device behind an [`answering_router`] on `port` gives.
pub fn name_behind(port: u16, station: u8) -> String {
    format!("Station {station} behind {port}")
}

async fn start_router(
    interface: Ipv4Addr,
    port: u16,
    behind: Vec<Behind>,
    answering: Answering,
    neighbours: Vec<SocketAddrV4>,
    stations: Option<Arc<routed_station::Stations>>,
) -> SimulatedRouter {
    let socket = tokio::net::UdpSocket::bind(SocketAddrV4::new(interface, port))
        .await
        .unwrap();
    let behind = std::sync::Arc::new(std::sync::Mutex::new(behind));
    let asked: std::sync::Arc<std::sync::Mutex<Vec<u8>>> = std::sync::Arc::default();
    let silent_to_who_is: std::sync::Arc<std::sync::atomic::AtomicBool> = std::sync::Arc::default();
    let (shared, logged, silent) = (
        std::sync::Arc::clone(&behind),
        std::sync::Arc::clone(&asked),
        std::sync::Arc::clone(&silent_to_who_is),
    );
    let task = tokio::spawn(async move {
        let mut packet = [0u8; 1500];
        loop {
            let Ok((length, from)) = socket.recv_from(&mut packet).await else {
                return;
            };
            if let Some(station) = confirmed_to(&packet[..length]) {
                logged.lock().unwrap().push(station);
            }
            let received = &packet[..length];
            if let Some(sends) = stations
                .as_ref()
                .and_then(|stations| stations.pass_on(received, from))
            {
                for (packet, to) in sends {
                    let _ = socket.send_to(&packet, to).await;
                }
                continue;
            }
            if received.get(1) == Some(&BVLC_DISTRIBUTE_BROADCAST) {
                for neighbour in &neighbours {
                    let _ = socket
                        .send_to(&forwarded(from, &received[4..]), *neighbour)
                        .await;
                }
            }
            let router = Router {
                port,
                passes_who_is: !silent.load(std::sync::atomic::Ordering::Relaxed),
                answering,
            };
            let answers = router_answers(received, &shared.lock().unwrap(), &router);
            // a forwarded broadcast is answered to whoever sent it
            let to = forwarded_origin(received).unwrap_or(from);
            for answer in answers {
                // a lost answer is what the test then finds missing
                let _ = socket.send_to(&answer, to).await;
            }
        }
    });
    SimulatedRouter {
        task,
        behind,
        asked,
        silent_to_who_is,
    }
}

/// I-Am-Router-To-Network (Clause 6.4.2) for `networks`, as a BACnet/IP unicast.
pub fn i_am_router(networks: &[u16]) -> Vec<u8> {
    let mut npdu = vec![0x01, 0x80, 0x01];
    for network in networks {
        npdu.extend(network.to_be_bytes());
    }
    bvlc_unicast(npdu)
}

fn bvlc_unicast(npdu: Vec<u8>) -> Vec<u8> {
    let length = u16::try_from(4 + npdu.len()).unwrap();
    let mut packet = vec![0x81, BVLC_UNICAST];
    packet.extend(length.to_be_bytes());
    packet.extend(npdu);
    packet
}

/// A broadcast as a BBMD passes it on: Forwarded-NPDU naming who sent it.
fn forwarded(origin: std::net::SocketAddr, npdu: &[u8]) -> Vec<u8> {
    let std::net::SocketAddr::V4(origin) = origin else {
        return Vec::new();
    };
    let length = u16::try_from(10 + npdu.len()).unwrap();
    let mut packet = vec![0x81, BVLC_FORWARDED];
    packet.extend(length.to_be_bytes());
    packet.extend(origin.ip().octets());
    packet.extend(origin.port().to_be_bytes());
    packet.extend(npdu);
    packet
}

fn forwarded_origin(packet: &[u8]) -> Option<std::net::SocketAddr> {
    let &[0x81, BVLC_FORWARDED, _, _, a, b, c, d, high, low, ..] = packet else {
        return None;
    };
    Some(SocketAddrV4::new(Ipv4Addr::new(a, b, c, d), u16::from_be_bytes([high, low])).into())
}

/// The BVLC function of a packet and the NPDU it carries.
fn bvlc_npdu(packet: &[u8]) -> Option<(u8, &[u8])> {
    let (&[0x81, function, _, _], rest) = packet.split_at(4.min(packet.len())) else {
        return None;
    };
    let npdu = match function {
        BVLC_FORWARDED => rest.get(6..).unwrap_or_default(),
        _ => rest,
    };
    Some((function, npdu))
}

/// The station a confirmed request to a device behind the router is for.
fn confirmed_to(packet: &[u8]) -> Option<u8> {
    let (_, npdu) = bvlc_npdu(packet)?;
    let (destination, network_message, apdu) = split_npdu(npdu)?;
    let (_, station) = destination?;
    let confirmed = !network_message && apdu.first().is_some_and(|first| first >> 4 == 0);
    confirmed.then(|| station.first().copied()).flatten()
}

/// What of a router decides its answers.
struct Router {
    port: u16,
    passes_who_is: bool,
    answering: Answering,
}

/// What the router sends back to one packet; nothing to a Who-Is unless it passes them on.
fn router_answers(packet: &[u8], behind: &[Behind], router: &Router) -> Vec<Vec<u8>> {
    let Some((function, npdu)) = bvlc_npdu(packet) else {
        return Vec::new();
    };
    // any registration is accepted
    if function == BVLC_REGISTER_FOREIGN_DEVICE {
        return vec![vec![0x81, BVLC_RESULT, 0, 6, 0, 0]];
    }
    let Some((destination, network_message, apdu)) = split_npdu(npdu) else {
        return Vec::new();
    };
    if network_message {
        // Who-Is-Router-To-Network: the networks behind it
        let mut networks: Vec<u16> = behind.iter().map(|device| device.network).collect();
        networks.dedup();
        return if apdu.first() == Some(&0x00) {
            vec![i_am_router(&networks)]
        } else {
            Vec::new()
        };
    }
    match apdu {
        // Who-Is, for one network behind the router or every network
        [0x10, 0x08, ..] if !router.passes_who_is => Vec::new(),
        [0x10, 0x08, ..] => behind
            .iter()
            .filter(|device| {
                destination.as_ref().is_some_and(|(network, _)| {
                    *network == GLOBAL_NETWORK || *network == device.network
                })
            })
            .map(|device| routed(device, i_am(device.instance)))
            .collect(),
        [first, _, invoke_id, service, request @ ..] if first >> 4 == 0 => behind
            .iter()
            .filter(|device| destination == Some((device.network, vec![device.station])))
            .map(|device| {
                routed(
                    device,
                    confirmed_answer(router, device, *invoke_id, *service, request),
                )
            })
            .collect(),
        _ => Vec::new(),
    }
}

const SERVICE_READ_PROPERTY: u8 = 0x0C;
const SERVICE_WRITE_PROPERTY: u8 = 0x0F;
const OBJECT_LIST: u8 = 76;

/// The APDU a device behind `router` answers a confirmed request with.
fn confirmed_answer(
    router: &Router,
    device: &Behind,
    invoke_id: u8,
    service: u8,
    request: &[u8],
) -> Vec<u8> {
    let refused = vec![0x60, invoke_id, 0x09];
    if router.answering == Answering::Refuses {
        return refused;
    }
    match (service, request) {
        (SERVICE_WRITE_PROPERTY, _) => vec![0x20, invoke_id, service],
        // object identifier (context 0), property (context 1), maybe the array index (context 2)
        (SERVICE_READ_PROPERTY, [0x0C, _, _, _, _, 0x19, property, index @ ..]) => {
            let mut answer = vec![0x30, invoke_id, service];
            answer.extend(request);
            answer.push(0x3E);
            let device_object = ((8u32 << 22) | device.instance).to_be_bytes();
            match (*property, index) {
                (OBJECT_LIST, [0x29, 0]) => answer.extend([0x21, 1]),
                (OBJECT_LIST, _) => {
                    answer.push(0xC4);
                    answer.extend(device_object);
                }
                _ => {
                    let name = name_behind(router.port, device.station);
                    // a character string of 5 octets or more: its length follows; UTF-8 first
                    answer.extend([0x75, u8::try_from(name.len() + 1).unwrap(), 0]);
                    answer.extend(name.into_bytes());
                }
            }
            answer.push(0x3F);
            answer
        }
        _ => refused,
    }
}

/// A destination network and the station on it, empty for all of them.
type Destination = (u16, Vec<u8>);

/// The NPDU's destination, whether it is a network message, and what follows.
fn split_npdu(npdu: &[u8]) -> Option<(Option<Destination>, bool, &[u8])> {
    let control = *npdu.get(1)?;
    let mut at = 2;
    let mut destination = None;
    if control & 0x20 != 0 {
        let network = u16::from_be_bytes([*npdu.get(at)?, *npdu.get(at + 1)?]);
        let length = usize::from(*npdu.get(at + 2)?);
        destination = Some((network, npdu.get(at + 3..at + 3 + length)?.to_vec()));
        at += 3 + length;
    }
    if control & 0x08 != 0 {
        at += 3 + usize::from(*npdu.get(at + 2)?);
    }
    if control & 0x20 != 0 {
        at += 1;
    }
    Some((destination, control & 0x80 != 0, npdu.get(at..)?))
}

/// An APDU from a device behind the router, with its network and station as the source.
fn routed(device: &Behind, apdu: Vec<u8>) -> Vec<u8> {
    let [high, low] = device.network.to_be_bytes();
    let mut npdu = vec![0x01, 0x08, high, low, 0x01, device.station];
    npdu.extend(apdu);
    bvlc_unicast(npdu)
}

/// I-Am of a device that takes 480 octets and no segmentation, as on MS/TP.
fn i_am(instance: u32) -> Vec<u8> {
    let object = (8u32 << 22) | instance;
    let mut apdu = vec![0x10, 0x00, 0xC4];
    apdu.extend(object.to_be_bytes());
    apdu.extend([0x22, 0x01, 0xE0, 0x91, 0x03, 0x21, 0x2A]);
    apdu
}

/// How long an API test waits for a search to end.
const SEARCH_ENDS_WITHIN: Duration = Duration::from_secs(20);

/// bacnetio as the browser tests start it, with the loopback interface as an adapter.
pub fn on_loopback() -> Arc<AppState> {
    let mut state = AppState::default();
    state.loopback = true;
    Arc::new(state)
}

pub async fn call(
    state: &Arc<AppState>,
    method: Method,
    path: &str,
    body: &str,
) -> (StatusCode, Value) {
    let (status, bytes) = answer(state, method, path, body).await;
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// A GET whose answer is text, such as an export.
pub async fn text(state: &Arc<AppState>, path: &str) -> (StatusCode, String) {
    let (status, bytes) = answer(state, Method::GET, path, "").await;
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

async fn answer(
    state: &Arc<AppState>,
    method: Method,
    path: &str,
    body: &str,
) -> (StatusCode, axum::body::Bytes) {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = server::router(Arc::clone(state))
        .oneshot(request)
        .await
        .unwrap();
    let status = response.status();
    (
        status,
        to_bytes(response.into_body(), usize::MAX).await.unwrap(),
    )
}

/// Starts a search and waits for it to end; the scan as the API then answers it.
pub async fn search(state: &Arc<AppState>, body: &str) -> Value {
    let (status, answer) = call(state, Method::POST, "/api/scan", body).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{answer}");
    let deadline = tokio::time::Instant::now() + SEARCH_ENDS_WITHIN;
    loop {
        let (_, scan) = call(state, Method::GET, "/api/scan", "").await;
        if scan["state"] != "running" {
            return scan;
        }
        assert!(tokio::time::Instant::now() < deadline, "the search ends");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
