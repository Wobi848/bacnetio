//! A whole simulated site, like the field test of 17 December 2026 but with made-up names: about
//! sixty devices on BACnet/IP, four routers with networks behind them, and one network number two
//! routers both name. To try the search, the router list and the warning about the shared network:
//! `cargo run --example simulated_site -- 127.0.1.1`, then search the subnet `127.0.1.0/24` with
//! Router-A (`127.0.1.47`) as the BBMD: it passes the search on to the other routers.
//!
//! The devices take the addresses from the one given on, one after the other. The AHUs are the
//! plant of `simulated_plant`, the VAV controllers have multi-state values with state texts, points
//! out of service, with a fault and in alarm, angles in degrees and long descriptions. The
//! devices behind the routers are room controllers (`tests/common/routed_station.rs`): devices of
//! the BACnet library behind their router, with 480 octets and no segmentation as on MS/TP, a room
//! temperature, a setpoint to write and release, a fan command and an operating mode. Behind
//! Router-B the trunk is slow (a quarter of a second per answer, one at a time) and the station
//! with ID 1203 loses every eighth request. Behind Router-A two stations answer with ID 4194303
//! (never configured) and one with ID 1190, which a station behind Router-C has too.

// the plant and the controller each load the shared motion functions
#![allow(clippy::duplicate_mod)]

use std::net::{Ipv4Addr, SocketAddrV4};
use std::time::Duration;

use bacnet_objects::analog::{AnalogInputObject, AnalogOutputObject, AnalogValueObject};
use bacnet_objects::binary::BinaryOutputObject;
use bacnet_objects::device_identity::{DeviceIdentity, build_database_with_extra};
use bacnet_objects::event_enrollment::EventEnrollmentObject;
use bacnet_objects::multistate::MultiStateValueObject;
use bacnet_objects::traits::BACnetObject;
use bacnet_server::server::BACnetServer;
use bacnet_transport::bip::BipTransport;
use bacnet_types::enums::{
    EngineeringUnits, EventState, EventType, PropertyIdentifier, Reliability, Segmentation,
};
use bacnet_types::primitives::PropertyValue;
use common::routed_station::{Station, Stations, Wire};
use common::{Behind, SimulatedRouter, Trunk, routing_router_on};

#[path = "../tests/common/mod.rs"]
pub mod common;
// the controller and the plant are here for their objects and helpers, not their main
#[allow(dead_code)]
#[path = "simulated_controller.rs"]
mod controller;
#[allow(dead_code)]
#[path = "simulated_plant.rs"]
mod plant;

pub const PORT: u16 = 47808;
const AIR_HANDLING_UNITS: u32 = 4;
const VAV_CONTROLLERS: u32 = 42;
/// The first device ID of the AHUs (not 1001, which `simulated_plant` has) and of the VAVs.
const FIRST_AHU: u32 = 2001;
const FIRST_VAV: u32 = 3001;
/// Every how-many-th VAV has a sensor out of service, a point with a fault and one in alarm.
const OUT_OF_SERVICE_EVERY: u32 = 7;
const FAULT_EVERY: u32 = 11;
const ALARM_EVERY: u32 = 13;
/// Both routers C and D name this network, as on a plant where its number was never changed.
pub const SHARED_NETWORK: u16 = 42;
/// The station of the first device behind each router of the shared network: the same on both.
const SHARED_STATION: u8 = 18;

/// The unconfigured device ID of BACnet (Clause 20.1.2.4): field finding, several drives of one
/// make all answered with it.
pub const UNCONFIGURED_ID: u32 = 4_194_303;
/// An ordinary ID a station of Router-A and one of Router-C both answer with.
pub const TWICE_GIVEN_ID: u32 = 1190;
/// The network whose trunk is slow, behind Router-B: 9600 baud, a few hundred ms per answer, and
/// one answer at a time over the whole trunk.
pub const SLOW_NETWORK: u16 = 12;
pub const TRUNK_DELAY: Duration = Duration::from_millis(250);
/// The station on the slow trunk that loses requests: every how-many-th one it is sent, retries
/// included, never a random one, so that a test sees the same retries each time.
pub const LOSING_INSTANCE: u32 = 1203;
pub const LOSES_EVERY: usize = 8;
/// What a room controller reads and holds at the start.
pub const ROOM_SETPOINT: f32 = 21.0;
pub const FAN_TEXTS: [&str; 2] = ["Stopped", "Running"];
pub const MODE_TEXTS: [&str; 3] = ["Off", "Comfort", "Economy"];

/// A router of the site: its name, the networks behind it with their devices.
pub struct RouterSpec {
    pub name: &'static str,
    pub behind: Vec<Behind>,
}

fn behind(network: u16, first_instance: u32, count: u32) -> Vec<Behind> {
    (0..count)
        .map(|number| Behind {
            network,
            station: SHARED_STATION + number as u8,
            instance: first_instance + number,
        })
        .collect()
}

