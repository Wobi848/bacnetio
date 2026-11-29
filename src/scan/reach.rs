//! Where a search sends its Who-Is: to everyone, to one network number, or to one address. On a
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
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Reach {
    /// A global broadcast: every device on every network.
    #[default]
    Everywhere,
    /// A broadcast to this network number only (DNET): the devices on that network behind a
    /// router answer, the others hear nothing.
    Network(u16),
    /// This address only, instead of the broadcast: the device there, or, when it is a router,
    /// the router and the devices on the networks it reaches through it.
    Address(Address),
}

/// What one search asks besides the link: where, which device IDs, and whether it reads the object
/// lists too or leaves them for when a device is opened.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Search {
    pub reach: Reach,
    /// Only devices with an ID from the first to the second.
    pub instances: Option<(u32, u32)>,
    pub read_lists: bool,
}

/// The highest number a remote network can have; 65535 is the global broadcast.
pub const MAX_NETWORK: u16 = 65_534;

impl Search {
    /// The search asked for, checked: the device IDs from `id_from` to `id_to` (either may be left
    /// open), one network or one address but not both. The server and the command line both ask
    /// through this, so they refuse the same input.
    pub fn checked(
        id_from: Option<u32>,
        id_to: Option<u32>,
        network: Option<u16>,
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
        let reach = match (network, address) {
            (Some(_), Some(_)) => {
                return Err("search one network or one address, not both".to_string());
            }
            (Some(network), None) if !(1..=MAX_NETWORK).contains(&network) => {
                return Err(format!(
                    "{network} is no network number: 1 to {MAX_NETWORK}"
                ));
            }
            (Some(network), None) => Reach::Network(network),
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
        let reached = match self.reach {
            Reach::Everywhere => true,
            Reach::Network(network) => device
                .remote
                .as_ref()
                .is_some_and(|remote| remote.network == network),
            Reach::Address(address) => device.address == address,
        };
        in_range && reached
    }

    /// Whether the search asks only part of the site: it then adds to the devices found before
    /// instead of replacing them.
    pub fn adds_to_site(&self) -> bool {
        self.reach != Reach::Everywhere || self.instances.is_some()
    }
}

/// The routers the search learns of, once the answers to Who-Is have had their time.
pub(super) type Routers<'a> =
    Pin<Box<dyn Future<Output = anyhow::Result<Vec<DiscoveredRouter>>> + Send + 'a>>;

/// Sends the Who-Is of a search where `reach` says, and asks the routers there at the same time,
/// so that asking them costs no extra time.
pub(super) async fn ask<'a>(
    client: &'a Client,
    reach: Reach,
    range: Option<DeviceInstanceRange>,
    wait: Duration,
) -> anyhow::Result<Routers<'a>> {
    match reach {
        Reach::Everywhere => {
            client.who_is(range).await.context("cannot send Who-Is")?;
            Ok(Box::pin(routers_answering(client, None, wait)))
        }
        Reach::Network(network) => {
            client
                .who_is_network(network, range)
                .await
                .with_context(|| format!("cannot send Who-Is to network {network}"))?;
            Ok(Box::pin(routers_answering(client, Some(network), wait)))
        }
        Reach::Address(address) => {
            let router = router_at(client, address, wait.min(ROUTER_ANSWER_WAIT)).await?;
            client
                .who_is_directed(&address.mac(), range)
                .await
                .with_context(|| format!("cannot send Who-Is to {address}"))?;
            // the client sends no remote broadcast through one router alone: the Who-Is goes to
            // each of its networks, and only the answers through this router are listed
            for network in router.iter().flat_map(|router| router.networks.iter()) {
                client
                    .who_is_network(*network, range)
                    .await
                    .with_context(|| format!("cannot send Who-Is to network {network}"))?;
            }
            Ok(Box::pin(async move {
                tokio::time::sleep(wait).await;
                Ok(router.into_iter().collect())
            }))
        }
    }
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
        let search = |reach| Search {
            reach,
            instances: Some((100, 199)),
            read_lists: false,
        };
        let router = device(150, 1, Some(36));
        let local = device(160, 2, None);
        let out_of_range = device(250, 1, Some(36));

        assert!(search(Reach::Everywhere).wants(&local));
        assert!(!search(Reach::Everywhere).wants(&out_of_range));
        assert!(search(Reach::Network(36)).wants(&router));
        assert!(!search(Reach::Network(36)).wants(&local));
        assert!(!search(Reach::Network(37)).wants(&router));
        assert!(search(Reach::Address(router.address)).wants(&router));
        assert!(!search(Reach::Address(router.address)).wants(&local));
    }
}
