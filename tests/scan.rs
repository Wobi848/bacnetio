mod common;

use std::time::Duration;

use bacnet_types::enums::{ObjectType, PropertyIdentifier, Segmentation};
use bacnet_types::primitives::{ObjectIdentifier, PropertyValue};
use bacnetio::waiting::{Timing, Timings};
use bacnetio::{connection, scan};
use common::{at, connect, i_am_router, simulated_device};

const WHO_IS_WAIT: Duration = Duration::from_millis(200);

#[tokio::test]
async fn finds_device_by_asking_directly_and_reads_its_details() {
    let mut device = simulated_device(1001, "AHU-01", 47910, Segmentation::NONE, Vec::new()).await;
    let connection = connect(47911).await;

    let report = scan::run(
        &connection.client,
        WHO_IS_WAIT,
        vec![at(47910), at(47912)],
        &|_| {},
    )
    .await
    .unwrap();

    connection.close().await.unwrap();
    device.stop().await.unwrap();
    assert_eq!(report.swept, 2);
    assert_eq!(report.devices.len(), 1);
    let found = &report.devices[0];
    assert_eq!(found.instance, 1001);
    assert_eq!(found.address, at(47910).into());
    assert!(!found.answered_who_is);
    assert_eq!(found.details.name.as_deref(), Some("AHU-01"));
    assert!(found.details.vendor.is_some());
    assert!(report.duplicates.is_empty());
}

#[tokio::test]
async fn reports_two_devices_with_the_same_id() {
    let mut first = simulated_device(7, "Boiler A", 47920, Segmentation::NONE, Vec::new()).await;
    let mut second = simulated_device(7, "Boiler B", 47921, Segmentation::NONE, Vec::new()).await;
    let connection = connect(47922).await;

    let report = scan::run(
        &connection.client,
        WHO_IS_WAIT,
        vec![at(47920), at(47921)],
        &|_| {},
    )
    .await
    .unwrap();

    connection.close().await.unwrap();
    first.stop().await.unwrap();
    second.stop().await.unwrap();
    assert_eq!(report.devices.len(), 2);
    assert_eq!(report.duplicates[&7].len(), 2);
}

/// The client keeps the address it heard first for an ID: a device that took the ID of one gone
/// since must still be found by the next search (field test 3 November).
#[tokio::test]
async fn a_new_search_forgets_where_an_id_was() {
    let mut before = simulated_device(7, "Before", 47913, Segmentation::NONE, Vec::new()).await;
    let connection = connect(47915).await;
    scan::run(&connection.client, WHO_IS_WAIT, vec![at(47913)], &|_| {})
        .await
        .unwrap();
    before.stop().await.unwrap();
    let mut after = simulated_device(7, "After", 47914, Segmentation::NONE, Vec::new()).await;

    let report = scan::run(&connection.client, WHO_IS_WAIT, vec![at(47914)], &|_| {})
        .await
        .unwrap();

    connection.close().await.unwrap();
    after.stop().await.unwrap();
    assert_eq!(report.devices.len(), 1);
    assert_eq!(report.devices[0].details.name.as_deref(), Some("After"));
}

/// Of two devices with one ID, requests by that ID reach the one aimed at.
#[tokio::test]
async fn requests_reach_the_device_aimed_at_among_two_with_one_id() {
    let mut first = simulated_device(7, "Boiler A", 47916, Segmentation::NONE, Vec::new()).await;
    let mut second = simulated_device(7, "Boiler B", 47917, Segmentation::NONE, Vec::new()).await;
    let connection = connect(47918).await;
    let report = scan::run(
        &connection.client,
        WHO_IS_WAIT,
        vec![at(47916), at(47917)],
        &|_| {},
    )
    .await
    .unwrap();

    let mut names = Vec::new();
    for device in &report.devices {
        scan::aim_at(&connection.client, device).await.unwrap();
        let name = connection::read_value(
            &connection.client,
            7,
            ObjectIdentifier::new(ObjectType::DEVICE, 7).unwrap(),
            PropertyIdentifier::OBJECT_NAME,
            None,
        )
        .await
        .unwrap();
        names.push((device.address, name));
    }

    connection.close().await.unwrap();
    first.stop().await.unwrap();
    second.stop().await.unwrap();
    let name = |text: &str| PropertyValue::CharacterString(text.to_string());
    assert_eq!(
        names,
        vec![
            (at(47916).into(), name("Boiler A")),
            (at(47917).into(), name("Boiler B"))
        ]
    );
}

