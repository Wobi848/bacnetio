//! Reading a device as the field test of 15 December 2026 asked for: requests that fit in one
//! answer of the device even where it segments, the size that worked remembered for the device,
//! the object list in one piece also on MS/TP, and an entry without an answer asked again at the
//! end instead of ending the device.

mod common;

use std::sync::Mutex;
use std::sync::atomic::Ordering;

use bacnet_objects::analog::AnalogInputObject;
use bacnet_objects::traits::BACnetObject;
use bacnet_types::constructed::{PropertyReference, ReadAccessSpecification};
use bacnet_types::enums::{EngineeringUnits, ObjectType, PropertyIdentifier, Segmentation};
use bacnet_types::primitives::ObjectIdentifier;
use bacnetio::connection::Client;
use bacnetio::object;
use bacnetio::object_list::{Pace, Partial};
use bacnetio::observe::{Event, Request};
use bacnetio::points::{self, DeviceReading, ReadNote};
use bacnetio::precedence::Precedence;
use common::{Losing, breaking_link, impatient, picky_link, simulated_device_taking};

/// Thirteen sensors and the device object: fourteen entries, as device 20 of the field test.
const SENSORS: u32 = 13;
const ENTRIES: usize = SENSORS as usize + 1;
/// An MS/TP device's answer size, as device 20 of the field test.
const MSTP_APDU: u16 = 480;
const SMALLEST_APDU: u16 = 50;
const ETHERNET_APDU: u16 = 1476;

fn sensors() -> Vec<Box<dyn BACnetObject>> {
    (0..SENSORS)
        .map(|instance| {
            Box::new(
                AnalogInputObject::new(
                    instance,
                    format!("Sensor {instance}"),
                    EngineeringUnits::DEGREES_CELSIUS,
                )
                .unwrap(),
            ) as Box<dyn BACnetObject>
        })
        .collect()
}

/// Reads the device as the server does, small on MS/TP or not, with every request made.
async fn read(
    client: &Client,
    device: u32,
    list: &mut Partial,
    small: bool,
) -> (anyhow::Result<DeviceReading>, Vec<Request>) {
    let requests = Mutex::new(Vec::new());
    let pace = Pace {
        small,
        ..Pace::default()
    };
    let reading = points::read_device_observed(
        client,
        device,
        list,
        pace,
        &|event| {
            if let Event::Request(request) = event {
                requests.lock().unwrap().push(request);
            }
        },
        &Precedence::default(),
    )
    .await;
    (reading, requests.into_inner().unwrap())
}

fn failed(requests: &[Request]) -> Vec<&Request> {
    requests
        .iter()
        .filter(|request| request.failed.is_some())
        .collect()
}

/// A Complex-ACK sent in segments: BVLC (4 octets) and a local NPDU (2) before the APDU.
fn segmented_answer() -> Losing {
    const SEGMENTED_COMPLEX_ACK: u8 = 0x38;
    Box::new(|_, packet| {
        packet
            .get(6)
            .is_some_and(|apdu| apdu & 0xF8 == SEGMENTED_COMPLEX_ACK)
    })
}

/// A ReadProperty of object-list[`index`]: property 76 (context tag 1), array index (tag 2) last.
fn entry_request(index: u8) -> impl Fn(&[u8]) -> bool {
    move |packet: &[u8]| packet.ends_with(&[0x19, 0x4C, 0x29, index])
}

/// A ReadPropertyMultiple (service 14) that names analog-input `instance`: object identifier
/// (context tag 0).
fn asks_multiple_of_sensor(packet: &[u8], instance: u8) -> bool {
    packet.get(9) == Some(&14)
        && packet
            .windows(5)
            .any(|bytes| bytes == [0x0C, 0, 0, 0, instance])
}

fn passes() -> Losing {
    Box::new(|_, _| false)
}

