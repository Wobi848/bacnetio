//! The devices of a running scan, merged from Who-Is answers, direct answers and details as they
//! come, so that the list can be shown while the scan runs.

use std::collections::BTreeSet;
use std::net::SocketAddrV4;

use bacnet_client::discovery::DiscoveredDevice;

use super::{Details, Device, ObjectList, Phase, Progress, RemoteStation};
use crate::address::{Address, Link};
use crate::object_list;

pub(super) struct Live {
    pub devices: Vec<Device>,
    pub refused: Vec<(SocketAddrV4, String)>,
    pub asked: usize,
    pub total: usize,
    /// The kind of link the scan runs on, to read the devices' MACs.
    pub link: Link,
    /// Devices whose details are being read or were read.
    detailed: BTreeSet<(u32, Address)>,
    /// Devices found by asking directly and made known to the client by us; the client then
    /// lists them like answers to Who-Is.
    added: BTreeSet<(u32, Address)>,
    /// Devices and networks the search told of an answer without a station address, once each.
    without_station: BTreeSet<(u32, u16)>,
}

impl Live {
    pub fn new(total: usize, link: Link) -> Self {
        Live {
            devices: Vec::new(),
            refused: Vec::new(),
            asked: 0,
            total,
            link,
            detailed: BTreeSet::new(),
            added: BTreeSet::new(),
            without_station: BTreeSet::new(),
        }
    }

    /// The devices in the client's table that answered. A row with vendor 0 was put there by a
    /// request of ours (a read of a device the search had cleared, the devices of the last site
    /// kept known on a new connection), not by an answer; a device that does say vendor 0 is told
    /// by its own answer (`Heard`).
    pub fn merge_table(&mut self, rows: Vec<DiscoveredDevice>) {
        self.merge(rows.into_iter().filter(|row| row.vendor_id != 0).collect());
    }

    /// Devices that answered Who-Is; a device asked directly before is marked as answering too.
    pub fn merge(&mut self, found: Vec<DiscoveredDevice>) {
        for found in found {
            let Some(address) = Address::from_mac(self.link, &found.mac_address) else {
                continue;
            };
            let instance = found.object_identifier.instance_number();
            // what we registered ourselves carries vendor 0 until a real I-Am replaces it
            if found.vendor_id == 0 && self.added.contains(&(instance, address)) {
                continue;
            }
            // a network without a station is a broadcast on it: a read would go to every device
            // there, so such an answer is no device to list or to ask
            let remote = match (found.source_network, &found.source_address) {
                (None, _) => None,
                (Some(network), Some(mac)) if !mac.is_empty() => Some(RemoteStation {
                    network,
                    mac: mac.to_vec(),
                }),
                (Some(network), _) => {
                    // every merge sees the answer again; one note per device and network
                    if self.without_station.insert((instance, network)) {
                        crate::messages::notice!(
                            "Warning: device {instance} answered from network {network} without a station address; it is not listed"
                        );
                    }
                    continue;
                }
            };
            match self.devices.iter_mut().find(|known| {
                known.instance == instance && known.address == address && known.remote == remote
            }) {
                Some(known) => known.answered_who_is = true,
                None => self.devices.push(Device {
                    instance,
                    address,
                    remote,
                    answered_who_is: true,
                    details: Details::default(),
                    objects: ObjectList::default(),
                }),
            }
        }
    }

    /// One address of the sweep has answered, or not.
    pub fn answer(&mut self, ip: SocketAddrV4, answer: Option<Result<u32, String>>) {
        self.asked += 1;
        let address = Address::Ip(ip);
        match answer {
            Some(Ok(instance)) => {
                let known = self
                    .devices
                    .iter()
                    .any(|device| device.address == address && device.remote.is_none());
                if !known {
                    self.devices.push(Device {
                        instance,
                        address,
                        remote: None,
                        answered_who_is: false,
                        details: Details::default(),
                        objects: ObjectList::default(),
                    });
                }
            }
            Some(Err(reason)) => self.refused.push((ip, reason)),
            None => {}
        }
    }

