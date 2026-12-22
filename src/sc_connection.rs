//! The connection to the hub of a BACnet/SC network (docs/concept-sc.md), into the same client as
//! BACnet/IP and MS/TP, and why it failed in words.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use bacnet_client::client::BACnetClient;
use bacnet_transport::any::AnyTransport;
use bacnet_transport::sc::{ScActiveHub, ScConnectionState, ScReconnectConfig, ScTransport};
use bacnet_transport::sc_tls::{ScNodeTlsConfig, TlsWebSocket};

use crate::connection::{Client, Connection};
use crate::hub_networks::{
    LOOKUP_FAILURE, Remembered, TCP_FAILURE, leads_on, order, own_networks, share,
};
use crate::sc_identity::Identity;
use crate::waiting::{IP_WAIT, Timings};

/// How long a dial of an SC hub may take: the lookup, the socket, and the TLS and WebSocket
/// handshake, in all the networks tried together.
const SC_CONNECT_WAIT: Duration = Duration::from_secs(10);

/// After the connection drops: again after 1 s, then less often up to every 30 s, for as long as
/// bacnetio is on the network; with a failover hub the library turns to it when the primary stays
/// away, and back when it returns (Annex AB.5.2).
const RECONNECT: ScReconnectConfig = ScReconnectConfig {
    initial_delay_ms: 1_000,
    max_delay_ms: 30_000,
    max_retries: u32::MAX,
};

/// The hubs of an SC network: the primary, and the failover hub where the site has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hubs {
    pub primary: String,
    pub failover: Option<String>,
}

/// The state of the connection to the hub, for the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct HubStatus {
    /// Connected now; otherwise bacnetio is connecting again by itself.
    pub connected: bool,
    /// On the failover hub, or dialling it.
    pub failover: bool,
}

/// Connects to the hub of a BACnet/SC network (docs/concept-sc.md) as `identity`, with the
/// certificates in `tls`: the primary hub, or the failover hub when the primary does not answer.
/// The reason given is the primary's. It waits for answers as `timings` say, as long as over IP
/// without a value set.
pub async fn open_sc(
    hubs: &Hubs,
    tls: ScNodeTlsConfig,
    identity: Identity,
    timings: Timings,
) -> anyhow::Result<Connection> {
    let (primary_way, failover_way) = (
        Arc::new(Remembered::default()),
        Arc::new(Remembered::default()),
    );
    let (socket, initial) = match dial(&hubs.primary, &tls, &primary_way).await {
        Ok(socket) => (socket, ScActiveHub::Primary),
        Err(primary) => match &hubs.failover {
            Some(failover) => match dial(failover, &tls, &failover_way).await {
                Ok(socket) => (socket, ScActiveHub::Failover),
                Err(_) => return Err(primary),
            },
            None => return Err(primary),
        },
    };
    let mut transport = ScTransport::new(socket, identity.vmac)
        .with_device_uuid(identity.uuid)
        .with_initial_hub(initial)
        .with_reconnect(RECONNECT)
        .with_connector(connector(&hubs.primary, &tls, primary_way));
    if let Some(failover) = &hubs.failover {
        transport = transport.with_failover_connector(connector(failover, &tls, failover_way));
    }
    let client = BACnetClient::generic_builder()
        .transport(AnyTransport::Sc(Box::new(transport)))
        .apdu_timeout_ms(timings.client_timeout_ms(IP_WAIT.timeout_ms))
        .apdu_retries(IP_WAIT.retries)
        .build()
        .await
        .with_context(|| format!("the hub at {} did not take bacnetio in", hubs.primary))?;
    Ok(Connection {
        client: Arc::new(Client::new(client, IP_WAIT, timings)),
        local_port: 0,
        port_unavailable: None,
    })
}

/// The TLS and WebSocket connection to one hub, or why it failed in words.
async fn dial(
    hub: &str,
    tls: &ScNodeTlsConfig,
    remembered: &Remembered,
) -> anyhow::Result<TlsWebSocket> {
    reach(hub, tls, remembered)
        .await
        .map_err(|failure| match failure {
            Failure::Silent => anyhow::anyhow!(
                "the hub at {hub} did not answer within {} s",
                SC_CONNECT_WAIT.as_secs()
            ),
            Failure::Hub(error) => anyhow::anyhow!(hub_failure(hub, &error.to_string())),
        })
}

/// A fresh connection to `hub` for every attempt to connect again.
fn connector(
    hub: &str,
    tls: &ScNodeTlsConfig,
    remembered: Arc<Remembered>,
) -> impl Fn() -> std::pin::Pin<
    Box<dyn std::future::Future<Output = Result<TlsWebSocket, bacnet_types::error::Error>> + Send>,
