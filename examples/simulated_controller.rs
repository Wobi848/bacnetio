//! A simulated controller named like many real ones: objects as paths by plant part
//! ("/21/000/00/00/HZ_Kessel.01/temp"), about a hundred points, no segmentation, one sensor out of
//! service. To try the grouping and reading in parts:
//! `cargo run --example simulated_controller -- <IP of an adapter>`.

use std::net::Ipv4Addr;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bacnet_objects::analog::{AnalogInputObject, AnalogOutputObject, AnalogValueObject};
use bacnet_objects::binary::{BinaryInputObject, BinaryOutputObject};
use bacnet_objects::device_identity::{DeviceIdentity, build_database_with_extra};
use bacnet_objects::multistate::{MultiStateInputObject, MultiStateOutputObject};
use bacnet_objects::traits::BACnetObject;
use bacnet_server::LocalCommandSource;
use bacnet_server::server::BACnetServer;
use bacnet_types::enums::{EngineeringUnits, ObjectType, PropertyIdentifier, Segmentation};
use bacnet_types::primitives::{ObjectIdentifier, PropertyValue};

#[path = "motion/mod.rs"]
mod motion;

const PORT: u16 = 47808;
const DEVICE: u32 = 21;
const PREFIX: &str = "/21/000/00/00";
const ZONES: u32 = 56;
/// How often the values move, so live values, COV and the recording have something to show.
const MOVE_EVERY: Duration = Duration::from_secs(5);
/// The share of the way to its setpoint a valve goes in one step: it follows with a lag.
const VALVE_LAG: f32 = 0.15;
/// The priority a control program writes its outputs at.
const PROGRAM_PRIORITY: u8 = 16;
const ZONE_SETPOINT: f32 = 21.5;
const BOILER_SETPOINT: f32 = 65.0;

fn path(part: &str, name: &str) -> String {
    format!("{PREFIX}/{part}/{name}")
}

pub(crate) fn state_texts(object: &mut dyn BACnetObject, texts: &[&str]) {
    for (index, text) in texts.iter().enumerate() {
        object
            .write_property(
                PropertyIdentifier::STATE_TEXT,
                Some(index as u32 + 1),
                PropertyValue::CharacterString((*text).into()),
                None,
            )
            .unwrap();
    }
}

fn system_part() -> Vec<Box<dyn BACnetObject>> {
    let mut state = MultiStateInputObject::new(1, path("SY_Datsi.01", "state"), 3).unwrap();
    state_texts(&mut state, &["Off", "Running", "Fault"]);
    state.set_present_value(2);
    let mut progress =
        AnalogInputObject::new(1, path("SY_Datsi.01", "procBar"), EngineeringUnits::PERCENT)
            .unwrap();
    progress.set_present_value(100.0);
    let mut command = MultiStateOutputObject::new(1, path("SY_Datsi.01", "command"), 3).unwrap();
    state_texts(&mut command, &["None", "Save", "Restore"]);
    // long names as real controllers have them, for the layout tests
    let mut supply = AnalogValueObject::new(
        9,
        path(
            "LU_Lueftungsanlage_Bueroflaeche_Nord_Obergeschoss.01",
            "Zuluft_Temperatur_nach_Waermerueckgewinnung",
        ),
        EngineeringUnits::DEGREES_CELSIUS,
    )
    .unwrap();
    supply.set_description(
        "Zulufttemperatur nach der Wärmerückgewinnung, gemessen im Kanal vor dem Nachheizregister",
    );
    vec![
        Box::new(state),
        Box::new(progress),
        Box::new(command),
        Box::new(supply),
    ]
}

fn boiler(number: u32) -> Vec<Box<dyn BACnetObject>> {
    let part = format!("HZ_Kessel.{number:02}");
    let celsius = EngineeringUnits::DEGREES_CELSIUS;
    let mut temp = AnalogInputObject::new(100 + number, path(&part, "temp"), celsius).unwrap();
    temp.set_present_value(64.5 + number as f32);
    let mut setpoint =
        AnalogValueObject::new(100 + number, path(&part, "setpoint"), celsius).unwrap();
    setpoint.set_relinquish_default(BOILER_SETPOINT).unwrap();
    let pump = BinaryOutputObject::new(100 + number, path(&part, "pump")).unwrap();
    let alarm = BinaryInputObject::new(100 + number, path(&part, "alarm")).unwrap();
    vec![
        Box::new(temp),
        Box::new(setpoint),
        Box::new(pump),
        Box::new(alarm),
    ]
}

fn zone(number: u32) -> Vec<Box<dyn BACnetObject>> {
    let part = format!("RA_Zone.{number:02}");
    let celsius = EngineeringUnits::DEGREES_CELSIUS;
    let mut temp = AnalogInputObject::new(200 + number, path(&part, "temp"), celsius).unwrap();
    temp.set_present_value(20.0 + number as f32 / 10.0);
    if number == 7 {
        temp.write_property(
            PropertyIdentifier::OUT_OF_SERVICE,
            None,
            PropertyValue::Boolean(true),
            None,
        )
        .unwrap();
    }
    let mut setpoint =
        AnalogValueObject::new(200 + number, path(&part, "setpoint"), celsius).unwrap();
    setpoint.set_relinquish_default(ZONE_SETPOINT).unwrap();
    let valve = AnalogOutputObject::new(
        200 + number,
        path(&part, "valve"),
        EngineeringUnits::PERCENT,
    )
    .unwrap();
    vec![Box::new(temp), Box::new(setpoint), Box::new(valve)]
}

