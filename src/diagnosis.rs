//! What a scan result means, in plain words (concept section 8).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::net::SocketAddrV4;

use serde::Serialize;

use crate::address::Address;
use crate::connection::BACNET_PORT;

use crate::interfaces::{Adapter, AdapterKind, MIN_SWEEP_PREFIX_LEN, Subnet};
use crate::scan::{Reach, ScanReport, Whereabouts, networks_text};

/// How the subnet was asked address by address.
#[derive(Debug, Clone, PartialEq)]
pub enum Sweep {
    Done,
    Disabled,
    SubnetTooLarge {
        prefix_len: u8,
    },
    /// Nobody was asked directly: the search went to these networks behind routers.
    Networks(Vec<u16>),
    /// No broadcast: the search asked this one address, a device or a router, directly.
    OneAddress(Address),
}

/// Whether and which addresses to ask one by one: those of `subnet`, such as a plant behind a VPN,
/// or else of the adapter's own subnet.
pub fn plan_sweep(
    adapter: &Adapter,
    subnet: Option<Subnet>,
    enabled: bool,
    port: u16,
) -> (Sweep, Vec<SocketAddrV4>) {
    let subnet = subnet.unwrap_or_else(|| adapter.subnet());
    match (enabled, subnet.hosts(Some(adapter.ip))) {
        (false, _) => (Sweep::Disabled, Vec::new()),
        (true, None) => (
            Sweep::SubnetTooLarge {
                prefix_len: subnet.prefix_len,
            },
            Vec::new(),
        ),
        (true, Some(targets)) => (
            Sweep::Done,
            targets
                .into_iter()
                .map(|ip| SocketAddrV4::new(ip, port))
                .collect(),
        ),
    }
}

/// [`plan_sweep`] for a search that may be narrowed: one network or one address is asked alone,
/// because the sweep would ask everyone else, and the one address is asked directly as the sweep
/// asks each.
pub fn plan_search_sweep(
    reach: &Reach,
    adapter: &Adapter,
    subnet: Option<Subnet>,
    enabled: bool,
    port: u16,
) -> (Sweep, Vec<SocketAddrV4>) {
    match reach {
        Reach::Everywhere => plan_sweep(adapter, subnet, enabled, port),
        Reach::Networks(networks) => (Sweep::Networks(networks.clone()), Vec::new()),
        Reach::Address(address) => (
            Sweep::OneAddress(*address),
            address.ip().into_iter().collect(),
        ),
    }
}

pub struct Context {
    pub sweep: Sweep,
    /// The adapter has a self-assigned address (169.254.x.x): no DHCP and no fixed IP.
    pub link_local: bool,
    /// Why port 47808 could not be used.
    pub port_unavailable: Option<String>,
    /// The adapter is a VPN or another virtual adapter, which seldom passes broadcasts on.
    pub virtual_adapter: bool,
    /// The search asked only devices with an ID in this range.
    pub instances: Option<(u32, u32)>,
}

impl Context {
    pub fn new(sweep: Sweep, adapter: &Adapter, port_unavailable: Option<String>) -> Self {
        Self {
            instances: None,
            sweep,
            link_local: adapter.ip.is_link_local(),
            port_unavailable,
            virtual_adapter: adapter.kind() == AdapterKind::Virtual,
        }
    }
}

