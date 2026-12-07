//! Writes and releases the AI proposes through `/mcp`, which only the person carries out
//! (docs/concept-ai-write.md). The AI never writes: a proposal waits here until the page's own write
//! or release route carries its id, behind the page's unlock, or the person declines it, or it
//! lapses. Proposals live in memory only, so a restart loses them.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use bacnet_types::enums::PropertyIdentifier;
use bacnet_types::primitives::{ObjectIdentifier, PropertyValue};
use serde::Serialize;
use serde_json::{Value, json};

use super::ApiError;
use super::devices::{object_id, object_view};
use super::json::ObjectRef;
use super::mcp_tools::Failure;
use super::session::Shared;
use crate::object::PRIORITIES;

/// Proposals that wait for the person at a time; more are refused.
pub const MOST_WAITING: usize = 5;
/// A proposal not decided within this time lapses.
pub const LAPSE: Duration = Duration::from_secs(10 * 60);
/// Decided proposals kept for `proposal_state`, the latest.
const KEPT_DECIDED: usize = 100;
/// The longest reason the AI may give, in characters.
const MOST_REASON_CHARS: usize = 1000;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Write,
    Release,
}

impl Kind {
    /// The tool that proposes it, as "What the AI did" lists it.
    fn tool(self) -> &'static str {
        match self {
            Kind::Write => "propose_write",
            Kind::Release => "propose_release",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
enum Outcome {
    Waiting,
    /// The page's write or release is under way.
    Confirming,
    Written,
    Declined,
    Lapsed,
    /// Confirmed, but the device refused or could not be reached.
    Failed(String),
}

impl Outcome {
    fn word(&self) -> &'static str {
        match self {
            Outcome::Waiting | Outcome::Confirming => "waiting",
            Outcome::Written => "written",
            Outcome::Declined => "declined",
            Outcome::Lapsed => "lapsed",
            Outcome::Failed(_) => "failed",
        }
    }

    fn is_open(&self) -> bool {
        matches!(self, Outcome::Waiting | Outcome::Confirming)
    }
}

struct Proposal {
    id: u64,
    time: SystemTime,
    since: tokio::time::Instant,
    device: u32,
    object: ObjectIdentifier,
    name: Option<String>,
    priority: u8,
    kind: Kind,
    /// The value as the AI gave it, and as it is written; `None` for a release.
    value: Option<(String, PropertyValue)>,
    reason: String,
    outcome: Outcome,
}

/// A waiting proposal as the page shows it.
#[derive(Serialize, Clone)]
pub struct ProposalView {
    id: u64,
    /// Seconds since 1970-01-01 UTC, when the AI proposed it.
    time: u64,
    device: u32,
    #[serde(flatten)]
    object: ObjectRef,
    name: Option<String>,
    kind: Kind,
    /// As the write route takes it: "21.5", "active", "2"; `None` for a release.
    value: Option<String>,
    priority: u8,
    /// The AI's words, shown quoted and marked as the AI's.
    reason: String,
}

/// What the page sends with a write or release it confirms; checked against the proposal.
pub struct Confirmed<'a> {
    pub device: u32,
    pub object: ObjectIdentifier,
    pub priority: Option<u8>,
    /// `None` for a release.
    pub value: Option<&'a PropertyValue>,
}

pub struct Proposals {
    list: Mutex<VecDeque<Proposal>>,
    next_id: AtomicU64,
}

impl Default for Proposals {
    /// Ids count on from the microseconds of the start, so an id of an earlier run, which
    /// `proposal_state` may still be asked about, never names a proposal of this one, unless the
    /// clock was set back between the runs: the last id is not kept, as proposals are not. Below
    /// 2^53 until the year 2255, so the page reads them exactly.
    fn default() -> Self {
        let start = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |since| since.as_micros());
        Proposals {
            list: Mutex::default(),
            next_id: AtomicU64::new(u64::try_from(start).unwrap_or(0)),
        }
    }
}

impl Proposals {
    /// Waiting proposals not decided in time lapse.
    fn lapse_old(list: &mut VecDeque<Proposal>) {
        for proposal in list.iter_mut() {
            if proposal.outcome == Outcome::Waiting && proposal.since.elapsed() >= LAPSE {
                proposal.outcome = Outcome::Lapsed;
            }
        }
    }

