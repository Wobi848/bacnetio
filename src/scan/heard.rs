//! Every I-Am as the client takes it in, so that none of two devices with one ID is lost.
//!
//! The client keeps one row per ID. A second device with the ID is dropped as a collision, or, when
//! it comes from the same network and station behind another router, replaces the row. Both are
//! only told through channels of 64 notices, which a slow reader misses. A task of its own empties
//! them at once into a channel that never fills, so a burst of answers loses none.

use bacnet_client::client::{DeviceCollisionEvent, DeviceEvent};
use bacnet_client::discovery::DiscoveredDevice;
use tokio::sync::broadcast::{
    Receiver,
    error::{RecvError, TryRecvError},
};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use crate::connection::Client;

pub(super) struct Heard {
    devices: mpsc::UnboundedReceiver<DiscoveredDevice>,
    /// What stops the task, and the task, which gives the number of notices it missed; none once
    /// it was stopped.
    task: Option<(oneshot::Sender<()>, JoinHandle<u64>)>,
}

/// The device the client kept and the one it dropped. A kept row with vendor 0 was put into the
/// table by a request of ours (a read of a device the search had cleared, `restore`), not heard:
/// it is where the device was before, no device that answered now. A device that answered was told
/// by its own answer already.
fn collided(event: DeviceCollisionEvent) -> Vec<DiscoveredDevice> {
    let heard = event.retained.vendor_id != 0;
    heard
        .then_some(event.retained)
        .into_iter()
        .chain([event.incoming])
        .collect()
}

fn answered(event: DeviceEvent) -> Vec<DiscoveredDevice> {
    vec![event.device]
}

/// Passes on what `receiver` has now; adds what it missed to `missed`.
fn empty<T: Clone>(
    receiver: &mut Receiver<T>,
    take: fn(T) -> Vec<DiscoveredDevice>,
    forward: &mpsc::UnboundedSender<DiscoveredDevice>,
    missed: &mut u64,
) {
    loop {
        match receiver.try_recv() {
            Ok(event) => take(event).into_iter().for_each(|device| {
                let _ = forward.send(device);
            }),
            Err(TryRecvError::Lagged(count)) => *missed += count,
            Err(TryRecvError::Empty | TryRecvError::Closed) => return,
        }
    }
}

impl Heard {
    /// Starts listening; call it before the Who-Is goes out.
    pub fn listen(client: &Client) -> Self {
        let mut collisions = client.device_collision_events();
        let mut answers = client.device_events();
        let (forward, devices) = mpsc::unbounded_channel();
        let (stop, mut stopped) = oneshot::channel();
        let task = tokio::spawn(async move {
            let mut missed = 0;
            loop {
                tokio::select! {
                    event = collisions.recv() => match event {
                        Ok(event) => collided(event).into_iter().for_each(|device| {
                            let _ = forward.send(device);
                        }),
                        Err(RecvError::Lagged(count)) => missed += count,
                        Err(RecvError::Closed) => return missed,
                    },
                    event = answers.recv() => match event {
                        Ok(event) => answered(event).into_iter().for_each(|device| {
                            let _ = forward.send(device);
                        }),
                        Err(RecvError::Lagged(count)) => missed += count,
                        Err(RecvError::Closed) => return missed,
                    },
                    _ = &mut stopped => break,
                }
            }
            // what the client had sent before the stop
            empty(&mut collisions, collided, &forward, &mut missed);
            empty(&mut answers, answered, &forward, &mut missed);
            missed
        });
        Heard {
            devices,
            task: Some((stop, task)),
        }
    }

    /// The devices heard since the last call, all that wait in one go, so that a burst of answers
    /// is taken in once; waits for the first. None once nothing more can come.
    pub async fn next_batch(&mut self) -> Option<Vec<DiscoveredDevice>> {
        let mut batch = Vec::new();
        (self.devices.recv_many(&mut batch, usize::MAX).await > 0).then_some(batch)
    }

    /// Stops listening and gives what was heard and not taken yet; the next call gives none. Tells
    /// in the messages when the client's channels overflowed anyway.
    pub async fn finish(&mut self) -> Vec<DiscoveredDevice> {
        let Some((stop, task)) = self.task.take() else {
            return Vec::new();
        };
        let _ = stop.send(());
        let missed = task.await.unwrap_or(0);
        if missed > 0 {
            crate::messages::notice!(
                "Warning: {missed} answers of devices were missed in a burst; search again to find all devices that share an ID"
            );
        }
        let mut rest = Vec::new();
        while let Ok(device) = self.devices.try_recv() {
            rest.push(device);
        }
        rest
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bacnet_types::enums::{ObjectType, Segmentation};
    use bacnet_types::{MacAddr, primitives::ObjectIdentifier};
    use std::time::Instant;

    fn row(vendor_id: u16, last: u8) -> DiscoveredDevice {
        DiscoveredDevice {
            object_identifier: ObjectIdentifier::new(ObjectType::DEVICE, 7).unwrap(),
            mac_address: MacAddr::from_slice(&[10, 0, 0, last, 0xBA, 0xC0]),
            max_apdu_length: 480,
            segmentation_supported: Segmentation::NONE,
            max_segments_accepted: None,
            vendor_id,
            last_seen: Instant::now(),
            source_network: None,
            source_address: None,
        }
    }

    #[test]
    fn a_row_a_read_put_back_into_the_table_was_not_heard() {
        let restored = row(0, 1);
        let incoming = row(5, 2);
        let told = collided(DeviceCollisionEvent {
            retained: restored,
            incoming: incoming.clone(),
        });
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].mac_address, incoming.mac_address);
    }

    #[test]
    fn both_rows_of_a_collision_between_answers_are_heard() {
        let told = collided(DeviceCollisionEvent {
            retained: row(5, 1),
            incoming: row(5, 2),
        });
        assert_eq!(told.len(), 2);
    }
}