> + Send
+ Sync
+ 'static {
    let (hub, tls) = (hub.to_string(), tls.clone());
    move || {
        let (hub, tls, remembered) = (hub.clone(), tls.clone(), remembered.clone());
        Box::pin(async move {
            reach(&hub, &tls, &remembered)
                .await
                .map_err(|failure| match failure {
                    Failure::Silent => bacnet_types::error::Error::Timeout(SC_CONNECT_WAIT),
                    Failure::Hub(error) => error,
                })
        })
    }
}

/// Why no network reached the hub.
enum Failure {
    /// Nothing answered in the time given.
    Silent,
    /// The crate's error.
    Hub(bacnet_types::error::Error),
}

/// Dials the hub over the network Android prefers and, when it does not answer there at the TCP
/// stage or in time, in each other network the app names, within `SC_CONNECT_WAIT` altogether:
/// each try gets an equal part of what is left, so a network that fails at once leaves its time to
/// the next. The way that worked is tried first the next time. The failure is that of the preferred
/// network, as without other networks; a failure of the hub itself (TLS, its certificate, its
/// answer) ends the dial at once, as the hub is the same in every network.
async fn reach(
    hub: &str,
    tls: &ScNodeTlsConfig,
    remembered: &Remembered,
) -> Result<TlsWebSocket, Failure> {
    let tries = order(remembered.get(), &own_networks());
    let ends = tokio::time::Instant::now() + SC_CONNECT_WAIT;
    let mut preferred = None;
    for (index, attempt) in tries.iter().enumerate() {
        let wait = share(
            ends.saturating_duration_since(tokio::time::Instant::now()),
            tries.len() - index,
        );
        let failure = match tokio::time::timeout(wait, connect_in(attempt.handle, hub, tls)).await {
            Ok(Ok(socket)) => {
                remembered.set(attempt.way);
                return Ok(socket);
            }
            Ok(Err(error)) if leads_on(&error.to_string()) => Failure::Hub(error),
            Ok(Err(error)) => return Err(Failure::Hub(error)),
            Err(_) => Failure::Silent,
        };
        if attempt.handle.is_none() {
            preferred = Some(failure);
        }
    }
    Err(preferred.unwrap_or(Failure::Silent))
}

/// One try: over the preferred network without a handle, else in the network of the handle.
async fn connect_in(
    handle: Option<u64>,
    hub: &str,
    tls: &ScNodeTlsConfig,
) -> Result<TlsWebSocket, bacnet_types::error::Error> {
    let connect = TlsWebSocket::connect(hub, tls.clone());
    match handle {
        Some(handle) => in_network(handle, connect).await,
        None => connect.await,
    }
}

#[cfg(target_os = "android")]
use crate::android_hub_dial::in_network;

/// Off Android the app names no network, so there is no handle to dial in.
#[cfg(not(target_os = "android"))]
async fn in_network<F: std::future::Future>(_handle: u64, dial: F) -> F::Output {
    dial.await
}

/// The state of the hub connection of an SC client; `None` on another link.
pub fn hub_status(client: &Client) -> Option<HubStatus> {
    let AnyTransport::Sc(transport) = client.transport() else {
        return None;
    };
    let status = transport.connection_status();
    Some(HubStatus {
        connected: status.state == ScConnectionState::Connected,
        failover: status.active_hub == Some(ScActiveHub::Failover),
    })
}

/// Why the hub could not be reached, in words, by the stage the connection failed at.
fn hub_failure(hub: &str, error: &str) -> String {
    if error.contains(LOOKUP_FAILURE) {
        format!("the name of the hub at {hub} is not known: check the address")
    } else if error.contains(TCP_FAILURE) {
        format!(
            "no hub answers at {hub}: check the address and that this computer or phone reaches it (VPN, \
             firewall, port)"
        )
    } else if error.contains("not valid for name") {
        format!(
            "the certificate of the hub at {hub} is made out to another name: use the hub's name \
             as the integrator gives it"
        )
    } else if error.contains("invalid peer certificate") {
        "the hub's certificate is not signed by the site CA you chose: wrong CA file, or not the \
         hub of this site"
            .to_string()
    } else if error.contains("received fatal alert") {
        "the hub refuses bacnetio's certificate: it is not from this site's CA, has run out, or \
         the hub does not admit it yet"
            .to_string()
    } else {
        format!("cannot connect to the hub at {hub}: {error}")
    }
}