#[tokio::test]
async fn falls_back_to_another_port_when_the_port_is_taken() {
    let _taken = std::net::UdpSocket::bind(at(47930)).unwrap();

    let connection = connect(47930).await;

    assert!(connection.port_unavailable.is_some());
    assert_eq!(connection.local_port, 0);
    connection.close().await.unwrap();
}

#[tokio::test]
async fn lists_routers_and_the_networks_behind_them() {
    let router = tokio::net::UdpSocket::bind(at(47925)).await.unwrap();
    let connection = connect(47926).await;
    let announce = async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        router
            .send_to(&i_am_router(&[5, 7]), at(47926))
            .await
            .unwrap();
    };

    let (report, ()) = tokio::join!(
        scan::run(&connection.client, WHO_IS_WAIT, Vec::new(), &|_| {}),
        announce
    );

    connection.close().await.unwrap();
    let report = report.unwrap();
    assert_eq!(report.routers.len(), 1);
    assert_eq!(report.routers[0].address, at(47925).into());
    assert_eq!(report.routers[0].networks, vec![5, 7]);
}

#[tokio::test]
async fn opens_one_device_by_its_address_with_details() {
    let mut device = simulated_device(1201, "Chiller", 47927, Segmentation::NONE, Vec::new()).await;
    let connection = connect(47928).await;

    let found = scan::find_one(&connection.client, None, at(47927)).await;
    let missing = scan::find_one(&connection.client, None, at(47929)).await;

    connection.close().await.unwrap();
    device.stop().await.unwrap();
    let found = found.unwrap();
    assert_eq!(found.instance, 1201);
    assert_eq!(found.details.name.as_deref(), Some("Chiller"));
    assert!(
        missing
            .unwrap_err()
            .to_string()
            .contains("no BACnet device answers")
    );
}

#[tokio::test]
async fn lists_only_devices_in_the_id_range() {
    let mut inside = simulated_device(1500, "Inside", 47932, Segmentation::NONE, Vec::new()).await;
    let mut outside =
        simulated_device(2500, "Outside", 47933, Segmentation::NONE, Vec::new()).await;
    let connection = connect(47934).await;

    let report = scan::run_in_range(
        &connection.client,
        WHO_IS_WAIT,
        vec![at(47932), at(47933)],
        Some((1000, 1999)),
        false,
        &|_| {},
    )
    .await
    .unwrap();

    connection.close().await.unwrap();
    inside.stop().await.unwrap();
    outside.stop().await.unwrap();
    let found: Vec<u32> = report
        .devices
        .iter()
        .map(|device| device.instance)
        .collect();
    assert_eq!(found, vec![1500]);
}

/// Another BACnet program bound to the adapter's address on the port would get the devices'
/// answers; bacnetio takes another port and says why.
#[tokio::test]
async fn a_port_taken_on_the_adapter_address_is_avoided() {
    let other_program = std::net::UdpSocket::bind(at(47940)).unwrap();
    let connection = connect(47940).await;
    let reason = connection.port_unavailable.clone();
    connection.close().await.unwrap();
    drop(other_program);
    assert_eq!(
        reason.as_deref(),
        Some("another program uses 127.0.0.1:47940")
    );
}

