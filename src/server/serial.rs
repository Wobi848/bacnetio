//! MS/TP over HTTP (docs/concept-mstp.md): the serial ports to choose from, and listening to a
//! trunk, which sends nothing.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use bacnet_types::enums::ObjectType;
use bacnet_types::primitives::ObjectIdentifier;
use serde::{Deserialize, Serialize};

use super::ApiError;
use super::narrowing::NarrowRequest;
use super::scanning::{begin_scan, search_link, spawn_scan};
use super::session::{ScanStatus, Shared};
use super::writing::record_command;
use crate::connection::{Client, Trunk};
use crate::mstp::{self, Heard, SerialPortChoice, TokenTiming};
use crate::scan::{Search, WILDCARD_INSTANCE};

/// A port the browser tests' simulator opened (a pseudo-terminal), listed beside the real ones
/// only with `--test-loopback`: the system lists no pseudo-terminals as serial ports.
const TEST_PORT_VARIABLE: &str = "BACNETIO_TEST_SERIAL";

/// What was being done and why it failed, without the layers in between, which repeat both.
fn in_words(error: &anyhow::Error) -> String {
    let cause = error.root_cause().to_string();
    let done = error.to_string();
    if done == cause {
        done
    } else {
        format!("{done}: {cause}")
    }
}

fn ports(loopback: bool) -> Result<Vec<SerialPortChoice>, ApiError> {
    let mut ports = mstp::serial_ports().map_err(|error| ApiError::internal(in_words(&error)))?;
    if loopback
        && let Ok(name) = std::env::var(TEST_PORT_VARIABLE)
        && !name.is_empty()
    {
        ports.insert(
            0,
            SerialPortChoice {
                name,
                description: Some("Simulator".to_string()),
                usb: true,
            },
        );
    }
    Ok(ports)
}

pub async fn serial_ports(
    State(state): State<Shared>,
) -> Result<Json<Vec<SerialPortChoice>>, ApiError> {
    Ok(Json(ports(state.loopback)?))
}

#[derive(Deserialize)]
pub struct ListenRequest {
    port: String,
    /// One speed to listen at; all of them, most common first, when left out.
    baud: Option<u32>,
}

/// Only a port the system lists: the name is opened as a file.
fn check_port(state: &Shared, port: &str) -> Result<(), ApiError> {
    if ports(state.loopback)?
        .iter()
        .any(|listed| listed.name == port)
    {
        return Ok(());
    }
    Err(ApiError::bad_request(format!(
        "{port} is not a serial port of this computer"
    )))
}

pub async fn listen(
    State(state): State<Shared>,
    Json(request): Json<ListenRequest>,
) -> Result<Json<Heard>, ApiError> {
    check_port(&state, &request.port)?;
    if state
        .trunk()
        .await
        .is_some_and(|trunk| trunk.port == request.port)
    {
        return Err(ApiError::conflict(
            "bacnetio is on this trunk: leave it before listening again",
        ));
    }
    let speeds = match request.baud {
        Some(baud) => vec![mstp::check_speed(baud).map_err(ApiError::bad_request)?],
        None => mstp::SPEEDS.to_vec(),
    };
    let port = request.port;
    let open = |baud| mstp::open_receive_only(&port, baud);
    let heard = mstp::listen(open, &speeds, mstp::LISTEN_PER_SPEED)
        .await
        .map_err(|error| ApiError::conflict(in_words(&error)))?;
    *crate::locked(&state.heard) = Some((port, heard.clone()));
    Ok(Json(heard))
}

#[derive(Deserialize)]
pub struct SearchRequest {
    port: String,
    baud: u32,
    station: u8,
    /// The highest master address bacnetio polls for; left out, the one of the trunk bacnetio is
    /// on, else the one listening proposed.
    max_master: Option<u8>,
    #[serde(flatten)]
    narrow: NarrowRequest,
    #[serde(flatten)]
    timing: crate::waiting::Timing,
}

