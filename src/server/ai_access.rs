//! *AI access* (docs/concept-ai.md): the switch that lets an AI program read through `/mcp`, off
//! by default and kept in the data folder, the calls the AI made in this session (kept in the
//! activity, docs/concept-ai-activity.md), and what it is reading right now, for the settings page
//! and the status bar. A second switch lets the AI
//! propose writes the person confirms in the page (docs/concept-ai-write.md, ai_proposals.rs).

use std::fs;
use std::path::{Path, absolute};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use serde::{Deserialize, Serialize};

use super::ApiError;
use super::ai_proposals::{ProposalView, Proposals};
use super::session::Shared;
use crate::activity::{Activity, EntryView};
use crate::storage;

/// Where the switch is kept in the data folder.
const FILE: &str = "ai-access.json";

#[derive(Default)]
pub struct AiAccess {
    on: AtomicBool,
    /// *The AI may propose writes*: off by default, kept with `on`.
    may_propose: AtomicBool,
    pub(super) proposals: Proposals,
    /// The calls under way, each with its id in the activity, the latest last.
    reading: Mutex<Vec<(u64, CallView)>>,
    connect: Connect,
}

/// What an AI program needs to start `bacnetio mcp` for this bacnetio; the page makes the command
/// from it, as it knows the port.
#[derive(Serialize, Clone)]
pub struct Connect {
    /// The full path of this program, since it need not be on the PATH; none if the system does
    /// not say.
    program: Option<String>,
    /// The data folder, unless it is the one `bacnetio mcp` takes by itself.
    data_dir: Option<String>,
}

/// Without a data folder (a server started for a test) the program is known all the same.
impl Default for Connect {
    fn default() -> Self {
        Connect {
            program: own_program(),
            data_dir: None,
        }
    }
}

fn own_program() -> Option<String> {
    std::env::current_exe()
        .ok()
        .map(|path| path.display().to_string())
}

impl Connect {
    fn to(dir: &Path) -> Self {
        let own_dir = storage::default_dir().as_deref() != Some(dir);
        Connect {
            program: own_program(),
            // the AI program starts it in a folder of its own, where a relative path leads elsewhere
            data_dir: own_dir.then(|| {
                let full = absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
                full.display().to_string()
            }),
        }
    }
}

/// One call of a tool by the AI.
#[derive(Serialize, Clone)]
pub struct CallView {
    /// Its id in the activity (`GET /api/traffic`).
    id: u64,
    /// Seconds since 1970-01-01 UTC, when the call came.
    time: u64,
    tool: String,
    /// The device the call was about, if it named one.
    device: Option<u32>,
    /// For a proposal the person decided: "written", "declined" or "failed".
    #[serde(skip_serializing_if = "Option::is_none")]
    decision: Option<&'static str>,
    /// What came of it, as the activity words it: "running", "ok", "error: …", "partly: …".
    result: String,
    /// It failed, or a request sent for it did.
    problem: bool,
}

impl CallView {
    fn of(entry: &EntryView) -> Self {
        CallView {
            id: entry.id,
            time: entry.at / 1000,
            tool: entry.service.clone(),
            device: entry.device,
            decision: entry.decision,
            result: entry.result.clone(),
            problem: entry.problem,
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Stored {
    on: bool,
    /// Missing in files written before proposals existed: off.
    #[serde(default)]
    may_propose: bool,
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
            may_propose: AtomicBool::new(stored.may_propose),
            connect: Connect::to(dir),
            ..AiAccess::default()
        }
    }

    pub(super) fn is_on(&self) -> bool {
        self.on.load(Ordering::Relaxed)
    }

    /// Whether the AI may propose writes: only while AI access is on too.
    pub(super) fn may_propose(&self) -> bool {
        self.is_on() && self.may_propose.load(Ordering::Relaxed)
    }

    /// Notes the call in the activity, and as under way until the guard is dropped.
    pub(super) fn begin<'a>(
        &'a self,
        activity: &'a Activity,
        tool: &str,
        device: Option<u32>,
    ) -> Reading<'a> {
        let id = activity.call_began(tool, device);
        let call = CallView {
            id,
            time: crate::unix_time::seconds(std::time::SystemTime::now()),
            tool: tool.to_string(),
            device,
            decision: None,
            result: "running".to_string(),
            problem: false,
        };
        crate::locked(&self.reading).push((id, call));
        Reading {
            access: self,
            activity,
            id,
        }
    }

    fn view(&self, activity: &Activity) -> AiAccessView {
        AiAccessView {
            on: self.is_on(),
            may_propose: self.may_propose.load(Ordering::Relaxed),
            proposals: self.proposals.waiting(),
            reading: crate::locked(&self.reading)
                .last()
                .map(|(_, call)| call.clone()),
            calls: activity.calls().iter().map(CallView::of).collect(),
            connect: self.connect.clone(),
        }
    }
}

