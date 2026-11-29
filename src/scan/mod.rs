//! Finding devices: a Who-Is broadcast first, then each address of the subnet asked directly.
//! Direct questions get through a firewall that drops broadcast answers (concept section 7.4).

use std::collections::BTreeMap;
use std::net::SocketAddrV4;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use bacnet_client::client::DiscoveredRouter;
use bacnet_client::discovery::{DiscoveredDevice, RoutedDeviceConfig};
use bacnet_services::who_is::DeviceInstanceRange;
use std::future::Future;
use tokio::sync::{Semaphore, mpsc};
use tokio::task::JoinSet;

use bacnet_types::primitives::ObjectIdentifier;

use crate::address::Address;
use crate::connection::Client;

/// Highest device instance a device can have; the next one is the wildcard.
pub const MAX_INSTANCE: u32 = 4_194_302;
/// Parallel reads of device details; small controllers and routers get few at a time.
const DETAILS_PARALLEL: usize = 8;
/// Parallel reads of object lists, apart from the details so that names never wait for a long list.
pub const LISTS_PARALLEL: usize = 8;
/// How long to wait for answers to Who-Is.
pub const DEFAULT_WHO_IS_WAIT: Duration = Duration::from_secs(3);
/// How often a running scan looks for new answers to Who-Is.
const LIVE_POLL: Duration = Duration::from_millis(200);

mod details;
mod live;
mod locate;
mod objects;
mod reach;
mod sweep;
pub use reach::{Reach, Search, networks_text, parse_networks};
pub use sweep::WILDCARD_INSTANCE;

use live::Live;
pub use locate::{aim_at, ask_again, find_one, find_routed, locate, parse_station};
pub use objects::{Bus, mstp_bus, pace_of, read_object_list};

/// Where a device behind a BACnet router sits.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteStation {
    pub network: u16,
    pub mac: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Details {
    pub name: Option<String>,
    pub vendor: Option<String>,
    pub model: Option<String>,
    /// Why some details could not be read.
    pub error: Option<String>,
    /// No request for them got any answer.
    pub unanswered: bool,
}

/// A device's object list as far as the search has read it: identifiers only, no names or values.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ObjectList {
    /// Entries known so far, and all of them once the device told.
    pub read: usize,
    pub total: Option<usize>,
    /// The whole list when it is read.
    pub objects: Option<Vec<ObjectIdentifier>>,
    /// It had to be read in parts, which the reading of the points reports.
    pub in_parts: bool,
    /// Why it could not be read. The search goes on without it.
    pub error: Option<String>,
    /// The entries of a list that stopped part way, for going on where it stopped.
    pub partial: Vec<ObjectIdentifier>,
    /// It failed without any answer to a request for it.
    pub silent: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub instance: u32,
    /// The device itself, or the router in front of it.
    pub address: Address,
    pub remote: Option<RemoteStation>,
    pub answered_who_is: bool,
    pub details: Details,
    pub objects: ObjectList,
}

/// A BACnet router on the local network and the networks it reaches.
#[derive(Debug, Clone, PartialEq)]
pub struct Router {
    pub address: Address,
    pub networks: Vec<u16>,
}

#[derive(Debug, Default)]
pub struct ScanReport {
    pub swept: usize,
    pub devices: Vec<Device>,
    /// Routers that answered Who-Is-Router-To-Network.
    pub routers: Vec<Router>,
    /// Device instances that answered from more than one address.
    pub duplicates: BTreeMap<u32, Vec<Address>>,
    /// Addresses that answered the direct question with an error: BACnet is there, but the
    /// device does not accept the wildcard instance.
    pub refused: Vec<(SocketAddrV4, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    WhoIs,
    Sweep { asked: usize, total: usize },
    Details,
    ObjectLists,
}

/// How far a scan is, with the devices found so far, for showing them while it runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub phase: Phase,
    pub found: usize,
    pub devices: Vec<Device>,
}

impl Progress {
    pub fn start() -> Self {
        Progress {
            phase: Phase::WhoIs,
            found: 0,
            devices: Vec::new(),
        }
    }
}

/// Who-Is, and at the same time a direct question to every `sweep` address.
pub async fn run(
    client: &Arc<Client>,
    who_is_wait: Duration,
    sweep: Vec<SocketAddrV4>,
    progress: &(dyn Fn(Progress) + Sync),
) -> anyhow::Result<ScanReport> {
    run_in_range(client, who_is_wait, sweep, None, false, progress).await
}

