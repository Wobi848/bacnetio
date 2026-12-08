//! Where a search sends its Who-Is: to everyone, to some network numbers, or to one address. On a
//! large or slow site the narrower question keeps the answers from flooding the network.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use anyhow::Context;
use bacnet_client::client::DiscoveredRouter;
use bacnet_network::layer::NetworkReport;
use bacnet_services::who_is::DeviceInstanceRange;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::Instant;

use super::{Device, MAX_INSTANCE};
use crate::address::Address;
use crate::connection::Client;

/// How long a router asked at its address gets to name its networks. It answers at once if it is
/// one; a plain device never does, and the search should not wait long for that.
const ROUTER_ANSWER_WAIT: Duration = Duration::from_secs(1);

/// Where the Who-Is of a search goes.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Reach {
    /// A global broadcast: every device on every network.
    #[default]
    Everywhere,
    /// A broadcast to each of these network numbers (DNET), one after another: the devices on
    /// them behind a router answer, the others hear nothing. Sorted, each once.
    Networks(Vec<u16>),
    /// This address only, instead of the broadcast: the device there, or, when it is a router,
    /// the router and the devices on the networks it reaches through it.
    Address(Address),
}

/// What one search asks besides the link: where, which device IDs, and whether it reads the object
/// lists too or leaves them for when a device is opened.
#[derive(Debug, Clone, PartialEq)]
pub struct Search {
    pub reach: Reach,
    /// Only devices with an ID from the first to the second.
    pub instances: Option<(u32, u32)>,
    pub read_lists: bool,
}

/// The highest number a remote network can have; 65535 is the global broadcast.
pub const MAX_NETWORK: u16 = 65_534;
/// The most networks one search asks, one Who-Is each; more would flood the network again.
pub const MAX_NETWORKS: usize = 64;

impl Search {
    /// The search asked for, checked: the device IDs from `id_from` to `id_to` (either may be left
    /// open), some networks or one address but not both. The server and the command line both ask
    /// through this, so they refuse the same input.
    pub fn checked(
        id_from: Option<u32>,
        id_to: Option<u32>,
        networks: Vec<u16>,
        address: Option<Address>,
        read_lists: bool,
    ) -> Result<Search, String> {
        let instances = match (id_from, id_to) {
            (None, None) => None,
            (from, to) => {
                let (from, to) = (from.unwrap_or(0), to.unwrap_or(MAX_INSTANCE));
                if to > MAX_INSTANCE {
                    return Err(format!(
                        "{to} is no device ID: the highest is {MAX_INSTANCE}"
                    ));
                }
                if from > to {
                    return Err(format!(
                        "the device IDs from {from} to {to} are no range: the first is the lower"
                    ));
                }
                Some((from, to))
            }
        };
        let reach = match (checked_networks(networks)?, address) {
            (Some(_), Some(_)) => {
                return Err("search networks or one address, not both".to_string());
            }
            (Some(networks), None) => Reach::Networks(networks),
            (None, Some(address)) => Reach::Address(address),
            (None, None) => Reach::Everywhere,
        };
        Ok(Search {
            reach,
            instances,
            read_lists,
        })
    }

    /// Whether the device belongs to what was asked; others that answer anyway are not listed.
    pub fn wants(&self, device: &Device) -> bool {
        let in_range = self
            .instances
            .is_none_or(|(from, to)| (from..=to).contains(&device.instance));
        let reached = match &self.reach {
            Reach::Everywhere => true,
            Reach::Networks(networks) => device
                .remote
                .as_ref()
                .is_some_and(|remote| networks.contains(&remote.network)),
            Reach::Address(address) => device.address == *address,
        };
        in_range && reached
    }

    /// Whether the search asks only part of the site: it then adds to the devices found before
    /// instead of replacing them.
    pub fn adds_to_site(&self) -> bool {
        self.reach != Reach::Everywhere || self.instances.is_some()
    }
}

/// The networks asked, sorted and each once, or none for all of them; refused when one is no
/// network number or there are more than [`MAX_NETWORKS`].
fn checked_networks(mut networks: Vec<u16>) -> Result<Option<Vec<u16>>, String> {
    if let Some(wrong) = networks
        .iter()
        .find(|network| !(1..=MAX_NETWORK).contains(*network))
    {
        return Err(format!("{wrong} is no network number: 1 to {MAX_NETWORK}"));
    }
    networks.sort_unstable();
    networks.dedup();
    if networks.len() > MAX_NETWORKS {
        return Err(format!(
            "{} networks are too many for one search: at most {MAX_NETWORKS}",
            networks.len()
        ));
    }
    Ok(Some(networks).filter(|networks| !networks.is_empty()))
}

