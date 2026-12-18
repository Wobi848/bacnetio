//! The activity as `GET /api/traffic` answers it: each entry in words, with how long it took or
//! has waited so far and the retry it is at.

use crate::failure;
use std::time::{Duration, Instant};

use serde::Serialize;

use super::{Call, CallEnd, Entry, Heard, Kind, Outcome, Patience};

/// What `GET /api/traffic` answers.
#[derive(Debug, Serialize)]
pub struct Traffic {
    /// Identifies this start of the server; the page starts again from the beginning when it
    /// changes.
    pub run: u64,
    /// The `after` of the next question.
    pub next: u64,
    /// Entries of this run the ring no longer keeps, the oldest ones.
    pub dropped: u64,
    pub waiting: Vec<Waiting>,
    pub last_minute: LastMinute,
    pub entries: Vec<EntryView>,
}

/// Requests sent to one device and not answered yet.
#[derive(Debug, Serialize)]
pub struct Waiting {
    pub device: Option<u32>,
    pub name: Option<String>,
    pub count: usize,
}

/// Requests that ended in the last minute.
#[derive(Debug, Default, Serialize)]
pub struct LastMinute {
    pub ok: usize,
    pub problems: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct EntryView {
    pub id: u64,
    /// When it was sent, or the minute of COV notifications began: milliseconds since 1970 UTC.
    pub at: u64,
    /// "request", "who_is", "cov" or "ai_call".
    pub kind: &'static str,
    pub device: Option<u32>,
    pub name: Option<String>,
    pub service: String,
    pub what: String,
    /// How long it took, or has waited so far while open; none for Who-Is and COV.
    pub took_ms: Option<u64>,
    pub open: bool,
    pub result: String,
    /// No answer, an error, an abort or a reject.
    pub problem: bool,
    pub retry: Option<Retry>,
    /// The I-Am a Who-Is brought, or the COV notifications of the minute.
    pub count: Option<u64>,
    /// Who asked: "ai", "hand" (the person) or "program" (bacnetio by itself).
    pub source: &'static str,
    /// The id of the AI's call a request or Who-Is was sent for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call: Option<u64>,
    /// The tool of an AI's call.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// The requests and Who-Is sent for an AI's call, also those no longer kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requests: Option<u32>,
    /// For a proposal of the AI the person decided: "written", "declined" or "failed".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Retry {
    pub number: u32,
    pub of: u32,
}

impl Entry {
    pub(super) fn is_open(&self) -> bool {
        matches!(
            self.kind,
            Kind::Request { ended: None, .. } | Kind::AiCall(Call { ended: None, .. })
        )
    }