/// Device 20 of the field test: 480 octets with segmentation, but a ReadPropertyMultiple whose
/// answer needs segments never gets one. The reading asks what fits in one answer from the start,
/// and not one request waits for a timeout.
#[tokio::test]
async fn a_device_that_segments_is_asked_what_fits_in_one_answer() {
    const DEVICE: u32 = 2801;
    let _device = simulated_device_taking(
        DEVICE,
        "Controller 1",
        45_100,
        Segmentation::BOTH,
        MSTP_APDU,
        sensors(),
    )
    .await;
    picky_link(45_101, 45_100, passes(), segmented_answer()).await;
    let connection = impatient(45_102, DEVICE, 45_101).await;
    let client = &connection.client;
    // the plant's behaviour: every object in one request gets no answer
    let all = (0..SENSORS)
        .map(|instance| ReadAccessSpecification {
            object_identifier: ObjectIdentifier::new(ObjectType::ANALOG_INPUT, instance).unwrap(),
            list_of_property_references: [
                PropertyIdentifier::OBJECT_NAME,
                PropertyIdentifier::PRESENT_VALUE,
                PropertyIdentifier::UNITS,
                PropertyIdentifier::STATUS_FLAGS,
            ]
            .into_iter()
            .map(|property_identifier| PropertyReference {
                property_identifier,
                property_array_index: None,
            })
            .collect(),
        })
        .collect();
    assert!(
        client
            .read_property_multiple_from_device(DEVICE, all)
            .await
            .is_err()
    );

    let (reading, requests) = read(client, DEVICE, &mut Partial::default(), false).await;

    connection.close().await.unwrap();
    let reading = reading.unwrap();
    assert!(failed(&requests).is_empty(), "{requests:#?}");
    assert_eq!(reading.points.len(), ENTRIES);
    assert!(reading.points.iter().all(|point| point.name.is_some()));
}

/// Larger requests than the device answers are halved; the size that worked is where the next
/// reading of the device starts, without waiting for the same timeouts again.
#[tokio::test]
async fn the_size_that_worked_is_where_the_next_reading_starts() {
    const DEVICE: u32 = 2802;
    const LONGEST_ANSWER: usize = 300;
    let _device = simulated_device_taking(
        DEVICE,
        "Controller 2",
        45_110,
        Segmentation::NONE,
        ETHERNET_APDU,
        sensors(),
    )
    .await;
    picky_link(
        45_111,
        45_110,
        passes(),
        Box::new(|_, packet| packet.len() > LONGEST_ANSWER),
    )
    .await;
    let connection = impatient(45_112, DEVICE, 45_111).await;

    let (first, first_requests) =
        read(&connection.client, DEVICE, &mut Partial::default(), false).await;
    let (second, second_requests) =
        read(&connection.client, DEVICE, &mut Partial::default(), false).await;

    connection.close().await.unwrap();
    assert!(!failed(&first_requests).is_empty(), "{first_requests:#?}");
    assert!(failed(&second_requests).is_empty(), "{second_requests:#?}");
    for reading in [first.unwrap(), second.unwrap()] {
        assert_eq!(reading.points.len(), ENTRIES);
        assert!(reading.points.iter().all(|point| point.name.is_some()));
    }
}

/// One object that gets no answer in a ReadPropertyMultiple, not even alone, is read by itself and
/// says nothing about the size of requests: the next readings ask as many objects as the first.
#[tokio::test]
async fn one_unreadable_object_does_not_shrink_the_requests() {
    const DEVICE: u32 = 2806;
    let _device = simulated_device_taking(
        DEVICE,
        "Controller 6",
        45_150,
        Segmentation::NONE,
        ETHERNET_APDU,
        sensors(),
    )
    .await;
    picky_link(
        45_151,
        45_150,
        Box::new(|_, packet| asks_multiple_of_sensor(packet, 5)),
        passes(),
    )
    .await;
    let connection = impatient(45_152, DEVICE, 45_151).await;

    let mut first_sizes = Vec::new();
    // twice would rule a size out for good
    for _ in 0..3 {
        let (reading, requests) =
            read(&connection.client, DEVICE, &mut Partial::default(), false).await;
        let reading = reading.unwrap();
        assert!(reading.points.iter().all(|point| point.name.is_some()));
        assert_eq!(reading.notes, []);
        first_sizes.push(
            requests
                .iter()
                .map(|request| request.what.clone())
                .find(|what| {
                    what.starts_with("ReadPropertyMultiple, ") && what.ends_with(" objects")
                })
                .unwrap(),
        );
    }

    connection.close().await.unwrap();
    assert_ne!(first_sizes[0], "ReadPropertyMultiple, 1 objects");
    assert!(
        first_sizes.iter().all(|size| *size == first_sizes[0]),
        "{first_sizes:?}"
    );
}