/// The network numbers of a list such as `166, 170-175`: numbers and ranges separated by commas,
/// as typed on the command line. Only the form is checked here; [`Search::checked`] checks the
/// numbers.
pub fn parse_networks(text: &str) -> Result<Vec<u16>, String> {
    let number = |part: &str| {
        part.trim()
            .parse::<u16>()
            .map_err(|_| format!("{} is no network number: 1 to {MAX_NETWORK}", part.trim()))
    };
    let mut networks = Vec::new();
    for part in text.split(',') {
        match part.split_once('-') {
            None => networks.push(number(part)?),
            Some((from, to)) => {
                let (from, to) = (number(from)?, number(to)?);
                if from > to {
                    return Err(format!(
                        "the networks from {from} to {to} are no range: the first is the lower"
                    ));
                }
                networks.extend(from..=to);
            }
        }
    }
    Ok(networks)
}

/// Where the Who-Is of `search` goes and which device IDs it asks, for the activity.
pub(super) fn who_is_text(search: &Search) -> String {
    let reach = match &search.reach {
        Reach::Everywhere => "everywhere".to_string(),
        Reach::Networks(networks) => format!("networks {}", networks_text(networks)),
        Reach::Address(address) => format!("to {address}"),
    };
    match search.instances {
        Some((from, to)) => format!("{reach}, IDs {from}–{to}"),
        None => reach,
    }
}