/// A station that answers with a device ID of its own choosing.
fn with_instance(network: u16, station: u8, instance: u32) -> Behind {
    Behind {
        network,
        station,
        instance,
    }
}

/// The routers, in the order of their addresses after the devices.
pub fn routers() -> Vec<RouterSpec> {
    vec![
        RouterSpec {
            name: "Router-A",
            behind: [
                behind(11, 1101, 6),
                // two stations on one network that were never given an ID, and one of the two
                // that were given the same ordinary one
                vec![
                    with_instance(11, 24, UNCONFIGURED_ID),
                    with_instance(11, 25, UNCONFIGURED_ID),
                    with_instance(11, 26, TWICE_GIVEN_ID),
                ],
            ]
            .concat(),
        },
        RouterSpec {
            name: "Router-B",
            behind: behind(12, 1201, 4),
        },
        RouterSpec {
            name: "Router-C",
            // the other one with that ordinary ID is here, behind another router
            behind: [
                behind(SHARED_NETWORK, 4201, 2),
                vec![with_instance(SHARED_NETWORK, 20, TWICE_GIVEN_ID)],
            ]
            .concat(),
        },
        RouterSpec {
            name: "Router-D",
            behind: behind(SHARED_NETWORK, 4251, 2),
        },
    ]
}

/// The address `offset` devices after `first`.
pub fn address(first: Ipv4Addr, offset: u32) -> Ipv4Addr {
    let last = u32::from(first.octets()[3]) + offset;
    let [a, b, c, _] = first.octets();
    let last = u8::try_from(last).expect("the site needs its addresses in one /24");
    Ipv4Addr::new(a, b, c, last)
}

fn vav_name(number: u32) -> String {
    format!("VAV-3-{number:02}")
}

/// A VAV controller's points; `number` decides which of them has a status flag set.
fn vav_objects(number: u32) -> Vec<Box<dyn BACnetObject>> {
    let celsius = EngineeringUnits::DEGREES_CELSIUS;
    let mut room = AnalogInputObject::new(1, "Room temp", celsius).unwrap();
    room.set_present_value(20.0 + number as f32 / 10.0);
    room.set_description("Room temperature at the controller, averaged over the occupied zone");
    let mut setpoint = AnalogValueObject::new(1, "Setpoint", celsius).unwrap();
    setpoint.set_relinquish_default(21.5).unwrap();
    let damper = AnalogOutputObject::new(1, "Damper position", EngineeringUnits::PERCENT).unwrap();
    let mut angle =
        AnalogInputObject::new(2, "Damper angle", EngineeringUnits::DEGREES_ANGULAR).unwrap();
    angle.set_present_value(45.0);
    let mut mode = MultiStateValueObject::new(1, "Operating mode", 3).unwrap();
    controller::state_texts(&mut mode, &["None", "Save", "Comfort"]);
    let mut supply = AnalogInputObject::new(3, "Discharge air temp", celsius).unwrap();
    supply.set_present_value(18.0);
    let mut flow =
        AnalogInputObject::new(4, "Air flow", EngineeringUnits::CUBIC_METERS_PER_HOUR).unwrap();
    flow.set_present_value(240.0);
    if number.is_multiple_of(OUT_OF_SERVICE_EVERY) {
        supply
            .write_property(
                PropertyIdentifier::OUT_OF_SERVICE,
                None,
                PropertyValue::Boolean(true),
                None,
            )
            .unwrap();
    }
    if number.is_multiple_of(FAULT_EVERY) {
        // a sensor in service that reports a fault, as a broken wire does
        flow.set_reliability_internal(Reliability::OPEN_LOOP)
            .unwrap();
    }
    let mut objects: Vec<Box<dyn BACnetObject>> = vec![
        Box::new(room),
        Box::new(setpoint),
        Box::new(damper),
        Box::new(angle),
        Box::new(mode),
        Box::new(supply),
        Box::new(flow),
    ];
    if number.is_multiple_of(ALARM_EVERY) {
        let mut alarm =
            EventEnrollmentObject::new(1, "Room temp alarm", EventType::OUT_OF_RANGE).unwrap();
        alarm.set_event_state(EventState::HIGH_LIMIT);
        objects.push(Box::new(alarm));
    }
    objects
}

/// What a room controller behind a router reads: its temperature depends on its ID.
pub fn room_temperature(instance: u32) -> f32 {
    20.0 + (instance % 10) as f32 / 10.0
}

