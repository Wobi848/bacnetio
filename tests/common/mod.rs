//! Simulated devices and a client, talking over real UDP on the loopback interface.
//!
//! A Who-Is goes to the client's own port, so devices on other ports never hear it: like a
//! firewall that drops broadcast answers, only asking directly finds them.

// each test file uses only some of these helpers
#![allow(dead_code)]

use std::net::{Ipv4Addr, SocketAddrV4};

use bacnet_objects::device_identity::{DeviceIdentity, build_database_with_extra};
use bacnet_objects::traits::BACnetObject;
use bacnet_server::server::BACnetServer;
use bacnet_transport::bbmd::ForeignDevicePolicy;
use bacnet_transport::bip::{BbmdOptions, BipMode, BipTransport};
use bacnet_types::enums::Segmentation;
use bacnetio::connection::{self, Connection, Endpoint};
use bacnetio::waiting::Timings;

pub const LOOPBACK: Ipv4Addr = Ipv4Addr::LOCALHOST;
const LOOPBACK_BROADCAST: Ipv4Addr = Ipv4Addr::new(127, 255, 255, 255);

pub async fn simulated_device(
    instance: u32,
    name: &str,
    port: u16,
    segmentation: Segmentation,
    objects: Vec<Box<dyn BACnetObject>>,
) -> BACnetServer<BipTransport> {
    let identity = DeviceIdentity::new(instance, 42)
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

pub fn at(port: u16) -> SocketAddrV4 {
    SocketAddrV4::new(LOOPBACK, port)
}

/// A slow link in front of the device on `device_port`, such as a busy MS/TP trunk behind a
/// router: requests to `port` reach the device at once, its answers come back after `delay`.
pub async fn slow_link(port: u16, device_port: u16, delay: std::time::Duration) {
    relay(port, device_port, delay, 0).await;
}

/// A link in front of the device on `device_port` that loses the first `lost` requests sent to
/// `port`; how many requests came, lost or passed on.
pub async fn lossy_link(
    port: u16,
    device_port: u16,
    lost: usize,
) -> std::sync::Arc<std::sync::atomic::AtomicUsize> {
    relay(port, device_port, std::time::Duration::ZERO, lost).await
}

async fn relay(
    port: u16,
    device_port: u16,
    delay: std::time::Duration,
    lost: usize,
) -> std::sync::Arc<std::sync::atomic::AtomicUsize> {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let socket = Arc::new(tokio::net::UdpSocket::bind(at(port)).await.unwrap());
    let device = std::net::SocketAddr::V4(at(device_port));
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
                if counted.fetch_add(1, Ordering::SeqCst) >= lost {
                    let _ = socket.send_to(&packet, device).await;
                }
                continue;
            }
            let Some(client) = asking else { continue };
            let socket = Arc::clone(&socket);
            tokio::spawn(async move {
                tokio::time::sleep(delay).await;
                let _ = socket.send_to(&packet, client).await;
            });
        }
    });
    requests
}