/// Networks as a short text, runs of three or more as a range: `166, 170–175`.
pub fn networks_text(networks: &[u16]) -> String {
    let mut runs: Vec<(u16, u16)> = Vec::new();
    for &network in networks {
        match runs.last_mut() {
            Some((_, last)) if last.checked_add(1) == Some(network) => *last = network,
            _ => runs.push((network, network)),
        }
    }
    runs.into_iter()
        .map(|(from, to)| match to - from {
            0 => from.to_string(),
            1 => format!("{from}, {to}"),
            _ => format!("{from}–{to}"),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The routers the search learns of, once the answers to Who-Is have had their time.
pub(super) type Routers<'a> =
    Pin<Box<dyn Future<Output = anyhow::Result<Vec<DiscoveredRouter>>> + Send + 'a>>;

/// Sends the Who-Is of a search where `reach` says, and asks the routers there at the same time,
/// so that asking them costs no extra time.
pub(super) async fn ask<'a>(
    client: &'a Client,
    reach: &Reach,
    range: Option<DeviceInstanceRange>,
    wait: Duration,
) -> anyhow::Result<Routers<'a>> {
    match reach {
        Reach::Everywhere => {
            client.who_is(range).await.context("cannot send Who-Is")?;
            Ok(Box::pin(routers_answering(client, None, wait)))
        }
        Reach::Networks(networks) => {
            who_is_each(client, networks, range).await?;
            // one network is asked for its routers alone; for several, every router is asked once
            // and those reaching none of them are left out
            let asked = networks.clone();
            let one = match networks.as_slice() {
                [network] => Some(*network),
                _ => None,
            };
            Ok(Box::pin(async move {
                let mut routers = routers_answering(client, one, wait).await?;
                routers.retain(|router| router.networks.iter().any(|n| asked.contains(n)));
                Ok(routers)
            }))
        }
        Reach::Address(address) => {
            let router = router_at(client, *address, wait.min(ROUTER_ANSWER_WAIT)).await?;
            client
                .who_is_directed(&address.mac(), range)
                .await
                .with_context(|| format!("cannot send Who-Is to {address}"))?;
            // the client sends no remote broadcast through one router alone: the Who-Is goes to
            // each of its networks, and only the answers through this router are listed
            let networks = router.iter().flat_map(|router| router.networks.clone());
            who_is_each(client, &networks.collect::<Vec<_>>(), range).await?;
            Ok(Box::pin(async move {
                tokio::time::sleep(wait).await;
                Ok(router.into_iter().collect())
            }))
        }
    }
}

/// A Who-Is to each network (DNET), one after another.
async fn who_is_each(
    client: &Client,
    networks: &[u16],
    range: Option<DeviceInstanceRange>,
) -> anyhow::Result<()> {
    for network in networks {
        client
            .who_is_network(*network, range)
            .await
            .with_context(|| format!("cannot send Who-Is to network {network}"))?;
    }
    Ok(())
}

async fn routers_answering(
    client: &Client,
    network: Option<u16>,
    wait: Duration,
) -> anyhow::Result<Vec<DiscoveredRouter>> {
    client
        .discover_routers(network, wait)
        .await
        .context("cannot send Who-Is-Router-To-Network")
}

/// The router at `address` with the networks it reaches, asked there alone; none when nothing
/// there routes.
async fn router_at(
    client: &Client,
    address: Address,
    wait: Duration,
) -> anyhow::Result<Option<DiscoveredRouter>> {
    let mac = address.mac();
    // subscribed before asking, so the answer cannot come first
    let mut reports = client.network_reports();
    client
        .who_is_router_to_network(None, Some(&mac))
        .await
        .with_context(|| format!("cannot send Who-Is-Router-To-Network to {address}"))?;
    let deadline = Instant::now() + wait;
    loop {
        let received = match tokio::time::timeout_at(deadline, reports.recv()).await {
            Err(_) | Ok(Err(RecvError::Closed)) => return Ok(None),
            Ok(Err(RecvError::Lagged(_))) => continue,
            Ok(Ok(received)) => received,
        };
        if let NetworkReport::IAmRouterToNetwork(networks) = received.report
            && received.source_mac.as_slice() == mac.as_slice()
        {
            return Ok(Some(DiscoveredRouter {
                mac: received.source_mac,
                networks,
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{Details, ObjectList, RemoteStation};
    use std::net::{Ipv4Addr, SocketAddrV4};

    fn device(instance: u32, last: u8, network: Option<u16>) -> Device {
        Device {
            instance,
            address: Address::Ip(SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, last), 47808)),
            remote: network.map(|network| RemoteStation {
                network,
                mac: vec![5],
            }),
            answered_who_is: true,
            details: Details::default(),
            objects: ObjectList::default(),
        }
    }

    #[test]
    fn a_narrowed_search_lists_only_what_it_asked() {
        let search = |reach: Reach| Search {
            reach,
            instances: Some((100, 199)),
            read_lists: false,
        };
        let router = device(150, 1, Some(36));
        let local = device(160, 2, None);
        let out_of_range = device(250, 1, Some(36));

        assert!(search(Reach::Everywhere).wants(&local));
        assert!(!search(Reach::Everywhere).wants(&out_of_range));
        assert!(search(Reach::Networks(vec![36])).wants(&router));
        assert!(search(Reach::Networks(vec![12, 36])).wants(&router));
        assert!(!search(Reach::Networks(vec![36])).wants(&local));
        assert!(!search(Reach::Networks(vec![37])).wants(&router));
        assert!(search(Reach::Address(router.address)).wants(&router));
        assert!(!search(Reach::Address(router.address)).wants(&local));
    }

    #[test]
    fn a_list_of_networks_takes_numbers_and_ranges() {
        assert_eq!(parse_networks("166"), Ok(vec![166]));
        assert_eq!(
            parse_networks("166, 170-173"),
            Ok(vec![166, 170, 171, 172, 173])
        );
        for wrong in ["", "166,", "thirty", "170-", "175-170", "65536"] {
            assert!(parse_networks(wrong).is_err(), "{wrong}");
        }
        assert_eq!(
            networks_text(&[166, 170, 171, 172, 175, 176]),
            "166, 170–172, 175, 176"
        );
    }

    #[test]
    fn the_networks_of_a_search_are_checked() {
        let networks = |list: Vec<u16>| Search::checked(None, None, list, None, false);
        assert_eq!(networks(vec![]).unwrap().reach, Reach::Everywhere);
        assert_eq!(
            networks(vec![170, 166, 170]).unwrap().reach,
            Reach::Networks(vec![166, 170])
        );
        assert!(networks((1..=64).collect()).is_ok());
        assert_eq!(
            networks((1..=65).collect()).err().unwrap(),
            "65 networks are too many for one search: at most 64"
        );
        assert!(networks(vec![0]).is_err());
        assert!(networks(vec![36, 65535]).is_err());
    }
}
