//! A simulated device with as many analog values as asked for, to try what a long object list does
//! (reading, scrolling, filtering) and what happens when a device restarts with other objects:
//! `cargo run --example simulated_many -- <IP of an adapter> [port] [count] [first]`.
//!
//! The device is 1300, "Many-01", with `count` analog values (default 1000) numbered from `first`
//! on (default 1). Stop it and start it again with other numbers to see a restart that brings
//! one more object and loses another.

use std::net::Ipv4Addr;

use bacnet_objects::analog::AnalogValueObject;
use bacnet_objects::device_identity::{DeviceIdentity, build_database_with_extra};
use bacnet_objects::traits::BACnetObject;
use bacnet_server::server::BACnetServer;
use bacnet_types::enums::{EngineeringUnits, Segmentation};

const PORT: u16 = 47808;
const INSTANCE: u32 = 1300;
const NAME: &str = "Many-01";
const DEFAULT_COUNT: u32 = 1000;

fn objects(count: u32, first: u32) -> Vec<Box<dyn BACnetObject>> {
    (first..first + count)
        .map(|number| {
            let value = AnalogValueObject::new(
                number,
                format!("Point-{number:04}"),
                EngineeringUnits::DEGREES_CELSIUS,
            )
            .unwrap();
            Box::new(value) as Box<dyn BACnetObject>
        })
        .collect()
}

fn broadcast(interface: Ipv4Addr) -> Ipv4Addr {
    if interface.is_loopback() {
        interface
    } else {
        Ipv4Addr::BROADCAST
    }
}

#[tokio::main]
async fn main() {
    let argument = |index: usize| std::env::args().nth(index);
    let interface: Ipv4Addr = argument(1)
        .and_then(|text| text.parse().ok())
        .expect("give the IP of an adapter, e.g. 192.168.1.10");
    let number = |index: usize, default: u32| {
        argument(index)
            .map(|text| text.parse().expect("port, count and first are numbers"))
            .unwrap_or(default)
    };
    let port = number(2, u32::from(PORT)) as u16;
    let count = number(3, DEFAULT_COUNT);
    let first = number(4, 1);
    let identity = DeviceIdentity::new(INSTANCE, 42)
        .unwrap()
        .with_name(NAME)
        .with_segmentation(Segmentation::BOTH);
    let database = build_database_with_extra(&identity, objects(count, first)).unwrap();
    let _server = BACnetServer::bip_builder()
        .interface(interface)
        .port(port)
        // bound to its own address, several simulators share one host and port
        .share_port_by_address(true)
        .broadcast_address(broadcast(interface))
        .device(identity)
        .database(database)
        .build()
        .await
        .expect("cannot start the simulated device");
    println!(
        "Simulated device {INSTANCE} \"{NAME}\" with {count} points on {interface}:{port}. Ctrl+C to stop."
    );
    std::future::pending::<()>().await;
}