/// Joins the trunk as `station` and searches it, once listening has heard it at that speed and
/// nobody at that address. Joining and leaving go into the log.
pub async fn search(
    State(state): State<Shared>,
    Json(request): Json<SearchRequest>,
) -> Result<StatusCode, ApiError> {
    check_port(&state, &request.port)?;
    let search = request.narrow.search(None)?;
    let timing = request.timing.checked().map_err(ApiError::bad_request)?;
    let current = state.trunk().await;
    let heard = crate::locked(&state.heard)
        .clone()
        .filter(|(port, _)| *port == request.port)
        .map(|(_, heard)| heard);
    let max_master = request
        .max_master
        .or_else(|| {
            let trunk = current.as_ref().filter(|trunk| trunk.port == request.port);
            trunk.map(|trunk| trunk.max_master)
        })
        .or_else(|| heard.as_ref().map(|heard| heard.proposed_max_master))
        .unwrap_or(mstp::MAX_MASTER);
    let trunk = Trunk {
        port: request.port,
        baud: request.baud,
        station: request.station,
        max_master,
    };
    // searching again on the trunk bacnetio is on takes nothing new from it
    let joined = current.as_ref() == Some(&trunk);
    if !joined {
        let heard = heard.ok_or_else(|| ApiError::conflict("listen to the trunk first"))?;
        mstp::may_join(&heard, trunk.baud, trunk.station).map_err(ApiError::conflict)?;
        mstp::check_max_master(trunk.station, trunk.max_master).map_err(ApiError::bad_request)?;
    }
    let scope = site_name(&trunk);
    begin_scan(&state)?;
    let client = match state
        .join(&trunk, state.timings(Some(&scope), timing))
        .await
    {
        Ok(client) => client,
        Err(error) => {
            let reason = in_words(&error);
            state.set_scan(ScanStatus::Failed(reason.clone()));
            return Err(ApiError::device(reason));
        }
    };
    if !joined {
        log_trunk(&state, &trunk, "Joined");
    }
    spawn_search(state, scope, client, search);
    Ok(StatusCode::ACCEPTED)
}

/// Searches the trunk bacnetio is on over its open connection.
pub(super) fn search_joined(
    state: Shared,
    trunk: &Trunk,
    client: Arc<Client>,
    search: Search,
) -> Result<(), ApiError> {
    begin_scan(&state)?;
    spawn_search(state, site_name(trunk), client, search);
    Ok(())
}

/// What the site found on a trunk is named.
fn site_name(trunk: &Trunk) -> String {
    format!("{} · {}", trunk.port, trunk.baud)
}

fn spawn_search(state: Shared, scope: String, client: Arc<Client>, search: Search) {
    spawn_scan(state, scope, search.clone(), move |state| async move {
        search_link(&state, &client, mstp::WHO_IS_WAIT, search).await
    });
}

/// The trunk bacnetio is on and how it keeps the token ring's timing; or the trunk whose adapter
/// was pulled out.
#[derive(Serialize)]
pub struct OnTrunk {
    #[serde(flatten)]
    trunk: Trunk,
    /// `null` once the adapter is gone: there is no ring to keep the timing of.
    timing: Option<TokenTiming>,
    /// The adapter was pulled out (or the serial line ended): bacnetio is no longer on the trunk,
    /// and joining it again needs listening first.
    adapter_lost: bool,
}

/// The trunk bacnetio is on, or the one it lost with its adapter, or `null`.
pub async fn trunk(State(state): State<Shared>) -> Json<Option<OnTrunk>> {
    // the watcher looks every half second; an ask in between need not wait for it
    state.retire_lost_adapter().await;
    if let Some((trunk, timing)) = state.trunk_timing().await {
        return Json(Some(OnTrunk {
            trunk,
            timing,
            adapter_lost: false,
        }));
    }
    Json(state.lost_trunk().map(|trunk| OnTrunk {
        trunk,
        timing: None,
        adapter_lost: true,
    }))
}

/// Leaves the trunk and closes its port; nothing to do when bacnetio is on none.
pub async fn leave(State(state): State<Shared>) -> Result<StatusCode, ApiError> {
    let left = state
        .leave()
        .await
        .map_err(|error| ApiError::conflict(in_words(&error)))?;
    if let Some(trunk) = left {
        log_trunk(&state, &trunk, "Left");
    }
    Ok(StatusCode::NO_CONTENT)
}

/// The loss of the adapter goes into the log like the joining did.
pub(super) fn log_adapter_lost(state: &Shared, trunk: &Trunk) {
    let trunk_itself = ObjectIdentifier::new(ObjectType::DEVICE, WILDCARD_INSTANCE)
        .expect("wildcard instance is valid");
    let text = format!(
        "The adapter on {} is gone: bacnetio lost the MS/TP trunk it had joined as station {}",
        trunk.port, trunk.station
    );
    record_command(state, WILDCARD_INSTANCE, trunk_itself, text, None);
}

/// Joining a trunk takes part in its timing, so it is logged like a command, under no device.
pub(super) fn log_trunk(state: &Shared, trunk: &Trunk, done: &str) {
    let trunk_itself = ObjectIdentifier::new(ObjectType::DEVICE, WILDCARD_INSTANCE)
        .expect("wildcard instance is valid");
    let text = format!(
        "{done} the MS/TP trunk on {} at {} baud as station {}",
        trunk.port, trunk.baud, trunk.station
    );
    record_command(state, WILDCARD_INSTANCE, trunk_itself, text, None);
}
