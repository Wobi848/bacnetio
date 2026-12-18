//! Narrowing a search for large or slow sites: device IDs, network numbers, one address, and
//! whether the object lists are read too. A search of device IDs, networks or one address adds
//! what it finds to the site searched before; the devices it does not ask stay as they were.

use std::collections::HashSet;

use serde::Deserialize;
use serde_json::{Map, Value};

use super::ApiError;
use super::json::DeviceView;
use super::remembered::devices_of;
use super::scanning::{Refusal, RouterView, ScanView};
use super::session::AppState;
use super::site::kept_site;
use crate::address::Address;
use crate::diagnosis::Note;
use crate::scan::{Device, Reach, Search, networks_text};

/// What every search request may add to narrow the search, over IP, MS/TP or BACnet/SC.
#[derive(Deserialize, Default)]
pub struct NarrowRequest {
    /// Only devices with an ID from `id_from` to `id_to`.
    id_from: Option<u32>,
    id_to: Option<u32>,
    /// Only the devices on this network number, behind a router; `networks` with one number.
    network: Option<u16>,
    /// Only the devices on these network numbers, behind routers.
    networks: Option<Vec<u16>>,
    /// Read each device's object list during the search; off unless true, so that a search finds
    /// what is there and stops (concept-search-stages.md 2.1).
    object_lists: Option<bool>,
}

impl NarrowRequest {
    /// The search asked for, checked; `address` is the one address to ask instead of everyone.
    pub(super) fn search(&self, address: Option<Address>) -> Result<Search, ApiError> {
        let networks = match (self.network, &self.networks) {
            (Some(_), Some(_)) => {
                return Err(ApiError::bad_request("give network or networks, not both"));
            }
            (Some(network), None) => vec![network],
            (None, networks) => networks.clone().unwrap_or_default(),
        };
        Search::checked(
            self.id_from,
            self.id_to,
            networks,
            address,
            self.object_lists.unwrap_or(false),
        )
        .map_err(ApiError::bad_request)
    }
}

/// The note that says what a search asked when it only adds to the site.
pub(super) fn adds_note(search: &Search) -> Note {
    Note::SearchAdds {
        ids: search.instances,
        network: match &search.reach {
            Reach::Networks(networks) => Some(networks_text(networks)),
            _ => None,
        },
        address: match &search.reach {
            Reach::Address(address) => Some(address.shown()),
            _ => None,
        },
    }
}

/// The site a narrowed search adds to, as it was before the search.
#[derive(Default)]
pub(super) struct Earlier {
    devices: Vec<Device>,
    view: EarlierView,
    pub points: Map<String, Value>,
}

/// The parts of a remembered search a narrowed one keeps; notes belong to each search alone.
#[derive(Deserialize, Default)]
struct EarlierView {
    #[serde(default)]
    devices: Vec<DeviceView>,
    #[serde(default)]
    routers: Vec<RouterView>,
    #[serde(default)]
    refused: Vec<Refusal>,
}

impl AppState {
    /// The site searched before under `scope`: the one shown, or the one kept in the data folder.
    pub(super) fn earlier_search(&self, scope: &str) -> Earlier {
        let shown = crate::locked(&self.site)
            .as_ref()
            .filter(|site| site.name == scope)
            .map(|site| (site.scan.clone(), site.points.clone()));
        if let Some((scan, points)) = shown {
            return Earlier {
                devices: crate::locked(&self.devices).clone(),
                view: scan.map(view_of).unwrap_or_default(),
                points,
            };
        }
        let Some(site) = self
            .data_dir
            .as_deref()
            .and_then(|dir| kept_site(dir, scope))
        else {
            return Earlier::default();
        };
        Earlier {
            devices: site.scan.as_ref().map(devices_of).unwrap_or_default(),
            view: site.scan.map(view_of).unwrap_or_default(),
            points: site.points,
        }
    }
}

