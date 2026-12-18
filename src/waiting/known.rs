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

/// The last row of each device the library's table held, by instance.
#[derive(Default)]
pub(super) struct Known(Mutex<HashMap<u32, DiscoveredDevice>>);

impl Known {
    pub(super) fn note(&self, device: DiscoveredDevice) {
        let instance = device.object_identifier.instance_number();
        crate::locked(&self.0).insert(instance, device);
    }

    /// Notes `device` unless a row of it is noted already: that one is where the client itself
    /// last reached it.
    pub(super) fn note_new(&self, device: DiscoveredDevice) {
        let instance = device.object_identifier.instance_number();
        crate::locked(&self.0).entry(instance).or_insert(device);
    }

    pub(super) fn get(&self, instance: u32) -> Option<DiscoveredDevice> {
        crate::locked(&self.0).get(&instance).cloned()
    }

    pub(super) fn all(&self) -> Vec<DiscoveredDevice> {
        crate::locked(&self.0).values().cloned().collect()
    }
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