/// Like [`run`], but only devices with an ID in `instances` (from, to) are asked by Who-Is and
/// listed. On large sites this keeps the answers to Who-Is from flooding the network.
///
/// Every device shows in `progress` the moment it answers, and its name is read at once; the
/// sweep for devices behind a firewall runs while the answers to Who-Is come in. With `read_lists`,
/// each device's object list follows its name, and the scan ends when all are read or have failed.
pub async fn run_in_range(
    client: &Arc<Client>,
    who_is_wait: Duration,
    sweep: Vec<SocketAddrV4>,
    instances: Option<(u32, u32)>,
    read_lists: bool,
    progress: &(dyn Fn(Progress) + Sync),
) -> anyhow::Result<ScanReport> {
    let search = Search {
        reach: Reach::Everywhere,
        instances,
        read_lists,
    };
    run_search(client, who_is_wait, sweep, &search, progress).await
}

/// Like [`run_in_range`], but the Who-Is goes only where `search.reach` says, and only the devices
/// that answer from there are listed.
pub async fn run_search(
    client: &Arc<Client>,
    who_is_wait: Duration,
    sweep: Vec<SocketAddrV4>,
    search: &Search,
    progress: &(dyn Fn(Progress) + Sync),
) -> anyhow::Result<ScanReport> {
    let range = search
        .instances
        .map(|(from, to)| {
            DeviceInstanceRange::new(from, to)
                .with_context(|| format!("{from}–{to} is not a valid device ID range"))
        })
        .transpose()?;
    let wanted = |device: &Device| search.wants(device);
    let mut live = Live::new(sweep.len(), crate::connection::link(client));
    progress(live.progress(Phase::WhoIs, wanted));
    // the client keeps the first address it heard for an ID and refuses others: a device that took
    // a new ID, or several sharing one, would stay where the last search found them
    let before = client.discovered_devices().await;
    client.clear_devices().await;
    let found_routers = match reach::ask(client, &search.reach, range, who_is_wait).await {
        Ok(routers) => {
            listen(
                client,
                routers,
                sweep,
                &mut live,
                search.read_lists,
                &wanted,
                progress,
            )
            .await
        }
        Err(reason) => Err(reason),
    };
    // a narrowed search adds to the site: the devices it did not ask stay listed, and stay
    // reachable too, even when its Who-Is could not be sent
    if search.adds_to_site() {
        keep_known(client, before).await;
    }
    Ok(report(live, found_routers?, wanted))
}

/// Makes the devices known before a search known again where the search did not hear them.
/// The client notes a local device only with stand-in limits (1476 bytes, no segmentation), so
/// each is asked at its address to announce itself again with its own.
async fn keep_known(client: &Client, before: Vec<DiscoveredDevice>) {
    for device in before {
        let instance = device.object_identifier.instance_number();
        if client.get_device(instance).await.is_some() {
            continue;
        }
        let kept = match (device.source_network, device.source_address) {
            (Some(network), Some(station)) => {
                client
                    .add_routed_device(RoutedDeviceConfig {
                        instance,
                        router_mac: device.mac_address.to_vec(),
                        remote_network: network,
                        remote_mac: station.to_vec(),
                        max_apdu_length: device.max_apdu_length,
                        segmentation_supported: device.segmentation_supported,
                        max_segments_accepted: device.max_segments_accepted,
                    })
                    .await
            }
            _ => {
                let noted = client.add_device(instance, &device.mac_address).await;
                if noted.is_ok() {
                    locate::ask_again_at(client, instance, &device.mac_address).await;
                }
                noted
            }
        };
        if let Err(reason) = kept {
            eprintln!("Warning: device {instance} is not known after the search: {reason}");
        }
    }
}

