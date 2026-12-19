//! Where bacnetio last reached each device, kept apart from the library's device table. That table
//! drops a device ten minutes after its last I-Am (bacnet-client purges it every five minutes), and
//! a new connection starts with an empty one: a device that did not announce itself again was then
//! "not in device table" for every read until bacnetio restarted. Before each request to a device
//! the client puts the device back into the table when the table lost it ([`super::Client`]).

use std::collections::HashMap;
use std::sync::Mutex;

use bacnet_client::client::BACnetClient;
use bacnet_client::discovery::{DiscoveredDevice, RoutedDeviceConfig};
use bacnet_services::who_is::DeviceInstanceRange;
use bacnet_transport::any::AnyTransport;
use bacnet_types::error::Error;

/// Where a row of a device points: its MAC, and the network and station behind a router.
type Place = (Vec<u8>, Option<u16>, Option<Vec<u8>>);

fn place(device: &DiscoveredDevice) -> Place {
    (
        device.mac_address.to_vec(),
        device.source_network,
        device.source_address.as_ref().map(|mac| mac.to_vec()),
    )
}

#[derive(Default)]
struct Rows {
    /// The last row of each device the library's table held, by instance.
    reached: HashMap<u32, DiscoveredDevice>,
    /// Where the device list put each device when it was told last, to see a newer finding. A device
    /// that left the list is forgotten, so it is a new finding when it comes back.
    listed: HashMap<u32, Vec<Place>>,
    /// The row of a device that the list found anew and the client has not asked at yet. The
    /// library may still hold the older row; this one is the newer finding.
    found_anew: HashMap<u32, DiscoveredDevice>,
}

#[derive(Default)]
pub(super) struct Known(Mutex<Rows>);

impl Known {
    /// Notes where the client reached `device`, unless the device list found it anew, at another
    /// place and later than `device` was seen: that row stays until the client asked there.
    pub(super) fn note(&self, device: DiscoveredDevice) {
        let instance = device.object_identifier.instance_number();
        let mut rows = crate::locked(&self.0);
        if newer_than(rows.found_anew.get(&instance), &device) {
            return;
        }
        rows.found_anew.remove(&instance);
        rows.reached.insert(instance, device);
    }

    /// The row the device list found anew, if `device` (the library's row) is an older finding at
    /// another place; the client puts it into the library's table instead.
    pub(super) fn found_anew_over(&self, device: &DiscoveredDevice) -> Option<DiscoveredDevice> {
        let instance = device.object_identifier.instance_number();
        let rows = crate::locked(&self.0);
        let anew = rows.found_anew.get(&instance)?;
        newer_than(Some(anew), device).then(|| anew.clone())
    }

    /// Notes the rows of the device list. A device whose places in the list changed since the list
    /// was told last was found anew (another router, another address): the new place wins over the
    /// row the client noted, unless that row is one of the places listed, as where several
    /// devices share an ID and the client was aimed at one of them, or was seen later than the
    /// list's findings. A list that did not change leaves the client's own row, the one it last
    /// reached the device at.
    pub(super) fn note_listed(&self, devices: Vec<DiscoveredDevice>) {
        let mut by_instance: HashMap<u32, Vec<DiscoveredDevice>> = HashMap::new();
        for device in devices {
            by_instance
                .entry(device.object_identifier.instance_number())
                .or_default()
                .push(device);
        }
        let mut rows = crate::locked(&self.0);
        rows.listed
            .retain(|instance, _| by_instance.contains_key(instance));
        rows.found_anew
            .retain(|instance, _| by_instance.contains_key(instance));
        for (instance, devices) in by_instance {
            let places: Vec<Place> = devices.iter().map(place).collect();
            if rows.listed.get(&instance) == Some(&places) {
                continue;
            }
            let own_is_current = rows.reached.get(&instance).is_some_and(|own| {
                places.contains(&place(own))
                    || devices
                        .iter()
                        .all(|listed| own.last_seen > listed.last_seen)
            });
            if !own_is_current && let Some(first) = devices.into_iter().next() {
                rows.reached.insert(instance, first.clone());
                rows.found_anew.insert(instance, first);
            }
            rows.listed.insert(instance, places);
        }
    }

    pub(super) fn get(&self, instance: u32) -> Option<DiscoveredDevice> {
        crate::locked(&self.0).reached.get(&instance).cloned()
    }

    pub(super) fn all(&self) -> Vec<DiscoveredDevice> {
        crate::locked(&self.0).reached.values().cloned().collect()
    }
}

/// Whether `anew` is a row at another place than `device` and was seen later.
fn newer_than(anew: Option<&DiscoveredDevice>, device: &DiscoveredDevice) -> bool {
    anew.is_some_and(|anew| place(anew) != place(device) && anew.last_seen > device.last_seen)
}

/// Puts `device` back into the table of `client`. A device behind a router comes back with the
/// limits it announced; a local one only with the library's stand-in limits (1476 bytes, no
/// segmentation), so it is asked at its address to announce its own again, without waiting.
pub(super) async fn restore(
    client: &BACnetClient<AnyTransport>,
    device: &DiscoveredDevice,
) -> Result<(), Error> {
    let instance = device.object_identifier.instance_number();
    if let (Some(network), Some(station)) = (device.source_network, &device.source_address) {
        return client
            .add_routed_device(RoutedDeviceConfig {
                instance,
                router_mac: device.mac_address.to_vec(),
                remote_network: network,
                remote_mac: station.to_vec(),
                max_apdu_length: device.max_apdu_length,
                segmentation_supported: device.segmentation_supported,
                max_segments_accepted: device.max_segments_accepted,
            })
            .await;
    }
    client.add_device(instance, &device.mac_address).await?;
    let range = DeviceInstanceRange::new(instance, instance)?;
    if let Err(reason) = client
        .who_is_directed(&device.mac_address, Some(range))
        .await
    {
        crate::messages::notice!(
            "Warning: cannot ask device {instance} again at its address: {reason}"
        );
    }
    Ok(())
}