    fn waiting_count(list: &VecDeque<Proposal>) -> usize {
        list.iter()
            .filter(|proposal| proposal.outcome.is_open())
            .count()
    }

    fn refuse_when_full(list: &mut VecDeque<Proposal>) -> Result<(), Failure> {
        Self::lapse_old(list);
        if Self::waiting_count(list) >= MOST_WAITING {
            return Err(Failure(format!(
                "{MOST_WAITING} proposals wait for the person already; ask proposal_state and propose again once they are decided"
            )));
        }
        Ok(())
    }

    fn add(&self, mut proposal: Proposal) -> Result<u64, Failure> {
        let mut list = crate::locked(&self.list);
        Self::refuse_when_full(&mut list)?;
        proposal.id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let id = proposal.id;
        list.push_back(proposal);
        while list.len() > KEPT_DECIDED + MOST_WAITING {
            let Some(oldest) = list.iter().position(|kept| !kept.outcome.is_open()) else {
                break;
            };
            list.remove(oldest);
        }
        Ok(id)
    }

    /// The proposals that wait for the person, oldest first.
    pub(super) fn waiting(&self) -> Vec<ProposalView> {
        let mut list = crate::locked(&self.list);
        Self::lapse_old(&mut list);
        list.iter()
            .filter(|proposal| proposal.outcome == Outcome::Waiting)
            .map(|proposal| ProposalView {
                id: proposal.id,
                time: crate::unix_time::seconds(proposal.time),
                device: proposal.device,
                object: ObjectRef::new(proposal.object),
                name: proposal.name.clone(),
                kind: proposal.kind,
                value: proposal.value.as_ref().map(|(text, _)| text.clone()),
                priority: proposal.priority,
                reason: proposal.reason.clone(),
            })
            .collect()
    }

    /// Every proposal still waiting lapses: the AI may no longer propose.
    pub(super) fn withdraw_all(&self) {
        for proposal in crate::locked(&self.list).iter_mut() {
            if proposal.outcome == Outcome::Waiting {
                proposal.outcome = Outcome::Lapsed;
            }
        }
    }

    fn state_of(&self, id: u64) -> Option<Value> {
        let mut list = crate::locked(&self.list);
        Self::lapse_old(&mut list);
        let proposal = list.iter().find(|proposal| proposal.id == id)?;
        let mut answer = json!({ "id": id, "state": proposal.outcome.word() });
        if let Outcome::Failed(reason) = &proposal.outcome {
            answer["error"] = json!(reason);
        }
        Some(answer)
    }

    /// Takes the waiting proposal `id` for the write or release the page sends now, when that is
    /// exactly what was proposed; no second confirmation can take it meanwhile.
    fn claim(&self, id: u64, confirmed: &Confirmed) -> Result<Kind, ApiError> {
        let mut list = crate::locked(&self.list);
        Self::lapse_old(&mut list);
        let proposal = list
            .iter_mut()
            .find(|proposal| proposal.id == id)
            .ok_or_else(|| ApiError::not_found(format!("there is no proposal {id}")))?;
        if proposal.outcome != Outcome::Waiting {
            return Err(ApiError::conflict(format!(
                "the proposal {id} is {} and no longer waits",
                proposal.outcome.word()
            )));
        }
        let same = proposal.device == confirmed.device
            && proposal.object == confirmed.object
            && confirmed.priority == Some(proposal.priority)
            && proposal.value.as_ref().map(|(_, value)| value) == confirmed.value;
        if !same {
            return Err(ApiError::bad_request(format!(
                "this is not what the proposal {id} says; decline it and write by hand instead"
            )));
        }
        proposal.outcome = Outcome::Confirming;
        Ok(proposal.kind)
    }

    fn decide(&self, id: u64, outcome: Outcome) -> Option<(Kind, u32)> {
        let mut list = crate::locked(&self.list);
        let proposal = list.iter_mut().find(|proposal| proposal.id == id)?;
        proposal.outcome = outcome;
        Some((proposal.kind, proposal.device))
    }