/// A call under way; given up in the activity when this is dropped before it ended.
pub(super) struct Reading<'a> {
    access: &'a AiAccess,
    activity: &'a Activity,
    id: u64,
}

impl Reading<'_> {
    /// The call's id in the activity.
    pub(super) fn id(&self) -> u64 {
        self.id
    }

    /// The call was answered, or failed with `failure`.
    pub(super) fn ended(self, failure: Option<&str>) {
        self.activity.call_ended(self.id, failure);
    }
}

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        crate::locked(&self.access.reading).retain(|(id, _)| *id != self.id);
        self.activity.call_stopped(self.id);
    }
}

#[derive(Serialize)]
pub struct AiAccessView {
    on: bool,
    /// The switch *The AI may propose writes*, as set; it acts only while `on`.
    may_propose: bool,
    /// The proposals that wait for the person, oldest first.
    proposals: Vec<ProposalView>,
    /// The call under way, the latest if several are; none while the AI reads nothing.
    reading: Option<CallView>,
    /// Every call of this session the activity still keeps, oldest first.
    calls: Vec<CallView>,
    connect: Connect,
}

#[derive(Deserialize)]
pub struct Switch {
    on: bool,
}

pub async fn state(State(state): State<Shared>) -> Json<AiAccessView> {
    Json(state.ai.view(&state.activity))
}

/// Switches AI access on or off; kept over restarts where bacnetio has a data folder. On only
/// from the page, as *The AI may propose writes*; off from anywhere. Off, the waiting proposals
/// lapse.
pub async fn switch(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(request): Json<Switch>,
) -> Result<Json<AiAccessView>, ApiError> {
    if request.on {
        super::ai_proposals::from_the_page(
            &state,
            &headers,
            "AI access is switched on only in BACnetIO's page",
        )?;
    }
    let may_propose = state.ai.may_propose.load(Ordering::Relaxed);
    keep(&state, request.on, may_propose)?;
    state.ai.on.store(request.on, Ordering::Relaxed);
    if !request.on {
        state.ai.proposals.withdraw_all();
    }
    Ok(Json(state.ai.view(&state.activity)))
}

/// Switches *The AI may propose writes* on or off, kept as AI access is. On only from the page, as
/// a confirmation is; off from anywhere. Off, the waiting proposals lapse.
pub async fn switch_proposals(
    State(state): State<Shared>,
    headers: HeaderMap,
    Json(request): Json<Switch>,
) -> Result<Json<AiAccessView>, ApiError> {
    if request.on {
        super::ai_proposals::from_the_page(
            &state,
            &headers,
            "the AI is let propose writes only in BACnetIO's page",
        )?;
    }
    keep(&state, state.ai.is_on(), request.on)?;
    state.ai.may_propose.store(request.on, Ordering::Relaxed);
    if !request.on {
        state.ai.proposals.withdraw_all();
    }
    Ok(Json(state.ai.view(&state.activity)))
}

fn keep(state: &Shared, on: bool, may_propose: bool) -> Result<(), ApiError> {
    let Some(dir) = &state.data_dir else {
        return Ok(());
    };
    let text = serde_json::to_string(&Stored { on, may_propose })
        .map_err(|error| ApiError::internal(error.to_string()))?;
    fs::create_dir_all(dir)
        .and_then(|()| crate::replace_file::replace_file(&dir.join(FILE), &text))
        .map_err(|error| ApiError::internal(format!("cannot keep AI access: {error}")))
}
