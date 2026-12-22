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

fn collided(event: DeviceCollisionEvent) -> [DiscoveredDevice; 2] {
    [event.retained, event.incoming]
}

fn answered(event: DeviceEvent) -> [DiscoveredDevice; 1] {
    [event.device]
}

/// Passes on what `receiver` has now; adds what it missed to `missed`.
fn empty<T: Clone, const N: usize>(
    receiver: &mut Receiver<T>,
    take: fn(T) -> [DiscoveredDevice; N],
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

    /// The next device heard.
    pub async fn next(&mut self) -> Option<DiscoveredDevice> {
        self.devices.recv().await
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
