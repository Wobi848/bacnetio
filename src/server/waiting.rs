//! The timeout and retries of one device, kept with the site (docs/concept-mstp.md, "Waiting for
//! answers").

use axum::Json;
use axum::extract::{Path, State};
use serde::Serialize;

use super::ApiError;
use super::session::Shared;
use crate::waiting::Timing;

#[derive(Serialize)]
pub struct TimingView {
    /// The open connection waits less than the timeout set: it applies in full from the next
    /// search, which opens the connection again.
    next_search: bool,
}

/// Sets the timeout and retries of a device of the site shown; both empty go back to what the
/// search settings or the client give.
pub async fn set(
    State(state): State<Shared>,
    Path(device): Path<u32>,
    Json(timing): Json<Timing>,
) -> Result<Json<TimingView>, ApiError> {
    let timing = timing.checked().map_err(ApiError::bad_request)?;
    if crate::locked(&state.site).is_none() {
        return Err(ApiError::conflict("search for devices first"));
    }
    let known = crate::locked(&state.devices)
        .iter()
        .any(|found| found.instance == device);
    if !known {
        return Err(ApiError::not_found(format!(
            "device {device} is not in this site"
        )));
    }
    state.remember(|site| {
        if timing.is_set() {
            site.timings.insert(device, timing);
        } else {
            site.timings.remove(&device);
        }
    });
    let next_search = state.share_timings().await;
    Ok(Json(TimingView { next_search }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{Details, Device, ObjectList};
    use crate::server::session::AppState;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;
    use std::sync::Arc;

    fn known(instance: u32) -> Device {
        Device {
            instance,
            address: "10.0.0.5:47808".parse().unwrap(),
            remote: None,
            answered_who_is: true,
            details: Details::default(),
            objects: ObjectList::default(),
        }
    }

    async fn status(
        state: &Shared,
        device: u32,
        timeout_ms: Option<u64>,
        retries: Option<u32>,
    ) -> StatusCode {
        let timing = Timing {
            timeout_ms,
            retries,
        };
        match set(State(Arc::clone(state)), Path(device), Json(timing)).await {
            Ok(view) => view.into_response().status(),
            Err(error) => error.into_response().status(),
        }
    }

    /// Kept with the site in its file, carried over a new search of the same network, checked
    /// against its limits, and gone again when both are empty.
    #[tokio::test]
    async fn the_timing_of_a_device_stays_with_its_site() {
        let dir = std::env::temp_dir().join(format!("bacnetio-timing-{}", std::process::id()));
        let mut state = AppState::default();
        state.data_dir = Some(dir.clone());
        let state = Arc::new(state);
        assert_eq!(
            status(&state, 7, Some(9000), None).await,
            StatusCode::CONFLICT
        );
        state.remember(|site| site.name = "10.0.0.0/24".into());
        crate::locked(&state.devices).push(known(7));
        assert_eq!(
            status(&state, 8, Some(9000), None).await,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            status(&state, 7, Some(100), None).await,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            status(&state, 7, None, Some(9)).await,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(status(&state, 7, Some(9000), Some(0)).await, StatusCode::OK);
        let saved = super::super::site::load(&dir).unwrap().unwrap();
        let expected = Timing {
            timeout_ms: Some(9000),
            retries: Some(0),
        };
        assert_eq!(saved.timings.get(&7), Some(&expected), "in the site file");
        assert_eq!(
            state.timings(Some("10.0.0.0/24"), Timing::default()).of(7),
            expected,
            "for the next search of the network"
        );
        assert_eq!(status(&state, 7, None, None).await, StatusCode::OK);
        let cleared = super::super::site::load(&dir).unwrap().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(cleared.timings.is_empty());
    }
}
