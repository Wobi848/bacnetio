//! *AI access* (docs/concept-ai.md): the switch that lets an AI program read through `/mcp`, off
//! by default and kept in the data folder, the calls the AI made in this session, and what it is
//! reading right now, for the settings page and the status bar.

use std::collections::VecDeque;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::SystemTime;

use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};

use super::ApiError;
use super::session::Shared;

/// Where the switch is kept in the data folder.
const FILE: &str = "ai-access.json";
/// Calls kept for the session, the latest ones: an AI that loops must not fill the memory.
const KEPT_CALLS: usize = 500;

#[derive(Default)]
pub struct AiAccess {
    on: AtomicBool,
    calls: Mutex<VecDeque<CallView>>,
    /// The calls under way, each with its number, the latest last.
    reading: Mutex<Vec<(u64, CallView)>>,
    next_call: AtomicU64,
}

/// One call of a tool by the AI.
#[derive(Serialize, Clone)]
pub struct CallView {
    /// Seconds since 1970-01-01 UTC, when the call came.
    time: u64,
    tool: String,
    /// The device the call was about, if it named one.
    device: Option<u32>,
}

#[derive(Serialize, Deserialize, Default)]
struct Stored {
    on: bool,
}

impl AiAccess {
    /// The switch as kept in `dir`; off when nothing or nothing readable is kept there, since off
    /// is the side that gives nothing away.
    pub(super) fn load(dir: &Path) -> Self {
        let stored: Stored = fs::read_to_string(dir.join(FILE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        AiAccess {
            on: AtomicBool::new(stored.on),
            ..AiAccess::default()
        }
    }

    pub(super) fn is_on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    /// Notes the call in the session's list and as under way until the guard is dropped.
    pub(super) fn begin(&self, tool: &str, device: Option<u32>) -> Reading<'_> {
        let call = CallView {
            time: crate::unix_time::seconds(SystemTime::now()),
            tool: tool.to_string(),
            device,
        };
        {
            let mut calls = crate::locked(&self.calls);
            if calls.len() == KEPT_CALLS {
                calls.pop_front();
            }
            calls.push_back(call.clone());
        }
        let number = self.next_call.fetch_add(1, Ordering::Relaxed);
        crate::locked(&self.reading).push((number, call));
        Reading {
            access: self,
            number,
        }
    }

    fn view(&self) -> AiAccessView {
        AiAccessView {
            on: self.is_on(),
            reading: crate::locked(&self.reading)
                .last()
                .map(|(_, call)| call.clone()),
            calls: crate::locked(&self.calls).iter().cloned().collect(),
        }
    }
}

/// A call under way; it ends when this is dropped, also when the call fails.
pub(super) struct Reading<'a> {
    access: &'a AiAccess,
    number: u64,
}

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        crate::locked(&self.access.reading).retain(|(number, _)| *number != self.number);
    }
}

#[derive(Serialize)]
pub struct AiAccessView {
    on: bool,
    /// The call under way, the latest if several are; none while the AI reads nothing.
    reading: Option<CallView>,
    /// Every call of this session, oldest first.
    calls: Vec<CallView>,
}

#[derive(Deserialize)]
pub struct Switch {
    on: bool,
}

pub async fn state(State(state): State<Shared>) -> Json<AiAccessView> {
    Json(state.ai.view())
}

/// Switches AI access on or off; kept over restarts where bacnetio has a data folder.
pub async fn switch(
    State(state): State<Shared>,
    Json(request): Json<Switch>,
) -> Result<Json<AiAccessView>, ApiError> {
    if let Some(dir) = &state.data_dir {
        let text = serde_json::to_string(&Stored { on: request.on })
            .map_err(|error| ApiError::internal(error.to_string()))?;
        fs::create_dir_all(dir)
            .and_then(|()| super::plugins::replace(&dir.join(FILE), &text))
            .map_err(|error| ApiError::internal(format!("cannot keep AI access: {error}")))?;
    }
    state.ai.on.store(request.on, Ordering::Relaxed);
    Ok(Json(state.ai.view()))
}