/// A finding about the scan. Shown in words through `Display`; the UI translates it by its code.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum Note {
    LinkLocal,
    PortInUse {
        reason: String,
    },
    SubnetTooLarge {
        prefix_len: u8,
        max_prefix_len: u8,
    },
    NoAnswer,
    NoAnswerSweepDisabled,
    NoAnswerSubnetTooLarge,
    /// `network`: the networks searched as text, such as `166, 170–175`.
    NoAnswerOnNetwork {
        network: String,
    },
    NoAnswerAtAddress {
        address: String,
    },
    NoAnswerInIdRange {
        id_from: u32,
        id_to: u32,
    },
    /// What the search asked, when it only adds to the site: devices not asked stay listed.
    SearchAdds {
        ids: Option<(u32, u32)>,
        /// The networks searched as text, such as `166, 170–175`.
        network: Option<String>,
        address: Option<String>,
    },
    NoneIdentified,
    BroadcastBlocked {
        direct: usize,
    },
    BroadcastNotPassed {
        direct: usize,
    },
    SomeOnlyDirect {
        direct: usize,
        total: usize,
    },
    DuplicateId {
        instance: u32,
        addresses: Vec<String>,
        /// The one of them BACnetIO reads and writes: the first of the list.
        used: String,
    },
    Refused {
        addresses: Vec<String>,
    },
    SilentNetworks {
        networks: Vec<u16>,
    },
    /// Several routers name the same network: its number is probably used twice.
    NetworkShared {
        network: u16,
        count: usize,
        routers: Vec<String>,
    },
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Note::LinkLocal => write!(
                f,
                "The adapter has a self-assigned address (169.254.x.x): the network has no DHCP. \
                 Give the adapter a fixed IP in the plant's subnet."
            ),
            Note::PortInUse { reason } => write!(
                f,
                "The BACnet port is in use ({reason}), so another port was used. Devices that \
                 answer by broadcast cannot be heard. Close other BACnet programs for complete \
                 results."
            ),
            Note::SubnetTooLarge {
                prefix_len,
                max_prefix_len,
            } => write!(
                f,
                "The subnet (/{prefix_len}) is too large to ask every address; only Who-Is was \
                 used. Asking each address works up to /{max_prefix_len}."
            ),
            Note::NoAnswer => write!(
                f,
                "No device answered, neither to Who-Is nor when asked directly. Check the \
                 adapter, cable, VLAN, and whether the plant uses port {BACNET_PORT}."
            ),
            Note::NoAnswerSweepDisabled => write!(
                f,
                "No device answered the Who-Is broadcast. Run without --no-sweep to ask every \
                 address directly; that also works behind a firewall."
            ),
            Note::NoAnswerSubnetTooLarge => write!(
                f,
                "No device answered the Who-Is broadcast. Check the adapter, cable and VLAN."
            ),
            Note::NoAnswerOnNetwork { network } => write!(
                f,
                "No device on network {network} answered. Check the network number, and that a \
                 router on this subnet reaches that network."
            ),
            Note::NoAnswerAtAddress { address } => write!(
                f,
                "Nothing answered at {address}, neither to Who-Is nor when asked directly. Check \
                 the address and port, and that the device or router there is on."
            ),
            Note::NoAnswerInIdRange { id_from, id_to } => write!(
                f,
                "No device with an ID from {id_from} to {id_to} answered. The devices found \
                 before stay in the list."
            ),
            Note::SearchAdds {
                ids,
                network,
                address,
            } => write!(
                f,
                "Search narrowed to {}: its result is added to the list, so devices that \
                 are gone do not drop out. Search again with all narrowing fields empty to \
                 start anew.",
                [
                    ids.map(|(from, to)| format!("IDs {from}–{to}")),
                    network.as_ref().map(|network| format!("network {network}")),
                    address.clone(),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ")
            ),
            Note::NoneIdentified => write!(
                f,
                "No device could be identified, but some addresses answered (see below)."
            ),
            Note::BroadcastBlocked { direct } => write!(
                f,
                "No device answered the Who-Is broadcast, but {direct} answered when asked \
                 directly. Broadcast answers are most likely blocked by the firewall, which is \
                 common without administrator rights. bacnetio works around it."
            ),
            Note::BroadcastNotPassed { direct } => write!(
                f,
                "No device answered the Who-Is broadcast, but {direct} answered when asked \
                 directly. A VPN seldom passes broadcasts on, so bacnetio asks every address."
            ),
            Note::SomeOnlyDirect { direct, total } => write!(
                f,
                "{direct} of {total} devices answered only when asked directly: their broadcast \
                 answers do not arrive (firewall)."
            ),
            Note::DuplicateId {
                instance,
                addresses,
                used,
            } => write!(
                f,
                "Device ID {instance} answers from {}: two devices share one ID. BACnetIO reads \
                 and writes only the first, {used}, until this is fixed. A device behind a router \
                 is written as router → network:station.",
                addresses.join(", ")
            ),
            Note::Refused { addresses } => write!(
                f,
                "{} address(es) answered but refused the direct question ({}): there is BACnet, \
                 but the device(s) only answer when asked by device ID.",
                addresses.len(),
                addresses.join(", ")
            ),
            Note::SilentNetworks { networks } => write!(
                f,
                "Routers reach network(s) {} where no device answered. Devices behind a router \
                 (often MS/TP) may be switched off, wired wrongly, or have a wrong MAC address or \
                 baud rate.",
                networks
                    .iter()
                    .map(u16::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Note::NetworkShared {
                network,
                count,
                routers,
            } => write!(
                f,
                "Network {network} is behind {count} routers ({}): the network number is probably \
                 used twice. Each device is asked through the router it answered through; give \
                 every network its own number.",
                routers.join(", ")
            ),
        }
    }
}

