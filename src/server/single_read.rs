//! One ReadProperty sent by hand from a device's details. It only reads, so it needs no unlock
//! and writes no journal entry, but it goes into the device's request log.

use axum::Json;
use axum::extract::{Path, State};
use serde::{Deserialize, Serialize};

use super::ApiError;
use super::devices::object_id;
use super::reading::log_request;
use super::session::Shared;
use crate::observe::Event;
use crate::single_read::{self, Outcome};

#[derive(Deserialize)]
pub struct ReadPropertyRequest {
    #[serde(rename = "type")]
    object_type: u32,
    instance: u32,
    /// Name or number: "object-name" or "77".
    property: String,
    array_index: Option<u32>,
}

#[derive(Serialize)]
pub struct ReadPropertyView {
    /// "value", "refused", "silent" or "failed".
    outcome: &'static str,
    value: Option<String>,
    error: Option<String>,
    took_ms: u64,
}

pub async fn read_property(
    State(state): State<Shared>,
    Path(device): Path<u32>,
    Json(request): Json<ReadPropertyRequest>,
) -> Result<Json<ReadPropertyView>, ApiError> {
    let object = object_id(request.object_type, request.instance)?;
    let property = single_read::parse_property(&request.property).map_err(ApiError::bad_request)?;
    let client = state.client_reaching(device).await?;
    // someone waits for it: it goes before the readings in the background
    let _first = state.precedence.first();
    let observe = |event: Event<'_>| {
        if let Event::Request(sent) = event {
            log_request(&state, device, sent);
        }
    };
    let (outcome, values, took) = single_read::read(
        &client,
        device,
        object,
        property,
        request.array_index,
        &observe,
    )
    .await;
    // only an answer goes into the page: a refusal or no answer must not empty what it holds
    if request.array_index.is_none() && matches!(outcome, Outcome::Value(_)) {
        super::ai_reads::take(&state, device, object, property, &values);
    }
    let (outcome, value, error) = match outcome {
        Outcome::Value(value) => ("value", Some(value), None),
        Outcome::Refused(reason) => ("refused", None, Some(reason)),
        Outcome::Silent(reason) => ("silent", None, Some(reason)),
        Outcome::Failed(reason) => ("failed", None, Some(reason)),
    };
    Ok(Json(ReadPropertyView {
        outcome,
        value,
        error,
        took_ms: took.as_millis() as u64,
    }))
}
