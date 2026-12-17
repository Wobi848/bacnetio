//! The object list of a found device, read during the search: identifiers only, which is cheap, so
//! that the device's objects are known before anyone opens it (concept-explorer section 2.3).

use tokio::sync::mpsc::UnboundedSender;

use super::{Device, ObjectList};
use crate::address::{Address, Link};
use crate::connection::Client;
use crate::failure;
use crate::limits::{self, Limits};
use crate::object_list::{self, Pace, Partial};
use crate::observe::Event;

/// MAC length of a station on MS/TP behind a router: one octet.
const MSTP_MAC_LENGTH: usize = 1;

/// Device, entries read so far, and all entries once the device told.
pub type Listed = (u32, usize, Option<usize>);

impl ObjectList {
    pub(super) fn failed(reason: String) -> Self {
        ObjectList {
            error: Some(reason),
            ..ObjectList::default()
        }
    }

    /// The list as far as it is read, complete or stopped part way (`error`).
    pub fn of(list: Partial, error: Option<String>) -> Self {
        if error.is_none() && list.is_complete() {
            return ObjectList {
                read: list.objects.len(),
                total: Some(list.objects.len()),
                objects: Some(list.objects),
                in_parts: list.in_parts,
                error: None,
                partial: Vec::new(),
                missing: Vec::new(),
                silent: false,
            };
        }
        ObjectList {
            silent: list.silent && error.is_some(),
            read: list.objects.len(),
            total: list.count.map(|count| count as usize),
            objects: None,
            in_parts: list.in_parts,
            error,
            partial: list.objects,
            missing: list.missing,
        }
    }

    /// Entries asked for so far, answered or not: where a list that stopped goes on.
    pub fn asked(&self) -> usize {
        match &self.objects {
            Some(objects) => objects.len(),
            None => self.partial.len() + self.missing.len(),
        }
    }

    /// What is read of the list, for going on after its last entry.
    pub fn known(&self) -> Partial {
        match &self.objects {
            Some(objects) => Partial {
                count: Some(objects.len() as u32),
                objects: objects.clone(),
                missing: Vec::new(),
                in_parts: self.in_parts,
                silent: false,
            },
            None => Partial {
                count: self.total.and_then(|total| u32::try_from(total).ok()),
                objects: self.partial.clone(),
                missing: self.missing.clone(),
                in_parts: self.in_parts,
                silent: false,
            },
        }
    }
}

/// The MS/TP bus a device's requests go over: the trunk bacnetio is on, or the one behind a router.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bus {
    Trunk,
    /// Behind this router, told by the device's one-octet MAC.
    Router(Address),
}

/// The MS/TP bus of a device, none on BACnet/IP.
pub fn mstp_bus(device: &Device) -> Option<Bus> {
    if device.address.link() == Link::Mstp {
        return Some(Bus::Trunk);
    }
    device
        .remote
        .as_ref()
        .filter(|remote| remote.mac.len() == MSTP_MAC_LENGTH)
        .map(|_| Bus::Router(device.address))
}

/// Small requests for a device on MS/TP. At 9600 baud a long answer runs into the timeout before
/// it could fail, so a list read in parts is asked for entry by entry.
pub fn pace_of(device: &Device) -> Pace {
    Pace {
        small: mstp_bus(device).is_some(),
        ..Pace::default()
    }
}

/// Reads the list and reports how far it is on `listed`. A failure ends up in the result with the
/// entries read until then, because one device without a list must not stop the search.
pub async fn read_object_list(
    client: &Client,
    instance: u32,
    pace: Pace,
    listed: &UnboundedSender<Listed>,
) -> ObjectList {
    let limits = limits::read_limits(client, instance)
        .await
        .unwrap_or(Limits::ASSUMED);
    let observe = |event: Event<'_>| {
        if let Event::Listed { read, total } = event {
            // nobody listens only once the search has gone, and then nobody needs this
            let _ = listed.send((instance, read, total));
        }
    };
    let mut list = Partial::default();
    let read = object_list::read_on(client, instance, limits, pace, &mut list, &observe).await;
    ObjectList::of(list, read.err().map(|error| failure::chain(&error)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{Details, RemoteStation};
    use bacnet_types::enums::ObjectType;
    use bacnet_types::primitives::ObjectIdentifier;

    fn device(address: Address, remote: Option<RemoteStation>) -> Device {
        Device {
            instance: 1,
            address,
            remote,
            answered_who_is: true,
            details: Details::default(),
            objects: ObjectList::default(),
        }
    }

    #[test]
    fn devices_on_mstp_are_asked_in_small_parts() {
        let router: Address = "10.0.0.1:47808".parse().unwrap();
        let behind = |mac: Vec<u8>| Some(RemoteStation { network: 36, mac });
        assert!(pace_of(&device(Address::Mstp(18), None)).small);
        assert!(pace_of(&device(router, behind(vec![18]))).small);
        assert!(!pace_of(&device(router, behind(vec![10, 0, 1, 5, 0xBA, 0xC0]))).small);
        assert!(!pace_of(&device(router, None)).small);
    }

    #[test]
    fn devices_share_a_bus_on_the_trunk_and_behind_the_same_router() {
        let router: Address = "10.0.0.1:47808".parse().unwrap();
        let other: Address = "10.0.0.2:47808".parse().unwrap();
        let behind = |mac: Vec<u8>| Some(RemoteStation { network: 36, mac });
        assert_eq!(mstp_bus(&device(Address::Mstp(18), None)), Some(Bus::Trunk));
        assert_eq!(mstp_bus(&device(Address::Mstp(19), None)), Some(Bus::Trunk));
        assert_eq!(
            mstp_bus(&device(router, behind(vec![18]))),
            Some(Bus::Router(router))
        );
        assert_ne!(
            mstp_bus(&device(router, behind(vec![18]))),
            mstp_bus(&device(other, behind(vec![18])))
        );
        assert_eq!(
            mstp_bus(&device(router, behind(vec![10, 0, 1, 5, 0xBA, 0xC0]))),
            None
        );
        assert_eq!(mstp_bus(&device(router, None)), None);
    }

    #[test]
    fn a_list_read_part_way_is_kept_for_going_on() {
        let object = |instance| ObjectIdentifier::new(ObjectType::ANALOG_INPUT, instance).unwrap();
        let part = Partial {
            count: Some(4),
            objects: vec![object(1)],
            missing: vec![2],
            in_parts: true,
            silent: false,
        };
        let list = ObjectList::of(part.clone(), Some("timeout".into()));
        assert_eq!(
            (list.read, list.total, list.objects.as_ref()),
            (1, Some(4), None)
        );
        // the entry without an answer was asked for all the same
        assert_eq!(list.asked(), 2);
        assert_eq!(list.known(), part);
        let whole = Partial {
            count: Some(1),
            missing: Vec::new(),
            ..part
        };
        let list = ObjectList::of(whole.clone(), None);
        assert_eq!(list.objects, Some(vec![object(1)]));
        assert!(list.partial.is_empty());
        assert_eq!(list.known(), whole);
    }
}