/// A device shows while the scan still waits for silent addresses, not only at the end.
#[tokio::test]
async fn devices_show_while_the_scan_runs() {
    let mut device = simulated_device(1301, "Early", 47944, Segmentation::NONE, Vec::new()).await;
    let connection = connect(47945).await;
    let seen = std::sync::Mutex::new(Vec::new());

    scan::run(
        &connection.client,
        WHO_IS_WAIT,
        vec![at(47944), at(47946)],
        &|progress| seen.lock().unwrap().push(progress),
    )
    .await
    .unwrap();

    connection.close().await.unwrap();
    device.stop().await.unwrap();
    let seen = seen.into_inner().unwrap();
    assert!(seen.iter().any(|progress| {
        matches!(progress.phase, scan::Phase::Sweep { asked: 1, total: 2 })
            && progress.devices.iter().any(|found| found.instance == 1301)
    }));
}

#[tokio::test]
async fn reads_every_object_list_during_the_search_when_asked() {
    let objects = || -> Vec<Box<dyn bacnet_objects::traits::BACnetObject>> {
        (1..=40)
            .map(|instance| {
                Box::new(
                    bacnet_objects::binary::BinaryValueObject::new(
                        instance,
                        format!("v{instance}"),
                    )
                    .unwrap(),
                ) as Box<dyn bacnet_objects::traits::BACnetObject>
            })
            .collect()
    };
    let mut devices = Vec::new();
    for offset in 0..6 {
        devices.push(
            simulated_device(
                100 + offset,
                "Controller",
                47960 + offset as u16,
                Segmentation::NONE,
                objects(),
            )
            .await,
        );
    }
    let connection = connect(47970).await;
    let targets = (0..6).map(|offset| at(47960 + offset)).collect();

    let report = scan::run_in_range(
        &connection.client,
        WHO_IS_WAIT,
        targets,
        None,
        true,
        &|_| {},
    )
    .await
    .unwrap();

    connection.close().await.unwrap();
    for device in &mut devices {
        device.stop().await.unwrap();
    }
    assert_eq!(report.devices.len(), 6);
    for device in &report.devices {
        // the 40 objects and the device object itself
        let list = device.objects.objects.as_ref().expect("list read");
        assert_eq!(list.len(), 41);
        assert_eq!(device.objects.total, Some(41));
        assert_eq!(device.objects.error, None);
    }
}

#[tokio::test]
async fn the_search_alone_reads_no_object_lists() {
    let mut device = simulated_device(7, "Boiler", 47972, Segmentation::NONE, Vec::new()).await;
    let connection = connect(47973).await;

    let report = scan::run(&connection.client, WHO_IS_WAIT, vec![at(47972)], &|_| {})
        .await
        .unwrap();

    connection.close().await.unwrap();
    device.stop().await.unwrap();
    assert_eq!(report.devices[0].objects, scan::ObjectList::default());
}

#[tokio::test]
async fn a_device_that_stays_silent_gets_a_reason_instead_of_a_list() {
    let connection = connect(47974).await;
    connection
        .client
        .add_device(999, &bacnetio::address::Address::from(at(47975)).mac())
        .await
        .unwrap();
    let (listed, _progress) = tokio::sync::mpsc::unbounded_channel();

    let list = scan::read_object_list(
        &connection.client,
        999,
        bacnetio::object_list::Pace::default(),
        &listed,
    )
    .await;

    connection.close().await.unwrap();
    assert!(list.error.is_some());
    assert_eq!(list.objects, None);
}

/// A BBMD on loopback with devices that only answer a Who-Is it distributes, each from a port of
/// its own with an I-Am: devices of one subnet that the client hears but cannot ask directly.
struct Talkers {
    task: tokio::task::JoinHandle<()>,
    sockets: SharedTalkers,
}

/// Device ID and socket of each device that answers.
type SharedTalkers =
    std::sync::Arc<std::sync::Mutex<Vec<(u32, std::sync::Arc<tokio::net::UdpSocket>)>>>;