/// The points of a room controller: temperature, a setpoint to write and release, a fan command
/// and an operating mode with state texts.
fn room_objects(instance: u32) -> Vec<Box<dyn BACnetObject>> {
    let celsius = EngineeringUnits::DEGREES_CELSIUS;
    let mut temperature = AnalogInputObject::new(1, "Room temperature", celsius).unwrap();
    temperature.set_present_value(room_temperature(instance));
    let mut setpoint = AnalogValueObject::new(1, "Room setpoint", celsius).unwrap();
    setpoint.set_relinquish_default(ROOM_SETPOINT).unwrap();
    let mut fan = BinaryOutputObject::new(1, "Fan command").unwrap();
    for (property, text) in [
        (PropertyIdentifier::INACTIVE_TEXT, FAN_TEXTS[0]),
        (PropertyIdentifier::ACTIVE_TEXT, FAN_TEXTS[1]),
    ] {
        fan.write_property(
            property,
            None,
            PropertyValue::CharacterString(text.into()),
            None,
        )
        .unwrap();
    }
    let mut mode =
        MultiStateValueObject::new(1, "Operating mode", MODE_TEXTS.len() as u32).unwrap();
    controller::state_texts(&mut mode, &MODE_TEXTS);
    vec![
        Box::new(temperature),
        Box::new(setpoint),
        Box::new(fan),
        Box::new(mode),
    ]
}

/// The devices behind a router as stations; those on the slow network share `trunk`.
fn stations(router: &RouterSpec, trunk: &Trunk) -> Vec<Station> {
    router
        .behind
        .iter()
        .map(|device| Station {
            behind: *device,
            name: format!("Room-{}-{}", device.network, device.station),
            objects: room_objects(device.instance),
            wire: (device.network == SLOW_NETWORK).then(|| Wire {
                trunk: trunk.clone(),
                delay: TRUNK_DELAY,
            }),
            loses_every: (device.instance == LOSING_INSTANCE).then_some(LOSES_EVERY),
        })
        .collect()
}

async fn start_device(
    interface: Ipv4Addr,
    port: u16,
    instance: u32,
    name: &str,
    segmentation: Segmentation,
    objects: Vec<Box<dyn BACnetObject>>,
) -> BACnetServer<BipTransport> {
    let identity = DeviceIdentity::new(instance, 42)
        .unwrap()
        .with_name(name)
        .with_segmentation(segmentation);
    let database = build_database_with_extra(&identity, objects).unwrap();
    BACnetServer::bip_builder()
        .interface(interface)
        .port(port)
        // bound to its own address, the devices share one port
        .share_port_by_address(true)
        .broadcast_address(plant::broadcast(interface))
        .device(identity)
        .database(database)
        .build()
        .await
        .unwrap_or_else(|error| panic!("cannot start {name} on {interface}: {error}"))
}

/// The running site: stops when dropped.
pub struct Site {
    pub devices: Vec<BACnetServer<BipTransport>>,
    pub routers: Vec<SimulatedRouter>,
}

impl Site {
    /// The address of router number `index` (0 for Router-A).
    pub fn router_address(first: Ipv4Addr, index: usize) -> Ipv4Addr {
        address(first, AIR_HANDLING_UNITS + VAV_CONTROLLERS + index as u32)
    }
}

/// Starts the devices and routers on the addresses from `first` on.
pub async fn start(first: Ipv4Addr, port: u16) -> Site {
    let mut devices = Vec::new();
    for number in 0..AIR_HANDLING_UNITS {
        devices.push(
            start_device(
                address(first, number),
                port,
                FIRST_AHU + number,
                &format!("AHU-{:02}", number + 1),
                Segmentation::BOTH,
                plant::objects(),
            )
            .await,
        );
    }
    for number in 1..=VAV_CONTROLLERS {
        devices.push(
            start_device(
                address(first, AIR_HANDLING_UNITS + number - 1),
                port,
                FIRST_VAV + number,
                &vav_name(number),
                Segmentation::NONE,
                vav_objects(number),
            )
            .await,
        );
    }
    // Router-A is the BBMD a client registers at: a broadcast it gets goes to the other routers
    let neighbours: Vec<SocketAddrV4> = (1..routers().len())
        .map(|index| SocketAddrV4::new(Site::router_address(first, index), port))
        .collect();
    let mut started = Vec::new();
    let trunk = Trunk::default();
    for (index, router) in routers().into_iter().enumerate() {
        let neighbours = if index == 0 {
            neighbours.clone()
        } else {
            Vec::new()
        };
        let stations = Stations::start(stations(&router, &trunk)).await;
        started.push(
            routing_router_on(
                Site::router_address(first, index),
                port,
                router.behind,
                neighbours,
                stations,
            )
            .await,
        );
    }
    Site {
        devices,
        routers: started,
    }
}

#[tokio::main]
async fn main() {
    let first: Ipv4Addr = std::env::args()
        .nth(1)
        .and_then(|text| text.parse().ok())
        .expect("give the first IP of the site, e.g. 127.0.1.1");
    let port: u16 = std::env::args()
        .nth(2)
        .map(|text| text.parse().expect("the port is a number"))
        .unwrap_or(PORT);
    let site = start(first, port).await;
    for (index, router) in routers().iter().enumerate() {
        println!(
            "{} on {}: network {}",
            router.name,
            Site::router_address(first, index),
            router.behind[0].network
        );
    }
    println!(
        "Simulated site: {} devices from {first} on, {} routers, port {port}. Ctrl+C to stop.",
        site.devices.len(),
        site.routers.len()
    );
    std::future::pending::<()>().await;
}