pub fn notes(report: &ScanReport, context: &Context) -> Vec<Note> {
    let mut notes = Vec::new();
    if context.link_local {
        notes.push(Note::LinkLocal);
    }
    if let Some(reason) = &context.port_unavailable {
        notes.push(port_note(reason));
    }
    if let Sweep::SubnetTooLarge { prefix_len } = &context.sweep {
        notes.push(Note::SubnetTooLarge {
            prefix_len: *prefix_len,
            max_prefix_len: MIN_SWEEP_PREFIX_LEN,
        });
    }

    let answered_who_is = report.devices.iter().filter(|d| d.answered_who_is).count();
    let direct = report.devices.len() - answered_who_is;
    if report.devices.is_empty() {
        notes.push(nothing_found(context, report.refused.is_empty()));
    } else if let Sweep::OneAddress(_) = context.sweep {
        // no broadcast was sent, so there is nothing to say about broadcast answers
    } else if answered_who_is == 0 && context.virtual_adapter {
        notes.push(Note::BroadcastNotPassed { direct });
    } else if answered_who_is == 0 {
        notes.push(Note::BroadcastBlocked { direct });
    } else if direct > 0 {
        notes.push(Note::SomeOnlyDirect {
            direct,
            total: report.devices.len(),
        });
    }

    for (instance, found_at) in &report.duplicates {
        let addresses: Vec<String> = found_at.iter().map(Whereabouts::shown).collect();
        notes.push(Note::DuplicateId {
            instance: *instance,
            used: addresses[0].clone(),
            addresses,
        });
    }
    if !report.refused.is_empty() {
        notes.push(Note::Refused {
            addresses: report
                .refused
                .iter()
                .map(|(a, _)| a.ip().to_string())
                .collect(),
        });
    }
    let silent = silent_networks(report);
    if !silent.is_empty() {
        notes.push(Note::SilentNetworks { networks: silent });
    }
    let through_two = routers_to_one_station(report);
    notes.extend(shared_networks(
        report
            .routers
            .iter()
            .map(|router| (router.address.shown(), router.networks.as_slice()))
            .chain(
                through_two
                    .iter()
                    .map(|(router, network)| (router.clone(), std::slice::from_ref(network))),
            ),
    ));
    notes
}

/// (router address, network) of devices that answered from one station of one network through
/// more than one router: that network has two ways in, whatever the routers said about it.
fn routers_to_one_station(report: &ScanReport) -> Vec<(String, u16)> {
    let mut routers: BTreeMap<(u16, &[u8]), BTreeSet<String>> = BTreeMap::new();
    for device in &report.devices {
        if let Some(remote) = &device.remote {
            routers
                .entry((remote.network, remote.mac.as_slice()))
                .or_default()
                .insert(device.address.shown());
        }
    }
    routers
        .into_iter()
        .filter(|(_, routers)| routers.len() > 1)
        .flat_map(|((network, _), routers)| {
            routers.into_iter().map(move |router| (router, network))
        })
        .collect()
}

/// A warning for each network that more than one of `routers` (address, networks) reaches.
pub fn shared_networks<'a>(routers: impl IntoIterator<Item = (String, &'a [u16])>) -> Vec<Note> {
    let mut reached: BTreeMap<u16, BTreeSet<String>> = BTreeMap::new();
    for (address, networks) in routers {
        for network in networks {
            reached.entry(*network).or_default().insert(address.clone());
        }
    }
    reached
        .into_iter()
        .filter(|(_, routers)| routers.len() > 1)
        .map(|(network, routers)| Note::NetworkShared {
            network,
            count: routers.len(),
            routers: routers.into_iter().collect(),
        })
        .collect()
}