/// Device 20 over MS/TP: the whole object list in one read, in segments, instead of entry by entry.
#[tokio::test]
async fn on_mstp_the_list_of_a_segmenting_device_comes_in_one_piece() {
    const DEVICE: u32 = 2803;
    let _device = simulated_device_taking(
        DEVICE,
        "Controller 3",
        45_120,
        Segmentation::BOTH,
        SMALLEST_APDU,
        sensors(),
    )
    .await;
    picky_link(45_121, 45_120, passes(), passes()).await;
    let connection = impatient(45_122, DEVICE, 45_121).await;
    let mut list = Partial::default();

    let (reading, requests) = read(&connection.client, DEVICE, &mut list, true).await;

    connection.close().await.unwrap();
    reading.unwrap();
    assert!(list.is_complete());
    assert!(!list.in_parts);
    assert!(
        requests
            .iter()
            .any(|request| request.what == "ReadProperty object-list"),
        "{requests:#?}"
    );
    assert!(
        !requests
            .iter()
            .any(|request| request.what.starts_with("ReadProperty object-list[1]")),
        "{requests:#?}"
    );
}

/// An entry that gets no answer once is asked again at the end; the device is read whole.
#[tokio::test]
async fn an_entry_without_an_answer_is_asked_again_at_the_end() {
    const DEVICE: u32 = 2804;
    let _device = simulated_device_taking(
        DEVICE,
        "Controller 4",
        45_130,
        Segmentation::NONE,
        SMALLEST_APDU,
        sensors(),
    )
    .await;
    let lost_once = std::sync::atomic::AtomicBool::new(false);
    let second = entry_request(2);
    picky_link(
        45_131,
        45_130,
        Box::new(move |_, packet| {
            second(packet) && !lost_once.swap(true, std::sync::atomic::Ordering::SeqCst)
        }),
        passes(),
    )
    .await;
    let connection = impatient(45_132, DEVICE, 45_131).await;
    let mut list = Partial::default();

    let (reading, requests) = read(&connection.client, DEVICE, &mut list, true).await;

    connection.close().await.unwrap();
    let reading = reading.unwrap();
    assert!(list.is_complete(), "{list:?}");
    assert_eq!(reading.points.len(), ENTRIES);
    let asked: Vec<_> = requests
        .iter()
        .filter(|request| request.what.starts_with("ReadProperty object-list["))
        .map(|request| (request.what.as_str(), request.failed.is_some()))
        .collect();
    assert_eq!(asked[2], ("ReadProperty object-list[2]", true), "{asked:?}");
    assert_eq!(
        asked.last(),
        Some(&("ReadProperty object-list[2]", false)),
        "{asked:?}"
    );
    let unique: std::collections::HashSet<_> = list.objects.iter().collect();
    assert_eq!(unique.len(), ENTRIES);
    // the entry asked again lands in its place
    assert_eq!(list.objects[1].object_type(), ObjectType::ANALOG_INPUT);
}

/// An entry that never answers leaves a gap: the other objects are read, the reading says how many
/// entries are missing, and the list keeps the gap for the next reading to ask again.
#[tokio::test]
async fn an_entry_that_never_answers_does_not_end_the_device() {
    const DEVICE: u32 = 2805;
    let _device = simulated_device_taking(
        DEVICE,
        "Controller 5",
        45_140,
        Segmentation::NONE,
        SMALLEST_APDU,
        sensors(),
    )
    .await;
    let second = entry_request(2);
    picky_link(
        45_141,
        45_140,
        Box::new(move |_, packet| second(packet)),
        passes(),
    )
    .await;
    let connection = impatient(45_142, DEVICE, 45_141).await;
    let mut list = Partial::default();

    let (reading, _) = read(&connection.client, DEVICE, &mut list, true).await;

    connection.close().await.unwrap();
    let reading = reading.unwrap();
    assert_eq!(list.missing, vec![2]);
    assert!(list.has_gaps());
    assert_eq!(reading.points.len(), ENTRIES - 1);
    assert!(
        reading
            .notes
            .contains(&ReadNote::ObjectListGaps { missing: 1 }),
        "{:?}",
        reading.notes
    );
    assert!(reading.points.iter().all(|point| point.name.is_some()));
}

fn sensor_ids() -> Vec<ObjectIdentifier> {
    (0..SENSORS)
        .map(|instance| ObjectIdentifier::new(ObjectType::ANALOG_INPUT, instance).unwrap())
        .collect()
}