fn objects() -> Vec<Box<dyn BACnetObject>> {
    let mut objects = system_part();
    objects.extend((1..=2).flat_map(boiler));
    objects.extend((1..=ZONES).flat_map(zone));
    objects
}

/// The broadcast address a simulator bound to its own address may use: on loopback the address
/// itself, elsewhere the limited broadcast.
fn broadcast(interface: Ipv4Addr) -> Ipv4Addr {
    if interface.is_loopback() {
        interface
    } else {
        Ipv4Addr::BROADCAST
    }
}

fn at(object_type: ObjectType, instance: u32) -> ObjectIdentifier {
    ObjectIdentifier::new(object_type, instance).unwrap()
}

/// What moves, by object and value, `seconds` after midnight and `step` steps after the start:
/// the supply air and the boilers and zones with their day curve and noise, the valves after their
/// room's temperature, a pump on a schedule and a progress counter that rises.
fn moving_values(
    seconds: f32,
    step: u32,
    valves: &mut [f32],
) -> Vec<(ObjectIdentifier, PropertyValue)> {
    let real =
        |object_type, instance, value: f32| (at(object_type, instance), PropertyValue::Real(value));
    let mut values = vec![real(ObjectType::ANALOG_INPUT, 1, (step % 101) as f32)];
    for number in 1..=2 {
        let temp = motion::temperature(
            BOILER_SETPOINT - 0.5 + number as f32,
            2.5,
            100 + number,
            seconds,
        );
        values.push(real(ObjectType::ANALOG_INPUT, 100 + number, temp));
        values.push((
            at(ObjectType::BINARY_OUTPUT, 100 + number),
            PropertyValue::Enumerated(u32::from(motion::scheduled(
                step * 5,
                240,
                150,
                number * 60,
            ))),
        ));
    }
    for number in 1..=ZONES {
        let temp = motion::temperature(20.0 + number as f32 / 10.0, 1.0, 200 + number, seconds);
        values.push(real(ObjectType::ANALOG_INPUT, 200 + number, temp));
        let valve = &mut valves[number as usize - 1];
        *valve = motion::follow(
            *valve,
            ((ZONE_SETPOINT - temp) * 40.0).clamp(0.0, 100.0),
            VALVE_LAG,
        );
        values.push(real(
            ObjectType::ANALOG_OUTPUT,
            200 + number,
            (*valve * 10.0).round() / 10.0,
        ));
    }
    values
}

#[tokio::main]
async fn main() {
    let interface: Ipv4Addr = std::env::args()
        .nth(1)
        .and_then(|text| text.parse().ok())
        .expect("give the IP of an adapter, e.g. 192.168.1.10");
    let port: u16 = std::env::args()
        .nth(2)
        .map(|text| text.parse().expect("the port is a number"))
        .unwrap_or(PORT);
    let identity = DeviceIdentity::new(DEVICE, 42)
        .unwrap()
        .with_name("DDC_#21")
        .with_segmentation(Segmentation::NONE);
    let database = build_database_with_extra(&identity, objects()).unwrap();
    let server = BACnetServer::bip_builder()
        .interface(interface)
        .port(port)
        // bound to its own address, several simulators share one host and port
        .share_port_by_address(true)
        .broadcast_address(broadcast(interface))
        .device(identity)
        .database(database)
        .build()
        .await
        .expect("cannot start the simulated controller");
    println!("Simulated controller {DEVICE} on {interface}:{port}. Ctrl+C to stop.");
    let started = Instant::now();
    let midnight_offset = seconds_into_day();
    let mut valves = [0.0f32; ZONES as usize];
    let mut tick = tokio::time::interval(MOVE_EVERY);
    loop {
        tick.tick().await;
        let elapsed = started.elapsed();
        let step = (elapsed.as_secs() / MOVE_EVERY.as_secs()) as u32;
        for (object, value) in
            moving_values(midnight_offset + elapsed.as_secs_f32(), step, &mut valves)
        {
            let written = match object.object_type() {
                ObjectType::ANALOG_OUTPUT | ObjectType::BINARY_OUTPUT => {
                    server
                        .write_local(
                            &object,
                            PropertyIdentifier::PRESENT_VALUE,
                            None,
                            value,
                            Some(PROGRAM_PRIORITY),
                            LocalCommandSource::ServerDevice,
                        )
                        .await
                }
                _ => server.set_present_value_local(&object, value).await,
            };
            let Err(error) = written else {
                continue;
            };
            // a sensor taken out of service keeps the value written to it, as a real one does
            let out_of_service = server
                .read_local(&object, PropertyIdentifier::OUT_OF_SERVICE, None)
                .await;
            if !matches!(out_of_service, Ok(PropertyValue::Boolean(true))) {
                eprintln!("cannot move {object:?}: {error}");
            }
        }
    }
}

/// The seconds since midnight (UTC), where the day curve starts.
fn seconds_into_day() -> f32 {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    (since_epoch.as_secs() % 86_400) as f32
}