    /// Devices whose details nobody asked for yet; they count as asked from now on.
    pub fn undetailed(&mut self) -> Vec<Device> {
        let fresh: Vec<Device> = self
            .devices
            .iter()
            .filter(|device| !self.detailed.contains(&(device.instance, device.address)))
            .cloned()
            .collect();
        self.detailed
            .extend(fresh.iter().map(|device| (device.instance, device.address)));
        fresh
    }

    pub fn added(&mut self, device: &Device) {
        self.added.insert((device.instance, device.address));
    }

    pub fn details(&mut self, instance: u32, details: Details) {
        for device in self
            .devices
            .iter_mut()
            .filter(|device| device.instance == instance)
        {
            device.details = details.clone();
        }
    }

    /// How far the object list of a device is read.
    pub fn listing(&mut self, instance: u32, read: usize, total: Option<usize>) {
        for device in self.with_instance(instance) {
            device.objects.read = read;
            device.objects.total = total;
        }
    }

    pub fn object_list(&mut self, instance: u32, list: ObjectList) {
        for device in self.with_instance(instance) {
            device.objects = list.clone();
        }
    }

    /// How to ask the device for its object list: small where one of its addresses is on MS/TP.
    pub fn pace(&self, instance: u32) -> object_list::Pace {
        let mut pace = object_list::Pace::default();
        for device in self
            .devices
            .iter()
            .filter(|device| device.instance == instance)
        {
            pace.small |= super::pace_of(device).small;
        }
        pace
    }

    fn with_instance(&mut self, instance: u32) -> impl Iterator<Item = &mut Device> {
        self.devices
            .iter_mut()
            .filter(move |device| device.instance == instance)
    }

    pub fn progress(&self, phase: Phase, wanted: impl Fn(&Device) -> bool) -> Progress {
        let devices: Vec<Device> = self
            .devices
            .iter()
            .filter(|device| wanted(device))
            .cloned()
            .collect();
        Progress {
            phase,
            found: devices.len(),
            devices,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bacnet_client::discovery::DiscoveredDevice;
    use bacnet_types::enums::{ObjectType, Segmentation};
    use bacnet_types::{MacAddr, primitives::ObjectIdentifier};
    use std::time::Instant;

    fn answer(source: Option<(u16, &[u8])>) -> DiscoveredDevice {
        answer_of(4020, source)
    }

    fn answer_of(instance: u32, source: Option<(u16, &[u8])>) -> DiscoveredDevice {
        DiscoveredDevice {
            object_identifier: ObjectIdentifier::new(ObjectType::DEVICE, instance).unwrap(),
            mac_address: MacAddr::from_slice(&[10, 0, 0, 9, 0xBA, 0xC0]),
            max_apdu_length: 480,
            segmentation_supported: Segmentation::NONE,
            max_segments_accepted: None,
            vendor_id: 5,
            last_seen: Instant::now(),
            source_network: source.map(|(network, _)| network),
            source_address: source.map(|(_, station)| MacAddr::from_slice(station)),
        }
    }

    #[test]
    fn an_answer_from_a_network_without_a_station_is_not_a_device() {
        let mut live = Live::new(0, Link::Ip);
        // an empty station is a broadcast on that network: a read would go to every device there
        live.merge(vec![answer(Some((40, &[])))]);
        assert!(live.devices.is_empty());
    }

    #[test]
    fn an_answer_without_a_station_is_told_once_per_device_and_network() {
        let mut live = Live::new(0, Link::Ip);
        // every merge of a running search sees the same answers again
        for _ in 0..3 {
            live.merge(vec![
                answer_of(4021, Some((40, &[]))),
                answer_of(4021, Some((41, &[]))),
            ]);
        }
        let told = crate::messages::global()
            .since(0)
            .entries
            .iter()
            .filter(|line| line.text.contains("device 4021 answered from network"))
            .count();
        assert_eq!(told, 2);
    }

    #[test]
    fn answers_with_a_station_or_from_the_router_itself_are_devices() {
        let mut live = Live::new(0, Link::Ip);
        live.merge(vec![answer(Some((40, &[20]))), answer(None)]);
        assert_eq!(live.devices.len(), 2);
    }
}