/// Takes in answers to Who-Is, the sweep and the details read for each device until all three
/// are done, and shows the devices found so far after each answer.
async fn listen(
    client: &Arc<Client>,
    routers: impl Future<Output = anyhow::Result<Vec<DiscoveredRouter>>>,
    sweep: Vec<SocketAddrV4>,
    live: &mut Live,
    read_lists: bool,
    wanted: &impl Fn(&Device) -> bool,
    progress: &(dyn Fn(Progress) + Sync),
) -> anyhow::Result<Vec<DiscoveredRouter>> {
    let (answers_sender, mut answers) = mpsc::unbounded_channel();
    tokio::spawn(sweep::ask_all(Arc::clone(client), sweep, answers_sender));
    tokio::pin!(routers);
    let permits = Arc::new(Semaphore::new(DETAILS_PARALLEL));
    let mut details: JoinSet<(u32, Details)> = JoinSet::new();
    let list_permits = Arc::new(Semaphore::new(LISTS_PARALLEL));
    let mut lists: JoinSet<(u32, ObjectList)> = JoinSet::new();
    let (listed_sender, mut listed) = mpsc::unbounded_channel::<objects::Listed>();
    let mut found_routers = None;
    let mut sweeping = true;
    let mut tick = tokio::time::interval(LIVE_POLL);
    loop {
        tokio::select! {
            found = &mut routers, if found_routers.is_none() => {
                found_routers = Some(found?);
                live.merge(client.discovered_devices().await);
            }
            answer = answers.recv(), if sweeping => match answer {
                Some((address, answer)) => live.answer(address, answer),
                None => sweeping = false,
            },
            Some(joined) = details.join_next() => {
                let (instance, found) = joined.expect("details task does not panic");
                // a device that told nothing about itself would only run into more timeouts
                let failed = found.error.clone().filter(|_| found.name.is_none()).map(|reason| {
                    ObjectList { silent: found.unanswered, ..ObjectList::failed(reason) }
                });
                live.details(instance, found);
                match failed {
                    _ if !read_lists => {}
                    Some(list) => live.object_list(instance, list),
                    None => {
                        let (client, permits, listed) =
                            (Arc::clone(client), Arc::clone(&list_permits), listed_sender.clone());
                        let pace = live.pace(instance);
                        lists.spawn(async move {
                            let _permit = permits
                                .acquire_owned()
                                .await
                                .expect("semaphore is never closed");
                            (instance, read_object_list(&client, instance, pace, &listed).await)
                        });
                    }
                }
            }
            Some(joined) = lists.join_next() => {
                let (instance, list) = joined.expect("list task does not panic");
                live.object_list(instance, list);
            }
            Some((instance, read, total)) = listed.recv() => live.listing(instance, read, total),
            _ = tick.tick() => live.merge(client.discovered_devices().await),
        }
        // the sweep of an ID range hears devices outside it too: they are not listed, so not made
        // known with stand-in limits or asked anything more
        for device in live.undetailed().into_iter().filter(wanted) {
            if spawn_details(client, &permits, &mut details, &device).await? {
                live.added(&device);
            }
        }
        let phase = match (&found_routers, sweeping) {
            (None, _) => Phase::WhoIs,
            (Some(_), true) => Phase::Sweep {
                asked: live.asked,
                total: live.total,
            },
            (Some(routers), false) if details.is_empty() && lists.is_empty() => {
                return Ok(routers.clone());
            }
            (Some(_), false) if details.is_empty() => Phase::ObjectLists,
            (Some(_), false) => Phase::Details,
        };
        progress(live.progress(phase, wanted));
    }
}

/// The devices in the wanted range, sorted, with duplicates and routers.
fn report(
    live: Live,
    routers: Vec<DiscoveredRouter>,
    wanted: impl Fn(&Device) -> bool,
) -> ScanReport {
    let mut devices = live.devices;
    devices.retain(|device| wanted(device));
    devices.sort_by_key(|device| (device.instance, device.address));
    ScanReport {
        swept: live.total,
        duplicates: duplicates(&devices),
        devices,
        routers: routers
            .into_iter()
            .filter_map(|router| {
                Some(Router {
                    address: Address::from_mac(live.link, &router.mac)?,
                    networks: router.networks,
                })
            })
            .collect(),
        refused: live.refused,
    }
}

/// Reads a device's name, vendor and model in the background. A device found only by asking
/// it directly is made known to the client first, so that requests by its ID reach it; true
/// when that happened.
async fn spawn_details(
    client: &Arc<Client>,
    permits: &Arc<Semaphore>,
    details: &mut JoinSet<(u32, Details)>,
    device: &Device,
) -> anyhow::Result<bool> {
    let add = !device.answered_who_is && client.get_device(device.instance).await.is_none();
    if add {
        client
            .add_device(device.instance, &device.address.mac())
            .await
            .with_context(|| format!("cannot remember device {}", device.instance))?;
    }
    let instance = device.instance;
    let client = Arc::clone(client);
    let permits = Arc::clone(permits);
    details.spawn(async move {
        let _permit = permits
            .acquire_owned()
            .await
            .expect("semaphore is never closed");
        (instance, details::device_details(&client, instance).await)
    });
    Ok(add)
}

fn duplicates(devices: &[Device]) -> BTreeMap<u32, Vec<Address>> {
    let mut addresses: BTreeMap<u32, Vec<Address>> = BTreeMap::new();
    for device in devices {
        addresses
            .entry(device.instance)
            .or_default()
            .push(device.address);
    }
    addresses.retain(|_, found_at| found_at.len() > 1);
    addresses
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::BACNET_PORT;
    use std::net::Ipv4Addr;

    #[test]
    fn duplicates_only_lists_instances_seen_twice() {
        let device = |instance, last| Device {
            instance,
            address: SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, last), BACNET_PORT).into(),
            remote: None,
            answered_who_is: false,
            details: Details::default(),
            objects: Default::default(),
        };
        let found = duplicates(&[device(1, 1), device(2, 2), device(1, 3)]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[&1].len(), 2);
    }
}