impl Talkers {
    async fn start(hub_port: u16) -> Talkers {
        use std::sync::Arc;
        const REGISTER_FOREIGN_DEVICE: u8 = 0x05;
        const DISTRIBUTE_BROADCAST: u8 = 0x09;
        let hub = tokio::net::UdpSocket::bind(at(hub_port)).await.unwrap();
        let sockets = SharedTalkers::default();
        let shared = Arc::clone(&sockets);
        let task = tokio::spawn(async move {
            let mut packet = [0u8; 1500];
            loop {
                let Ok((length, client)) = hub.recv_from(&mut packet).await else {
                    return;
                };
                match packet.get(1) {
                    Some(&REGISTER_FOREIGN_DEVICE) => {
                        let _ = hub.send_to(&[0x81, 0x00, 0, 6, 0, 0], client).await;
                    }
                    // the NPDU of a Who-Is: version, control, destination, hop count, APDU
                    Some(&DISTRIBUTE_BROADCAST) if packet[..length].ends_with(&[0x10, 0x08]) => {
                        let talkers = shared.lock().unwrap().clone();
                        for (instance, socket) in talkers {
                            let _ = socket.send_to(&i_am_packet(instance), client).await;
                        }
                    }
                    _ => {}
                }
            }
        });
        Talkers { task, sockets }
    }

    /// These devices answer from now on, and no others: (device ID, port).
    async fn answer_as(&self, devices: &[(u32, u16)]) {
        let mut sockets = Vec::new();
        for &(instance, port) in devices {
            let socket = tokio::net::UdpSocket::bind(at(port)).await.unwrap();
            sockets.push((instance, std::sync::Arc::new(socket)));
        }
        *self.sockets.lock().unwrap() = sockets;
    }
}

