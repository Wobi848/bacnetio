//! The recordings of earlier sessions, kept from the backup file (src/recording_backup.rs): what
//! they hold, their CSV, and discarding them.

use std::path::PathBuf;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::IntoResponse;

use super::ApiError;
use super::recording::CsvQuery;
use super::session::Shared;
use crate::recording_backup::{self, Earlier};

fn data_dir(state: &Shared) -> Option<PathBuf> {
    state.data_dir.clone()
}

fn not_there(id: u64) -> ApiError {
    ApiError::not_found(format!("there is no earlier recording {id}"))
}

/// Newest first; empty without a data folder.
pub async fn list(State(state): State<Shared>) -> Json<Vec<Earlier>> {
    Json(
        data_dir(&state)
            .map(|dir| recording_backup::list(&dir))
            .unwrap_or_default(),
    )
}

pub async fn csv(
    State(state): State<Shared>,
    Path(id): Path<u64>,
    Query(query): Query<CsvQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let text = data_dir(&state)
        .and_then(|dir| recording_backup::csv(&dir, id, query.offset_min))
        .ok_or_else(|| not_there(id))?;
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"recording.csv\"",
            ),
        ],
        text,
    ))
}

/// Answers the earlier recordings that are left.
pub async fn discard(
    State(state): State<Shared>,
    Path(id): Path<u64>,
) -> Result<Json<Vec<Earlier>>, ApiError> {
    let dir = data_dir(&state).ok_or_else(|| not_there(id))?;
    let found = recording_backup::discard(&dir, id)
        .map_err(|reason| ApiError::internal(reason.to_string()))?;
    if !found {
        return Err(not_there(id));
    }
    Ok(list(State(state)).await)
}
