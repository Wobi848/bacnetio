//! Devices behind a simulated router that are devices of the BACnet library: the router passes
//! each confirmed request on to the device's own server, and its answer back, so that points are
//! encoded as a real device does, with the 480 octets and without the segmentation of MS/TP.
//! Each device sits behind a [`relay_on`], the same relay as the slow and lossy links of the
//! tests: that is where a slow trunk and lost requests come from.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Mutex;
use std::time::Duration;

use bacnet_objects::device_identity::{DeviceIdentity, build_database_with_extra};
use bacnet_objects::traits::BACnetObject;
use bacnet_server::server::BACnetServer;
use bacnet_transport::bip::BipTransport;
use bacnet_types::enums::Segmentation;

use super::{
    Behind, LOOPBACK, LOOPBACK_BROADCAST, Losing, Trunk, bvlc_npdu, bvlc_unicast, relay_on, routed,
    split_npdu,
};

/// What an MS/TP frame carries of an APDU (Clause 9.3), and what the I-Am of these devices says.
const MSTP_APDU: u16 = 480;
const BVLC_UNICAST: u8 = 0x0A;
/// NPDU version 1, the control octet with "a reply is expected" set.
const NPDU_EXPECTING_REPLY: [u8; 2] = [0x01, 0x04];

/// How a station is reached over its trunk.
#[derive(Clone)]
pub struct Wire {
    /// The trunk the station shares with others: one answer crosses it at a time.
    pub trunk: Trunk,
    /// How long one answer takes to cross it.
    pub delay: Duration,
}

/// A device behind a router: where it is, what it is called and has, and how its trunk behaves.
pub struct Station {
    pub behind: Behind,
    pub name: String,
    pub objects: Vec<Box<dyn BACnetObject>>,
    /// Without a wire the answers come at once.
    pub wire: Option<Wire>,
    /// The station loses every request of this number (and only those), counted from 1 on all
    /// requests it was sent, retries included: a fixed pattern instead of a random one.
    pub loses_every: Option<usize>,
}

struct Running {
    behind: Behind,
    relay: SocketAddr,
    /// Stops the device with this.
    _server: BACnetServer<BipTransport>,
}

/// The stations of one router, started.
pub struct Stations {
    by_address: HashMap<(u16, u8), Running>,
    /// The station each relay belongs to.
    by_relay: HashMap<SocketAddr, (u16, u8)>,
    /// Who sent the last request to a station, the one its answer goes back to.
    askers: Mutex<HashMap<(u16, u8), SocketAddr>>,
}

impl Stations {
    pub async fn start(stations: Vec<Station>) -> Self {
        let mut by_address = HashMap::new();
        let mut by_relay = HashMap::new();
        for station in stations {
            let key = (station.behind.network, station.behind.station);
            let running = start_station(station).await;
            by_relay.insert(running.relay, key);
            by_address.insert(key, running);
        }
        Self {
            by_address,
            by_relay,
            askers: Mutex::default(),
        }
    }

    /// What to send, and to whom, for a packet the router got, or `None` when it is not for a
    /// station: a confirmed request goes to the station's relay, what comes back from a relay goes
    /// to whoever asked.
    pub(super) fn pass_on(
        &self,
        packet: &[u8],
        from: SocketAddr,
    ) -> Option<Vec<(Vec<u8>, SocketAddr)>> {
        if let Some(key) = self.by_relay.get(&from) {
            return Some(self.answer_to_asker(&self.by_address[key].behind, packet));
        }
        let (_, npdu) = bvlc_npdu(packet)?;
        let (destination, network_message, apdu) = split_npdu(npdu)?;
        let (network, station) = destination?;
        let key = (network, *station.first()?);
        let running = self.by_address.get(&key)?;
        let confirmed = !network_message && apdu.first().is_some_and(|first| first >> 4 == 0);
        if !confirmed {
            return Some(Vec::new());
        }
        self.askers.lock().unwrap().insert(key, from);
        let mut npdu = NPDU_EXPECTING_REPLY.to_vec();
        npdu.extend(apdu);
        Some(vec![(bvlc_unicast(npdu), running.relay)])
    }

    fn answer_to_asker(&self, behind: &Behind, packet: &[u8]) -> Vec<(Vec<u8>, SocketAddr)> {
        let key = (behind.network, behind.station);
        let asker = self.askers.lock().unwrap().get(&key).copied();
        let apdu = bvlc_npdu(packet)
            .filter(|(function, _)| *function == BVLC_UNICAST)
            .and_then(|(_, npdu)| split_npdu(npdu))
            .filter(|(_, network_message, _)| !network_message)
            .map(|(_, _, apdu)| apdu.to_vec());
        match (asker, apdu) {
            (Some(asker), Some(apdu)) => vec![(routed(behind, apdu), asker)],
            _ => Vec::new(),
        }
    }
}

async fn start_station(station: Station) -> Running {
    let identity = DeviceIdentity::new(station.behind.instance, 42)
        .unwrap()
        .with_max_apdu(MSTP_APDU)
        .unwrap()
        .with_name(&station.name)
        .with_segmentation(Segmentation::NONE);
    let database = build_database_with_extra(&identity, station.objects).unwrap();
    let server = BACnetServer::bip_builder()
        .interface(LOOPBACK)
        // a port the system picks: the device is reached through its relay only
        .port(0)
        .broadcast_address(LOOPBACK_BROADCAST)
        .device(identity)
        .database(database)
        .build()
        .await
        .unwrap_or_else(|error| panic!("cannot start {}: {error}", station.name));
    let &[a, b, c, d, high, low] = server.local_mac() else {
        panic!("a BACnet/IP device has a MAC of 6 octets");
    };
    let device = SocketAddr::from(([a, b, c, d], u16::from_be_bytes([high, low])));
    let socket = tokio::net::UdpSocket::bind((LOOPBACK, 0)).await.unwrap();
    let relay = socket.local_addr().unwrap();
    let (delay, trunk) = station.wire.map_or((Duration::ZERO, None), |wire| {
        (wire.delay, Some(wire.trunk))
    });
    relay_on(
        socket,
        device,
        delay,
        trunk,
        losing_every(station.loses_every),
        Box::new(|_, _| false),
    );
    Running {
        behind: station.behind,
        relay,
        _server: server,
    }
}

/// Loses the request numbered `every`, `2 * every` and so on (the first request is number 1).
fn losing_every(every: Option<usize>) -> Losing {
    Box::new(move |counted, _| every.is_some_and(|every| (counted + 1).is_multiple_of(every)))
}