/// Networks a router reaches but no device was found on.
fn silent_networks(report: &ScanReport) -> Vec<u16> {
    let mut networks: Vec<u16> = report
        .routers
        .iter()
        .flat_map(|router| router.networks.iter().copied())
        .filter(|network| {
            !report.devices.iter().any(|device| {
                device
                    .remote
                    .as_ref()
                    .is_some_and(|r| r.network == *network)
            })
        })
        .collect();
    networks.sort_unstable();
    networks.dedup();
    networks
}

/// The BACnet port was taken by another program.
pub fn port_note(reason: &str) -> Note {
    Note::PortInUse {
        reason: reason.to_string(),
    }
}

fn nothing_found(context: &Context, nothing_refused: bool) -> Note {
    if !nothing_refused {
        return Note::NoneIdentified;
    }
    let one_place = matches!(context.sweep, Sweep::Networks(_) | Sweep::OneAddress(_));
    if let (Some((id_from, id_to)), false) = (context.instances, one_place) {
        return Note::NoAnswerInIdRange { id_from, id_to };
    }
    match &context.sweep {
        Sweep::Done => Note::NoAnswer,
        Sweep::Disabled => Note::NoAnswerSweepDisabled,
        Sweep::SubnetTooLarge { .. } => Note::NoAnswerSubnetTooLarge,
        Sweep::Networks(networks) => Note::NoAnswerOnNetwork {
            network: networks_text(networks),
        },
        Sweep::OneAddress(address) => Note::NoAnswerAtAddress {
            address: address.shown(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{Details, Device, RemoteStation, Router};
    use std::net::{Ipv4Addr, SocketAddrV4};

    fn device(instance: u32, answered_who_is: bool) -> Device {
        Device {
            instance,
            address: SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, instance as u8), BACNET_PORT).into(),
            remote: None,
            answered_who_is,
            details: Details::default(),
            objects: Default::default(),
        }
    }

    fn context() -> Context {
        Context {
            sweep: Sweep::Done,
            link_local: false,
            port_unavailable: None,
            virtual_adapter: false,
            instances: None,
        }
    }

    #[test]
    fn firewall_suspected_when_only_direct_answers() {
        let report = ScanReport {
            devices: vec![device(1, false), device(2, false)],
            ..ScanReport::default()
        };
        let notes = notes(&report, &context());
        assert_eq!(notes.len(), 1);
        assert!(matches!(notes[0], Note::BroadcastBlocked { direct: 2 }));
        assert!(notes[0].to_string().contains("firewall"));
    }

    #[test]
    fn behind_a_vpn_the_vpn_is_named_not_the_firewall() {
        let report = ScanReport {
            devices: vec![device(1, false)],
            ..ScanReport::default()
        };
        let context = Context {
            virtual_adapter: true,
            ..context()
        };
        let notes = notes(&report, &context);
        assert!(matches!(notes[0], Note::BroadcastNotPassed { direct: 1 }));
        assert!(notes[0].to_string().contains("VPN"));
    }

    #[test]
    fn partial_broadcast_answers_are_named() {
        let report = ScanReport {
            devices: vec![device(1, true), device(2, false)],
            ..ScanReport::default()
        };
        assert!(
            notes(&report, &context())[0]
                .to_string()
                .starts_with("1 of 2 devices")
        );
    }

    #[test]
    fn all_found_by_who_is_needs_no_note() {
        let report = ScanReport {
            devices: vec![device(1, true)],
            ..ScanReport::default()
        };
        assert!(notes(&report, &context()).is_empty());
    }

    #[test]
    fn networks_without_devices_are_named() {
        let mut remote = device(1, true);
        remote.remote = Some(RemoteStation {
            network: 5,
            mac: vec![3],
        });
        let router = |networks: Vec<u16>| Router {
            address: SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, 9), BACNET_PORT).into(),
            networks,
        };
        let report = ScanReport {
            devices: vec![remote],
            routers: vec![router(vec![5, 7]), router(vec![7, 9])],
            ..ScanReport::default()
        };
        assert_eq!(
            notes(&report, &context()),
            vec![Note::SilentNetworks {
                networks: vec![7, 9]
            }]
        );
    }

    #[test]
    fn nothing_found_on_one_network_names_it() {
        let context = Context {
            sweep: Sweep::Networks(vec![36]),
            ..context()
        };
        assert_eq!(
            notes(&ScanReport::default(), &context)[0],
            Note::NoAnswerOnNetwork {
                network: "36".to_string()
            }
        );
    }

    #[test]
    fn nothing_found_in_an_id_range_names_the_range_and_says_the_others_stay() {
        let context = Context {
            instances: Some((18, 19)),
            ..context()
        };
        assert_eq!(
            notes(&ScanReport::default(), &context),
            vec![Note::NoAnswerInIdRange {
                id_from: 18,
                id_to: 19
            }]
        );
        let on_network = Context {
            sweep: Sweep::Networks(vec![36]),
            ..context
        };
        assert_eq!(
            notes(&ScanReport::default(), &on_network),
            vec![Note::NoAnswerOnNetwork {
                network: "36".to_string()
            }]
        );
    }

    #[test]
    fn a_search_at_one_address_speaks_of_that_address_not_of_a_broadcast() {
        let address = Address::Ip(SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, 9), BACNET_PORT));
        let context = Context {
            sweep: Sweep::OneAddress(address),
            ..context()
        };
        assert_eq!(
            notes(&ScanReport::default(), &context),
            vec![Note::NoAnswerAtAddress {
                address: "10.0.0.9".into()
            }]
        );
        let only_direct = ScanReport {
            devices: vec![device(9, false)],
            ..ScanReport::default()
        };
        assert_eq!(notes(&only_direct, &context), Vec::new());
    }

    #[test]
    fn nothing_found_suggests_the_sweep_when_disabled() {
        let context = Context {
            sweep: Sweep::Disabled,
            ..context()
        };
        assert!(
            notes(&ScanReport::default(), &context)[0]
                .to_string()
                .contains("--no-sweep")
        );
    }

    #[test]
    fn port_in_use_and_duplicates_are_reported() {
        let mut report = ScanReport {
            devices: vec![device(1, true), device(1, false)],
            ..ScanReport::default()
        };
        let context = Context {
            port_unavailable: Some("address in use".into()),
            ..context()
        };
        report.duplicates.insert(
            1,
            report
                .devices
                .iter()
                .map(|device| Whereabouts {
                    address: device.address,
                    remote: device.remote.clone(),
                })
                .collect(),
        );
        let notes = notes(&report, &context);
        assert!(
            notes
                .iter()
                .any(|note| note.to_string().contains("The BACnet port is in use"))
        );
        assert!(
            notes
                .iter()
                .any(|note| note.to_string().contains("Device ID 1 answers from"))
        );
    }

    #[test]
    fn a_shared_id_names_every_address_with_network_and_mac_behind_a_router() {
        let router = Address::Ip(SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, 5), BACNET_PORT));
        let behind = |mac: u8| Whereabouts {
            address: router,
            remote: Some(RemoteStation {
                network: 132,
                mac: vec![mac],
            }),
        };
        let mut report = ScanReport::default();
        report
            .duplicates
            .insert(4_194_303, vec![behind(3), behind(10)]);

        let notes = notes(&report, &context());

        let Some(Note::DuplicateId {
            instance,
            addresses,
            ..
        }) = notes
            .iter()
            .find(|note| matches!(note, Note::DuplicateId { .. }))
        else {
            panic!("no duplicate note among the notes");
        };
        assert_eq!(*instance, 4_194_303);
        assert_eq!(
            addresses,
            &["10.0.0.5 → 132:MS/TP 3", "10.0.0.5 → 132:MS/TP 10"]
        );
        assert!(notes.iter().any(|note| {
            note.to_string()
                .contains("answers from 10.0.0.5 → 132:MS/TP 3, 10.0.0.5 → 132:MS/TP 10")
        }));
    }

    #[test]
    fn a_network_answered_through_two_routers_is_told_as_shared() {
        let behind = |router: u8| Device {
            address: Address::Ip(SocketAddrV4::new(
                Ipv4Addr::new(10, 0, 0, router),
                BACNET_PORT,
            )),
            remote: Some(RemoteStation {
                network: 42,
                mac: vec![18],
            }),
            ..device(4201, true)
        };
        let report = ScanReport {
            devices: vec![behind(5), behind(6)],
            ..ScanReport::default()
        };

        let notes = notes(&report, &context());

        assert!(notes.iter().any(|note| matches!(
            note,
            Note::NetworkShared {
                network: 42,
                count: 2,
                ..
            }
        )));
    }
}