/// The earlier search as a narrowed one keeps it; one that cannot be read is left out, with a
/// warning, and the narrowed search then lists only what it finds.
fn view_of(scan: Value) -> EarlierView {
    EarlierView::deserialize(scan).unwrap_or_else(|reason| {
        crate::messages::notice!(
            "Warning: the earlier search cannot be read and is not kept: {reason}"
        );
        EarlierView::default()
    })
}

impl Earlier {
    /// The device IDs of the site before the search; none for the first search of a site.
    pub(super) fn known_instances(&self) -> HashSet<u32> {
        self.view
            .devices
            .iter()
            .map(|device| device.instance)
            .collect()
    }

    /// The devices and the view of a narrowed search, with what was found before and not again.
    pub(super) fn add(self, found: Vec<Device>, view: ScanView) -> (Vec<Device>, ScanView) {
        let mut devices = added_to(self.devices, found, |device| device.instance);
        devices.sort_by_key(|device| (device.instance, device.address));
        let earlier = self.view;
        let view = view.added_to(earlier.devices, earlier.routers, earlier.refused);
        (devices, view)
    }
}

/// The `earlier` entries not `found` again, by `key`, followed by all found now.
pub(super) fn added_to<T, K: PartialEq>(
    earlier: Vec<T>,
    found: Vec<T>,
    key: impl Fn(&T) -> K,
) -> Vec<T> {
    let mut merged: Vec<T> = earlier
        .into_iter()
        .filter(|before| !found.iter().any(|now| key(now) == key(before)))
        .collect();
    merged.extend(found);
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan;
    use std::net::{Ipv4Addr, SocketAddrV4};

    fn request(text: &str) -> NarrowRequest {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn a_narrowed_search_is_checked_at_the_server() {
        let address = Address::Ip(SocketAddrV4::new(Ipv4Addr::new(10, 0, 0, 5), 47808));
        let everything = request("{}").search(None).ok().unwrap();
        assert_eq!(everything.reach, Reach::Everywhere);
        assert!(!everything.read_lists && everything.instances.is_none());
        assert!(
            request(r#"{"object_lists": true}"#)
                .search(None)
                .ok()
                .unwrap()
                .read_lists
        );

        let network = request(r#"{"network": 36, "object_lists": false, "id_from": 18}"#)
            .search(None)
            .ok()
            .unwrap();
        assert_eq!(network.reach, Reach::Networks(vec![36]));
        assert_eq!(network.instances, Some((18, scan::MAX_INSTANCE)));
        assert!(!network.read_lists);
        let networks = request(r#"{"networks": [170, 166, 171]}"#)
            .search(None)
            .ok()
            .unwrap();
        assert_eq!(networks.reach, Reach::Networks(vec![166, 170, 171]));
        assert_eq!(
            adds_note(&networks),
            Note::SearchAdds {
                ids: None,
                network: Some("166, 170, 171".to_string()),
                address: None
            }
        );
        let at = request("{}").search(Some(address)).ok().unwrap();
        assert_eq!(at.reach, Reach::Address(address));

        for refused in [
            r#"{"network": 0}"#,
            r#"{"network": 65535}"#,
            r#"{"networks": [36, 0]}"#,
            r#"{"network": 36, "networks": [37]}"#,
            r#"{"id_from": 20, "id_to": 10}"#,
            r#"{"id_to": 4194303}"#,
        ] {
            assert!(request(refused).search(None).is_err(), "{refused}");
        }
        assert!(request(r#"{"network": 5}"#).search(Some(address)).is_err());
        assert!(
            request(r#"{"networks": [5]}"#)
                .search(Some(address))
                .is_err()
        );
    }

    #[test]
    fn what_is_found_again_replaces_what_was_found_before() {
        let merged = added_to(
            vec![(1, "old"), (2, "old")],
            vec![(2, "new"), (3, "new")],
            |entry| entry.0,
        );
        assert_eq!(merged, vec![(1, "old"), (2, "new"), (3, "new")]);
    }
}