    pub(super) fn view(&self, now: Instant) -> EntryView {
        let mut view = EntryView {
            id: self.id,
            at: crate::unix_time::millis(self.at),
            kind: "request",
            device: self.device,
            name: None,
            service: String::new(),
            what: String::new(),
            took_ms: None,
            open: false,
            result: String::new(),
            problem: false,
            retry: None,
            count: None,
            source: self.source.word(),
            call: self.call,
            tool: None,
            requests: None,
            decision: None,
        };
        match &self.kind {
            Kind::Request {
                asked,
                patience,
                asked_again,
                ended,
            } => {
                let end = ended.as_ref().map_or(now, |(end, _)| *end);
                let waited = end.saturating_duration_since(self.started);
                let outcome = ended.as_ref().map(|(_, outcome)| outcome);
                let retry = retry(*patience, *asked_again, waited, outcome);
                view.service = asked.service.to_string();
                view.what = asked.what.clone();
                view.took_ms = Some(waited.as_millis() as u64);
                view.open = outcome.is_none();
                view.problem = matches!(outcome, Some(Outcome::NoAnswer | Outcome::Refused(_)));
                view.result = result_text(outcome, retry, patience.retries + 1, waited);
                view.retry = retry;
            }
            Kind::WhoIs { what, heard } => {
                view.kind = "who_is";
                view.service = "Who-Is".to_string();
                view.what = what.clone();
                view.open = *heard == Heard::Searching;
                view.problem = *heard == Heard::Failed;
                view.result = match heard {
                    Heard::Searching => "searching".to_string(),
                    Heard::IAm(count) => format!("{count} I-Am"),
                    Heard::Failed => "search failed".to_string(),
                    Heard::Stopped => "stopped".to_string(),
                    Heard::NotAwaited => "sent, answer not awaited".to_string(),
                };
                if let Heard::IAm(count) = heard {
                    view.count = Some(*count as u64);
                }
            }
            Kind::Cov { count } => {
                view.kind = "cov";
                view.service = "COV notification".to_string();
                view.what = "per minute".to_string();
                view.result = format!("{count} received");
                view.count = Some(*count);
            }
            Kind::AiCall(call) => {
                let end = call.ended.as_ref().map_or(now, |(end, _)| *end);
                let end_of_call = call.ended.as_ref().map(|(_, end)| end);
                view.kind = "ai_call";
                view.service = call.tool.clone();
                view.tool = Some(call.tool.clone());
                view.requests = Some(call.requests);
                view.took_ms = Some(end.saturating_duration_since(self.started).as_millis() as u64);
                view.open = end_of_call.is_none();
                view.problem = call.failed > 0 || matches!(end_of_call, Some(CallEnd::Failed(_)));
                view.result = call_result(call, end_of_call);
                if let Some(CallEnd::Decided(decision)) = end_of_call {
                    view.decision = Some(decision);
                }
            }
        }
        view
    }
}

/// What came of an AI's call: its failure first, else how many of its requests failed.
fn call_result(call: &Call, end: Option<&CallEnd>) -> String {
    match end {
        None => "running".to_string(),
        Some(CallEnd::Failed(reason)) => format!("error: {reason}"),
        Some(CallEnd::Stopped) => "stopped".to_string(),
        Some(_) if call.failed > 0 => {
            format!("partly: {} of {} failed", call.failed, call.requests)
        }
        Some(_) => "ok".to_string(),
    }
}

/// The retry a request is at: in full once no answer came, else the ones bacnetio's timer made
/// and, while open, the client's own counted from the time waited.
fn retry(
    patience: Patience,
    asked_again: u32,
    waited: Duration,
    outcome: Option<&Outcome>,
) -> Option<Retry> {
    let of = patience.retries;
    let own = asked_again.saturating_mul(patience.per_ask);
    let number = match outcome {
        Some(Outcome::NoAnswer) => of,
        Some(_) => own,
        None => {
            let wait = patience.wait.as_millis().max(1);
            let counted = u32::try_from(waited.as_millis() / wait).unwrap_or(u32::MAX);
            own.max(counted)
        }
    }
    .min(of);
    (number > 0).then_some(Retry { number, of })
}

fn result_text(
    outcome: Option<&Outcome>,
    retry: Option<Retry>,
    tries: u32,
    waited: Duration,
) -> String {
    let again = |base: &str| match retry {
        Some(Retry { number, of }) => format!("{base}, asked again ({number} of {of})"),
        None => base.to_string(),
    };
    match outcome {
        None if retry.is_none() => "waiting".to_string(),
        None => again("no answer"),
        Some(Outcome::NoAnswer) => failure::no_answer_after(tries, waited),
        Some(Outcome::Answered) => again("ok"),
        Some(Outcome::Refused(text)) => text.clone(),
        Some(Outcome::Stopped) => "stopped".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATIENCE: Patience = Patience {
        wait: Duration::from_millis(1000),
        retries: 2,
        per_ask: 1,
    };

    #[test]
    fn a_retry_is_counted_while_waiting_and_in_full_without_an_answer() {
        let waited = Duration::from_millis(1500);
        let open = retry(PATIENCE, 0, waited, None);
        assert_eq!(open, Some(Retry { number: 1, of: 2 }));
        assert_eq!(
            result_text(None, open, 3, Duration::from_secs(3)),
            "no answer, asked again (1 of 2)"
        );
        assert_eq!(
            result_text(None, None, 3, Duration::from_secs(3)),
            "waiting"
        );
        let none = retry(PATIENCE, 1, waited, Some(&Outcome::NoAnswer));
        assert_eq!(none, Some(Retry { number: 2, of: 2 }));
        assert_eq!(
            result_text(Some(&Outcome::NoAnswer), none, 3, Duration::from_secs(3)),
            "no answer (after 3 tries, 3.0 s)"
        );
        assert_eq!(retry(PATIENCE, 0, waited, Some(&Outcome::Answered)), None);
        let answered = retry(PATIENCE, 1, waited, Some(&Outcome::Answered));
        assert_eq!(
            result_text(
                Some(&Outcome::Answered),
                answered,
                3,
                Duration::from_secs(3)
            ),
            "ok, asked again (1 of 2)"
        );
    }
}
