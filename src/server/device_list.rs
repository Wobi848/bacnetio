//! The device list the page shows, filtered at the server (docs/concept-device-list.md): one
//! filter for the page, the web API and the MCP tool, and the downloads that follow it.

use std::collections::HashSet;

use axum::Json;
use axum::extract::{Query, State};
use serde_json::Value;

use super::ApiError;
use super::scanning::scan_state;
use super::session::Shared;
use super::site;
use crate::device_filter::{DeviceFilter, FilterQuery, apply};
use crate::scan::Device;

/// `GET /api/devices`: the devices that pass the filter, and how many the site has.
pub async fn devices(
    State(state): State<Shared>,
    Query(query): Query<FilterQuery>,
) -> Result<Json<Value>, ApiError> {
    Ok(Json(filtered(&state, &query).await?.1))
}

/// The scan as `GET /api/scan` answers it and the part of it that passes the filter.
pub(super) async fn filtered(
    state: &Shared,
    query: &FilterQuery,
) -> Result<(Value, Value), ApiError> {
    let filter = DeviceFilter::parse(query).map_err(ApiError::bad_request)?;
    let scan = scan_state(State(state.clone())).await.0;
    // only the alarm state needs the points, which are cloned for each request
    let points = if filter.asks_alarm() {
        Value::Object(site::points(State(state.clone())).await.0)
    } else {
        Value::Null
    };
    let answer = apply(&filter, &scan, &points);
    Ok((scan, answer))
}

/// The devices a download is asked for by `devices=4201,4202`; `None` without the parameter, which
/// means all of them.
pub(super) fn chosen(text: Option<&str>) -> Result<Option<HashSet<u32>>, ApiError> {
    let Some(text) = text else {
        return Ok(None);
    };
    text.split(',')
        .filter(|id| !id.trim().is_empty())
        .map(|id| {
            id.trim()
                .parse()
                .map_err(|_| ApiError::bad_request(format!("{} is no device ID", id.trim())))
        })
        .collect::<Result<HashSet<u32>, _>>()
        .map(Some)
}

/// The devices of a download: those asked for, or all.
pub(super) fn only(devices: &[Device], chosen: &Option<HashSet<u32>>) -> Vec<Device> {
    devices
        .iter()
        .filter(|device| {
            chosen
                .as_ref()
                .is_none_or(|chosen| chosen.contains(&device.instance))
        })
        .cloned()
        .collect()
}