    fn decline(&self, id: u64) -> Result<(Kind, u32), ApiError> {
        let mut list = crate::locked(&self.list);
        Self::lapse_old(&mut list);
        let proposal = list
            .iter_mut()
            .find(|proposal| proposal.id == id)
            .ok_or_else(|| ApiError::not_found(format!("there is no proposal {id}")))?;
        if proposal.outcome != Outcome::Waiting {
            return Err(ApiError::conflict(format!(
                "the proposal {id} is {} and no longer waits",
                proposal.outcome.word()
            )));
        }
        proposal.outcome = Outcome::Declined;
        Ok((proposal.kind, proposal.device))
    }
}

/// A proposal taken for a confirmation; dropped without [`Claim::settle`], as when the page goes
/// away during the write, it counts as failed, since whether the device took it is unknown.
pub struct Claim<'a> {
    state: &'a Shared,
    id: u64,
    kind: Kind,
    settled: bool,
}

impl Claim<'_> {
    pub fn settle(mut self, result: &Result<(), ApiError>) {
        self.settled = true;
        let outcome = match result {
            Ok(()) => Outcome::Written,
            Err(error) => Outcome::Failed(error.message.clone()),
        };
        self.finish(outcome);
    }

    fn finish(&self, outcome: Outcome) {
        let decision = outcome.word();
        if let Some((_, device)) = self.state.ai.proposals.decide(self.id, outcome) {
            self.state
                .ai
                .note_decision(self.kind.tool(), device, decision);
        }
    }
}

impl Drop for Claim<'_> {
    fn drop(&mut self) {
        if !self.settled {
            self.finish(Outcome::Failed("the confirmation was interrupted".into()));
        }
    }
}

/// Only a click in BACnetIO's own page confirms or declines a proposal, or lets the AI propose:
/// the request must carry this server's `Origin`, which browsers send with every POST and an AI
/// program does not. The guard already refuses a foreign one (guard.rs); without a known address
/// (tests that call the router directly) there is nothing to compare with. This keeps out the
/// MCP channel and other web pages; a program with a shell on this computer can send any header,
/// and write by hand through the API anyway.
pub(super) fn from_the_page(
    state: &Shared,
    headers: &HeaderMap,
    refusal: &'static str,
) -> Result<(), ApiError> {
    let Some(address) = state.web_address else {
        return Ok(());
    };
    let origin = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok());
    if origin.is_some_and(|origin| super::guard::is_own_origin(origin, address)) {
        return Ok(());
    }
    Err(ApiError::new(StatusCode::FORBIDDEN, refusal))
}

const ONLY_THE_PAGE_DECIDES: &str =
    "a proposal of the AI is confirmed or declined only in BACnetIO's page";

/// Takes the proposal `id` for the write or release of the page's request.
pub fn claim<'a>(
    state: &'a Shared,
    headers: &HeaderMap,
    id: u64,
    confirmed: &Confirmed,
) -> Result<Claim<'a>, ApiError> {
    from_the_page(state, headers, ONLY_THE_PAGE_DECIDES)?;
    if !state.ai.may_propose() {
        return Err(ApiError::conflict(
            "the AI may no longer propose writes; its proposals have lapsed",
        ));
    }
    let kind = state.ai.proposals.claim(id, confirmed)?;
    Ok(Claim {
        state,
        id,
        kind,
        settled: false,
    })
}

/// `POST /api/ai-proposals/{id}/decline`: the person does not want it; nothing is written.
pub async fn decline(
    State(state): State<Shared>,
    headers: HeaderMap,
    Path(id): Path<u64>,
) -> Result<StatusCode, ApiError> {
    from_the_page(&state, &headers, ONLY_THE_PAGE_DECIDES)?;
    let (kind, device) = state.ai.proposals.decline(id)?;
    state.ai.note_decision(kind.tool(), device, "declined");
    Ok(StatusCode::NO_CONTENT)
}

/// The MCP tool `propose_write`.
pub async fn propose_write(state: &Shared, arguments: &Value) -> Result<Value, Failure> {
    propose(state, arguments, Kind::Write).await
}

/// The MCP tool `propose_release`.
pub async fn propose_release(state: &Shared, arguments: &Value) -> Result<Value, Failure> {
    propose(state, arguments, Kind::Release).await
}

