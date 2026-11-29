//! Scanning a device's object list on its own: small from the start on slow links, a pause between
//! requests, and going on at the last entry after the device stopped answering part way (field
//! report 2026-11-26: object lists on an MS/TP trunk at 9600 baud stopped at 97 and 93 of 118).

mod common;

use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use bacnet_objects::analog::AnalogInputObject;
use bacnet_objects::traits::BACnetObject;
use bacnet_types::enums::{EngineeringUnits, Segmentation};
use bacnetio::address::Address;
use bacnetio::limits::Limits;
use bacnetio::object_list::{self, Pace, Partial};
use bacnetio::observe::Event;
use bacnetio::scan;
use bacnetio::waiting::{Timing, Timings};
use common::{at, simulated_device};

/// Twelve sensors and the device object.
const ENTRIES: u32 = 13;
/// Entries read before the link breaks.
const BEFORE_BREAK: usize = 5;

fn sensors() -> Vec<Box<dyn BACnetObject>> {
    (0..ENTRIES - 1)
        .map(|instance| {
            Box::new(
                AnalogInputObject::new(
                    instance,
                    format!("Sensor {instance}"),
                    EngineeringUnits::PERCENT,
                )
                .unwrap(),
            ) as Box<dyn BACnetObject>
        })
        .collect()
}

/// A client that gives up on `device` after half a second, so a broken link fails fast.
async fn impatient(port: u16, device: u32, link: u16) -> bacnetio::connection::Connection {
    let mut timings = Timings::default();
    timings.devices.insert(
        device,
        Timing {
            timeout_ms: Some(500),
            retries: Some(0),
        },
    );
    let connection = common::connect_waiting(port, timings).await;
    connection
        .client
        .add_device(device, &Address::Ip(at(link)).mac())
        .await
        .unwrap();
    connection
}

#[tokio::test]
async fn a_list_that_stopped_part_way_goes_on_at_its_last_entry() {
    const DEVICE: u32 = 2701;
    let _device = simulated_device(DEVICE, "Room 1", 48_050, Segmentation::NONE, sensors()).await;
    let (requests, cut) = common::breaking_link(48_051, 48_050).await;
    let connection = impatient(48_052, DEVICE, 48_051).await;
    let small = Pace {
        small: true,
        ..Pace::default()
    };
    let asked = Mutex::new(Vec::new());
    let observe = |event: Event<'_>| match event {
        Event::Listed { read, .. } if read == BEFORE_BREAK => cut.store(true, Ordering::SeqCst),
        Event::Request(request) => asked.lock().unwrap().push(request.what),
        _ => {}
    };

    let mut list = Partial::default();
    let first = object_list::read_on(
        &connection.client,
        DEVICE,
        Limits::ASSUMED,
        small,
        &mut list,
        &observe,
    )
    .await;
    assert!(first.is_err(), "the broken link fails the list");
    assert_eq!(list.count, Some(ENTRIES));
    assert_eq!(list.objects.len(), BEFORE_BREAK);
    // small from the start: no request for the whole list, though the limits allow segments
    assert!(
        !asked
            .lock()
            .unwrap()
            .iter()
            .any(|what| what == "ReadProperty object-list"),
        "{asked:?}"
    );

    cut.store(false, Ordering::SeqCst);
    let before = requests.load(Ordering::SeqCst);
    asked.lock().unwrap().clear();
    let paced = Pace {
        pause: Duration::from_millis(50),
        ..small
    };
    let started = Instant::now();
    object_list::read_on(
        &connection.client,
        DEVICE,
        Limits::ASSUMED,
        paced,
        &mut list,
        &|event| {
            if let Event::Request(request) = event {
                asked.lock().unwrap().push(request.what);
            }
        },
    )
    .await
    .unwrap();

    connection.close().await.unwrap();
    assert!(list.is_complete());
    let rest = ENTRIES as usize - BEFORE_BREAK;
    assert_eq!(requests.load(Ordering::SeqCst) - before, rest);
    assert_eq!(
        asked.lock().unwrap().first().map(String::as_str),
        Some("ReadProperty object-list[6]")
    );
    assert!(started.elapsed() >= Duration::from_millis(50) * rest as u32);
    let unique: std::collections::HashSet<_> = list.objects.iter().collect();
    assert_eq!(unique.len(), ENTRIES as usize);
}

/// The search keeps what it read of a list that stopped, for the device list and for going on.
#[tokio::test]
async fn the_search_keeps_a_list_that_stopped_part_way() {
    const DEVICE: u32 = 2702;
    let _device = simulated_device(DEVICE, "Room 2", 48_060, Segmentation::NONE, sensors()).await;
    let (_, cut) = common::breaking_link(48_061, 48_060).await;
    let connection = impatient(48_062, DEVICE, 48_061).await;
    let (listed, mut progress) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Some((_, read, _)) = progress.recv().await {
            if read >= BEFORE_BREAK {
                cut.store(true, Ordering::SeqCst);
            }
        }
    });
    let small = Pace {
        small: true,
        ..Pace::default()
    };

    let list = scan::read_object_list(&connection.client, DEVICE, small, &listed).await;

    connection.close().await.unwrap();
    assert!(list.error.is_some());
    assert_eq!(list.objects, None);
    assert_eq!(list.total, Some(ENTRIES as usize));
    assert!(list.partial.len() >= BEFORE_BREAK, "{:?}", list.partial);
    assert_eq!(list.read, list.partial.len());
    let known = list.known();
    assert_eq!(known.count, Some(ENTRIES));
    assert_eq!(known.objects, list.partial);
}