/// Live values of a device that went off: two unanswered requests tell it, not one for each size of
/// request and each object; and the next round reads again once the device is back.
#[tokio::test]
async fn a_silent_device_is_told_after_two_requests_of_a_live_round() {
    const DEVICE: u32 = 2807;
    let _device = simulated_device_taking(
        DEVICE,
        "Controller 7",
        45_160,
        Segmentation::NONE,
        ETHERNET_APDU,
        sensors(),
    )
    .await;
    let (requests, cut) = breaking_link(45_161, 45_160).await;
    let connection = impatient(45_162, DEVICE, 45_161).await;

    cut.store(true, Ordering::SeqCst);
    let silent = points::read_again(&connection.client, DEVICE, sensor_ids()).await;
    let asked = requests.load(Ordering::SeqCst);
    cut.store(false, Ordering::SeqCst);
    let back = points::read_again(&connection.client, DEVICE, sensor_ids()).await;

    connection.close().await.unwrap();
    assert_eq!(asked, 2);
    assert_eq!(silent.len(), SENSORS as usize);
    assert!(silent.iter().all(|point| point.error.is_some()));
    assert!(back.iter().all(|point| point.name.is_some()));
}

/// A device that leaves every ReadPropertyMultiple unanswered is slow to read, not silent: its live
/// values are still read, one by one.
#[tokio::test]
async fn a_device_that_ignores_read_property_multiple_still_gives_live_values() {
    const DEVICE: u32 = 2808;
    const READ_PROPERTY_MULTIPLE: u8 = 14;
    let _device = simulated_device_taking(
        DEVICE,
        "Controller 8",
        45_170,
        Segmentation::NONE,
        ETHERNET_APDU,
        sensors(),
    )
    .await;
    picky_link(
        45_171,
        45_170,
        Box::new(|_, packet| packet.get(9) == Some(&READ_PROPERTY_MULTIPLE)),
        passes(),
    )
    .await;
    let connection = impatient(45_172, DEVICE, 45_171).await;

    let live = points::read_again(&connection.client, DEVICE, sensor_ids()).await;

    connection.close().await.unwrap();
    assert!(live.iter().all(|point| point.value.is_some()));
}

/// The details of an object of a device that went off: two unanswered requests tell it, not one more
/// for each of the common properties.
#[tokio::test]
async fn the_details_of_a_silent_device_take_two_requests() {
    const DEVICE: u32 = 2809;
    let _device = simulated_device_taking(
        DEVICE,
        "Controller 9",
        45_180,
        Segmentation::NONE,
        ETHERNET_APDU,
        sensors(),
    )
    .await;
    let (requests, cut) = breaking_link(45_181, 45_180).await;
    let connection = impatient(45_182, DEVICE, 45_181).await;

    cut.store(true, Ordering::SeqCst);
    let silent = object::read_properties(&connection.client, DEVICE, sensor_ids()[0]).await;
    let asked = requests.load(Ordering::SeqCst);

    connection.close().await.unwrap();
    assert_eq!(asked, 2);
    assert!(silent.len() > 1, "the properties are listed as unread");
    assert!(silent.iter().all(|reading| {
        matches!(&reading.values, Err(reason) if reason.starts_with("no answer"))
    }));
}

/// Without an answer to ReadPropertyMultiple alone, every common property is still read one by one.
#[tokio::test]
async fn the_details_are_read_one_by_one_where_read_property_multiple_gets_no_answer() {
    const DEVICE: u32 = 2810;
    const READ_PROPERTY_MULTIPLE: u8 = 14;
    let _device = simulated_device_taking(
        DEVICE,
        "Controller 10",
        45_190,
        Segmentation::NONE,
        ETHERNET_APDU,
        sensors(),
    )
    .await;
    picky_link(
        45_191,
        45_190,
        Box::new(|_, packet| packet.get(9) == Some(&READ_PROPERTY_MULTIPLE)),
        passes(),
    )
    .await;
    let connection = impatient(45_192, DEVICE, 45_191).await;

    let details = object::read_properties(&connection.client, DEVICE, sensor_ids()[0]).await;

    connection.close().await.unwrap();
    for property in [
        PropertyIdentifier::OBJECT_NAME,
        PropertyIdentifier::PRESENT_VALUE,
        PropertyIdentifier::UNITS,
    ] {
        assert!(
            details
                .iter()
                .any(|reading| reading.property == property && reading.values.is_ok())
        );
    }
}
