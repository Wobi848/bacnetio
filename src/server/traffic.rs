//! What bacnetio is doing on the network, live (docs/concept-traffic.md): the activity's entries
//! that changed after the page last asked, with the names of the devices.

use std::collections::HashMap;

use axum::Json;
use axum::extract::{Query, State};
use serde::Deserialize;

use super::session::Shared;
use crate::activity::Traffic;

#[derive(Deserialize)]
pub struct TrafficQuery {
    /// The `next` of the previous answer; none for every entry kept.
    #[serde(default)]
    after: u64,
}

pub async fn traffic(
    State(state): State<Shared>,
    Query(query): Query<TrafficQuery>,
) -> Json<Traffic> {
    Json(since(&state, query.after))
}

/// The entries changed after `after`, named as the last search found the devices.
pub(super) fn since(state: &Shared, after: u64) -> Traffic {
    let names: HashMap<u32, String> = crate::locked(&state.devices)
        .iter()
        .filter_map(|device| Some((device.instance, device.details.name.clone()?)))
        .collect();
    state
        .activity
        .since(after, |device| names.get(&device).cloned())
}
