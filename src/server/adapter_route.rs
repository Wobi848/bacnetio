//! Which adapter the system sends from to an address, so that the page can say before a search that
//! another one is chosen (docs/concept-search-settings.md): the BACnet library takes answers only
//! for the chosen adapter's address.

use std::net::Ipv4Addr;

use axum::Json;
use axum::extract::{Query, State};
use serde::{Deserialize, Serialize};

use super::ApiError;
use super::session::Shared;
use crate::connection;
use crate::interfaces::{self, Subnet};

#[derive(Deserialize)]
pub struct RouteQuery {
    /// An IP, IP:PORT or subnet, as the search settings' BBMD and plant subnet take them.
    #[serde(default)]
    to: String,
}

#[derive(Serialize)]
pub struct RouteView {
    ip: String,
    name: String,
}

/// The adapter of the list that reaches `to`; `null` without a route, or when the system would send
/// from an address no listed adapter has.
pub async fn route(
    State(state): State<Shared>,
    Query(query): Query<RouteQuery>,
) -> Result<Json<Option<RouteView>>, ApiError> {
    let destination = destination(query.to.trim()).map_err(ApiError::bad_request)?;
    let internal = |error: std::io::Error| ApiError::internal(error.to_string());
    let Some(source) = interfaces::source_for(destination).map_err(internal)? else {
        return Ok(Json(None));
    };
    let adapters = interfaces::list(state.loopback).map_err(internal)?;
    Ok(Json(interfaces::with_address(&adapters, source).map(
        |adapter| RouteView {
            ip: adapter.ip.to_string(),
            name: adapter.name.clone(),
        },
    )))
}

fn destination(to: &str) -> Result<Ipv4Addr, String> {
    if to.is_empty() {
        return Err("give an IP address or a subnet as `to`".into());
    }
    let address = if to.contains('/') {
        Subnet::parse(to)?.first_host()
    } else {
        *connection::parse_address(to)?.ip()
    };
    if address.is_unspecified() {
        return Err(format!("{to} is no address to send to"));
    }
    Ok(address)
}