impl Drop for Talkers {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// An I-Am as a BACnet/IP unicast, NPDU without routing.
fn i_am_packet(instance: u32) -> Vec<u8> {
    let object = (8u32 << 22) | instance;
    let mut packet = vec![0x81, 0x0A, 0x00, 0x14, 0x01, 0x00, 0x10, 0x00, 0xC4];
    packet.extend(object.to_be_bytes());
    packet.extend([0x22, 0x01, 0xE0, 0x91, 0x03, 0x21, 0x2A]);
    let length = u16::try_from(packet.len()).unwrap();
    packet[2..4].copy_from_slice(&length.to_be_bytes());
    packet
}

/// A search that only broadcasts a Who-Is through the BBMD on `hub_port`.
async fn who_is_search(connection: &connection::Connection) -> scan::ScanReport {
    scan::run(&connection.client, WHO_IS_WAIT, Vec::new(), &|_| {})
        .await
        .unwrap()
}

async fn connect_through(port: u16, bbmd: u16) -> connection::Connection {
    common::connect_via(port, Some(at(bbmd))).await.unwrap()
}

fn shown(report: &scan::ScanReport, instance: u32) -> Vec<String> {
    let mut shown: Vec<String> = report.duplicates[&instance]
        .iter()
        .map(scan::Whereabouts::shown)
        .collect();
    shown.sort();
    shown
}

/// Two devices of one subnet answer the Who-Is with one ID: the client keeps the first and drops
/// the other as a collision, and the search used to say nothing.
#[tokio::test]
async fn two_devices_answering_who_is_with_one_id_are_told() {
    let talkers = Talkers::start(48500).await;
    talkers.answer_as(&[(7, 48501), (7, 48502)]).await;
    let connection = connect_through(48503, 48500).await;

    let report = who_is_search(&connection).await;

    connection.close().await.unwrap();
    assert_eq!(report.devices.len(), 2);
    assert_eq!(shown(&report, 7), ["127.0.0.1:48501", "127.0.0.1:48502"]);
}

/// A third device with the ID is named too, and a device with a unique ID is no duplicate.
#[tokio::test]
async fn every_address_of_a_shared_id_is_named() {
    let talkers = Talkers::start(48504).await;
    talkers
        .answer_as(&[(7, 48505), (7, 48506), (7, 48507), (8, 48508)])
        .await;
    let connection = connect_through(48509, 48504).await;

    let report = who_is_search(&connection).await;

    connection.close().await.unwrap();
    assert_eq!(report.devices.len(), 4);
    assert_eq!(report.duplicates.len(), 1);
    assert_eq!(shown(&report, 7).len(), 3);
}

/// Many answers with one ID in a burst: the client's channel of collisions holds 64. The devices
/// do not answer reads, so the search waits briefly for their names.
#[tokio::test]
async fn a_burst_of_answers_with_one_id_loses_none() {
    const FIRST_PORT: u16 = 48600;
    const COUNT: u16 = 150;
    let talkers = Talkers::start(48510).await;
    let devices: Vec<(u32, u16)> = (0..COUNT).map(|n| (7, FIRST_PORT + n)).collect();
    talkers.answer_as(&devices).await;
    let impatient = Timings {
        search: Timing {
            timeout_ms: Some(200),
            retries: Some(0),
        },
        ..Timings::default()
    };
    let endpoint = connection::Endpoint {
        interface: common::LOOPBACK,
        broadcast: std::net::Ipv4Addr::new(127, 255, 255, 255),
        port: 48511,
        bbmd: Some(at(48510)),
    };
    let connection = connection::open(&endpoint, impatient).await.unwrap();

    let report = who_is_search(&connection).await;

    connection.close().await.unwrap();
    assert_eq!(report.devices.len(), usize::from(COUNT));
    assert_eq!(report.duplicates[&7].len(), usize::from(COUNT));
}

/// A device that took another address between two searches is one device, not two.
#[tokio::test]
async fn a_device_that_moved_between_two_searches_is_no_duplicate() {
    let talkers = Talkers::start(48512).await;
    talkers.answer_as(&[(7, 48513)]).await;
    let connection = connect_through(48514, 48512).await;
    who_is_search(&connection).await;
    talkers.answer_as(&[(7, 48515)]).await;

    let report = who_is_search(&connection).await;

    connection.close().await.unwrap();
    assert_eq!(report.devices.len(), 1);
    assert_eq!(report.devices[0].address, at(48515).into());
    assert!(report.duplicates.is_empty());
}

/// The second search tells of the pair again, not only the first.
#[tokio::test]
async fn a_second_search_tells_of_the_pair_again() {
    let talkers = Talkers::start(48516).await;
    talkers.answer_as(&[(7, 48517), (7, 48518)]).await;
    let connection = connect_through(48519, 48516).await;
    who_is_search(&connection).await;

    let report = who_is_search(&connection).await;

    connection.close().await.unwrap();
    assert_eq!(shown(&report, 7), ["127.0.0.1:48517", "127.0.0.1:48518"]);
}

/// One device answers the Who-Is, the other only when asked directly: it is on the list from the
/// sweep, the pair is told.
#[tokio::test]
async fn one_answering_who_is_and_one_only_when_asked_is_told() {
    let talkers = Talkers::start(48520).await;
    talkers.answer_as(&[(7, 48521)]).await;
    let mut asked = simulated_device(7, "Asked", 48522, Segmentation::NONE, Vec::new()).await;
    let connection = connect_through(48523, 48520).await;

    let report = scan::run(&connection.client, WHO_IS_WAIT, vec![at(48522)], &|_| {})
        .await
        .unwrap();

    connection.close().await.unwrap();
    asked.stop().await.unwrap();
    assert_eq!(shown(&report, 7), ["127.0.0.1:48521", "127.0.0.1:48522"]);
}

fn behind(network: u16, station: u8, instance: u32) -> common::Behind {
    common::Behind {
        network,
        station,
        instance,
    }
}

/// Two devices with one ID behind one router, at two stations: the note names both with network
/// and MAC.
#[tokio::test]
async fn two_devices_with_one_id_behind_one_router_are_told() {
    let _router = common::simulated_router(
        48524,
        vec![behind(132, 3, 4_194_000), behind(132, 9, 4_194_000)],
    )
    .await;
    let connection = connect_through(48525, 48524).await;

    let report = who_is_search(&connection).await;

    connection.close().await.unwrap();
    assert_eq!(report.devices.len(), 2);
    assert_eq!(
        shown(&report, 4_194_000),
        [
            "127.0.0.1:48524 → 132:MS/TP 3",
            "127.0.0.1:48524 → 132:MS/TP 9"
        ]
    );
}

/// The same station of one network number behind two routers is one network with two ways in, no
/// two devices: no `duplicate_id`, but a note that the network is reached through two routers.
#[tokio::test]
async fn one_station_behind_two_routers_is_a_shared_network_not_two_devices() {
    let _first = common::answering_router(48526, vec![behind(42, 18, 4201)], vec![48527]).await;
    let _second = common::answering_router(48527, vec![behind(42, 18, 4201)], Vec::new()).await;
    let connection = connect_through(48528, 48526).await;

    let report = who_is_search(&connection).await;

    connection.close().await.unwrap();
    assert_eq!(report.devices.len(), 2);
    assert!(report.duplicates.is_empty());
    let context = bacnetio::diagnosis::Context {
        sweep: bacnetio::diagnosis::Sweep::Done,
        link_local: false,
        port_unavailable: None,
        virtual_adapter: false,
        instances: None,
    };
    let notes = bacnetio::diagnosis::notes(&report, &context);
    assert!(notes.iter().any(|note| matches!(
        note,
        bacnetio::diagnosis::Note::NetworkShared {
            network: 42,
            count: 2,
            ..
        }
    )));
}

/// A device of the simulated plant at its own loopback address, so that two of them can share a
/// port, as devices of one subnet do; its valve rests at `rests_at` percent.
async fn valve_at(
    ip: std::net::Ipv4Addr,
    port: u16,
    instance: u32,
    rests_at: f32,
) -> bacnet_server::server::BACnetServer<bacnet_transport::bip::BipTransport> {
    use bacnet_objects::analog::AnalogOutputObject;
    use bacnet_objects::device_identity::{DeviceIdentity, build_database_with_extra};
    use bacnet_types::enums::EngineeringUnits;
    let mut valve = AnalogOutputObject::new(1, "Heating valve", EngineeringUnits::PERCENT).unwrap();
    valve.set_relinquish_default(rests_at).unwrap();
    let identity = DeviceIdentity::new(instance, 42)
        .unwrap()
        .with_name(format!("Valve at {ip}"));
    let database = build_database_with_extra(&identity, vec![Box::new(valve)]).unwrap();
    bacnet_server::server::BACnetServer::bip_builder()
        .interface(ip)
        .port(port)
        // bound to its own address, the devices and the client share one port
        .share_port_by_address(true)
        .broadcast_address(std::net::Ipv4Addr::new(127, 255, 255, 255))
        .device(identity)
        .database(database)
        .build()
        .await
        .unwrap()
}

/// What the device at `ip` holds in its valve, read by a client of its own.
async fn valve_of(ip: std::net::Ipv4Addr, port: u16, client_port: u16) -> String {
    let connection = connect(client_port).await;
    let address = std::net::SocketAddrV4::new(ip, port);
    let instance = scan::locate(&connection.client, None, Some(address.into()), WHO_IS_WAIT)
        .await
        .unwrap();
    let value = connection::read_value(
        &connection.client,
        instance,
        ObjectIdentifier::new(ObjectType::ANALOG_OUTPUT, 1).unwrap(),
        PropertyIdentifier::PRESENT_VALUE,
        None,
    )
    .await
    .unwrap();
    connection.close().await.unwrap();
    format!("{value:?}")
}

async fn present_value(state: &std::sync::Arc<bacnetio::server::AppState>) -> String {
    let (status, valve) = common::call(
        state,
        axum::http::Method::GET,
        "/api/devices/7/objects/1/1",
        "",
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::OK, "{valve}");
    valve["value"].as_str().unwrap_or_default().to_string()
}

/// Of two devices with one ID the page reads, writes and reads again one and the same, after the
/// search, after a write and after a second search; the other is never written.
#[tokio::test]
async fn reading_and_writing_reach_the_same_device_of_two_with_one_id() {
    use axum::http::{Method, StatusCode};
    const PORT: u16 = 48540;
    let (first_ip, second_ip) = (
        std::net::Ipv4Addr::new(127, 0, 7, 1),
        std::net::Ipv4Addr::new(127, 0, 7, 2),
    );
    let mut first = valve_at(first_ip, PORT, 7, 10.0).await;
    let mut second = valve_at(second_ip, PORT, 7, 20.0).await;
    let state = common::on_loopback();
    let request = serde_json::json!({
        "interface": "127.0.0.1", "port": PORT, "sweep": true, "subnet": "127.0.7.0/24"
    })
    .to_string();

    let found = common::search(&state, &request).await;
    let rows = found["devices"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{found}");
    // the first row is the device that is read and written
    assert_eq!(rows[0]["address"], format!("127.0.7.1:{PORT}"));
    assert_eq!(rows[0]["name"], "Valve at 127.0.7.1", "{found}");
    assert_eq!(present_value(&state).await, "10 %");

    for (round, value) in ["55", "65"].into_iter().enumerate() {
        let body = serde_json::json!({ "value": value, "priority": 8 }).to_string();
        let (status, written) = common::call(
            &state,
            Method::POST,
            "/api/devices/7/objects/1/1/write",
            &body,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{written}");
        assert_eq!(present_value(&state).await, format!("{value} %"));
        if round == 0 {
            common::search(&state, &request).await;
        }
    }

    let held_first = valve_of(first_ip, PORT, 48541).await;
    let held_second = valve_of(second_ip, PORT, 48542).await;
    first.stop().await.unwrap();
    second.stop().await.unwrap();
    assert!(held_first.contains("65"), "{held_first}");
    assert!(held_second.contains("20"), "{held_second}");
}

/// Only one device is listed, and since then the client learned another one under its ID: a write
/// goes to the one the page shows.
#[tokio::test]
async fn a_write_goes_to_the_listed_device_when_another_took_its_id() {
    use axum::http::{Method, StatusCode};
    const PORT: u16 = 48545;
    let (listed_ip, other_ip) = (
        std::net::Ipv4Addr::new(127, 0, 8, 1),
        std::net::Ipv4Addr::new(127, 0, 8, 2),
    );
    let mut listed = valve_at(listed_ip, PORT, 7, 10.0).await;
    let state = common::on_loopback();
    let request = serde_json::json!({
        "interface": "127.0.0.1", "port": PORT, "sweep": true, "subnet": "127.0.8.0/24"
    })
    .to_string();
    let found = common::search(&state, &request).await;
    assert_eq!(found["devices"].as_array().unwrap().len(), 1, "{found}");

    let mut other = valve_at(other_ip, PORT, 7, 20.0).await;
    let address: bacnetio::address::Address = std::net::SocketAddrV4::new(other_ip, PORT).into();
    let client = state.client().await.ok().unwrap();
    client.add_device(7, &address.mac()).await.unwrap();
    drop(client);
    let body = serde_json::json!({ "value": "55", "priority": 8 }).to_string();
    let (status, written) = common::call(
        &state,
        Method::POST,
        "/api/devices/7/objects/1/1/write",
        &body,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{written}");

    let held_listed = valve_of(listed_ip, PORT, 48546).await;
    let held_other = valve_of(other_ip, PORT, 48547).await;
    listed.stop().await.unwrap();
    other.stop().await.unwrap();
    assert!(held_listed.contains("55"), "{held_listed}");
    assert!(held_other.contains("20"), "{held_other}");
}