/// The MCP tool `proposal_state`.
pub fn proposal_state(state: &Shared, arguments: &Value) -> Result<Value, Failure> {
    // ids count from the start time in microseconds, beyond what `number` takes
    let id = arguments.get("id").and_then(Value::as_u64).ok_or_else(|| {
        Failure("id is the whole number propose_write or propose_release answered".into())
    })?;
    state
        .ai
        .proposals
        .state_of(id)
        .ok_or_else(|| Failure(format!("there is no proposal {id}")))
}

/// Checks a proposal as the write and release routes check a write from the page, and keeps it
/// for the person. It never writes.
async fn propose(state: &Shared, arguments: &Value, kind: Kind) -> Result<Value, Failure> {
    let (device, object_type, instance) = super::mcp_tools::object(arguments)?;
    let object = object_id(object_type, instance)?;
    let priority = priority(arguments)?;
    let reason = reason(arguments, kind)?;
    let value = match kind {
        Kind::Write => Some(value(arguments, object)?),
        Kind::Release => None,
    };
    // refused before the device is asked, so that a full list costs the plant nothing
    Proposals::refuse_when_full(&mut crate::locked(&state.ai.proposals.list))?;
    let view = object_view(state, device, object).await?;
    if let Some(error) = view.point.error {
        return Err(Failure(format!(
            "{} cannot be read on device {device}: {error}",
            view.point.object.object
        )));
    }
    if !view.commandable {
        return Err(Failure(format!(
            "{} has no priority array, so its present value cannot be proposed; the person changes it in bacnetio",
            view.point.object.object
        )));
    }
    let id = state.ai.proposals.add(Proposal {
        id: 0,
        time: SystemTime::now(),
        since: tokio::time::Instant::now(),
        device,
        object,
        name: view.point.name,
        priority,
        kind,
        value,
        reason,
        outcome: Outcome::Waiting,
    })?;
    Ok(json!({
        "id": id,
        "state": "waiting",
        "answer": "proposed, waiting for the person: nothing is written until they confirm it in bacnetio",
        "lapses_after_minutes": LAPSE.as_secs() / 60,
    }))
}

fn priority(arguments: &Value) -> Result<u8, Failure> {
    let priority = super::mcp_tools::number(arguments, "priority", u32::MAX)?;
    u8::try_from(priority)
        .ok()
        .filter(|priority| (1..=PRIORITIES).contains(priority))
        .ok_or_else(|| {
            Failure(format!(
                "priority {priority} is not between 1 and {PRIORITIES}"
            ))
        })
}

/// The reason in the AI's words: needed for a write, so the person knows why.
fn reason(arguments: &Value, kind: Kind) -> Result<String, Failure> {
    let reason = match arguments.get("reason") {
        None | Some(Value::Null) => "",
        Some(Value::String(text)) => text.trim(),
        Some(_) => return Err(Failure("reason is a text".into())),
    };
    if reason.is_empty() && kind == Kind::Write {
        return Err(Failure("give the reason for the write in words".into()));
    }
    if reason.chars().count() > MOST_REASON_CHARS {
        return Err(Failure(format!(
            "the reason is longer than {MOST_REASON_CHARS} characters"
        )));
    }
    Ok(reason.to_string())
}

/// The value as the write route takes it, of the object's type; only the present value.
fn value(arguments: &Value, object: ObjectIdentifier) -> Result<(String, PropertyValue), Failure> {
    let property = arguments
        .get("property")
        .and_then(Value::as_str)
        .unwrap_or("present-value");
    let property = crate::single_read::parse_property(property).map_err(Failure)?;
    if property != PropertyIdentifier::PRESENT_VALUE {
        return Err(Failure(
            "only the present value can be proposed; the person changes other properties in bacnetio"
                .into(),
        ));
    }
    let text = match arguments.get("value") {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Number(number)) => number.to_string(),
        _ => {
            return Err(Failure(
                "value is missing: give it as a text or number".into(),
            ));
        }
    };
    let parsed = crate::typed::parse_value(object.object_type(), &text).map_err(Failure)?;
    Ok((text, parsed))
}
