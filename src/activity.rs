//! What bacnetio does on the network, live (docs/concept-traffic.md): every confirmed request to a
//! device, each search's Who-Is with the I-Am it brought, and the COV notifications per device and
//! minute, in a ring of the last [`KEPT`] entries kept in memory. Each entry says who asked for it
//! (source.rs); a call of the AI's tools is an entry of its own, which the requests sent for it
//! name (docs/concept-ai-activity.md). The client of a connection writes to it
//! (`waiting/client.rs`); the server reads it (`GET /api/traffic`).
//!
//! An entry keeps its id. Each change (a request sent, asked again or ended, a further COV
//! notification, the I-Am of a search counted) gets the next change number, so that a reader asking
//! for what changed after the number it last got sees an entry again when it changed.

mod source;
mod view;
mod words;

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

pub use crate::failure::in_words;
use bacnet_types::error::Error;
use source::asker;
pub use source::{Source, by_ai, by_hand, carried, source};
pub use view::{EntryView, LastMinute, Retry, Traffic, Waiting};
pub use words::Asked;

/// Entries kept, the latest ones, about 2.5 MB: a device of over a thousand objects read one
/// property at a time fits in once. A long site visit belongs in the capture.
pub const KEPT: usize = 5000;
/// The COV notifications of a device are summed up per this long, and the head counts this long.
const MINUTE: Duration = Duration::from_secs(60);

pub struct Activity {
    /// Identifies this start of the server: milliseconds since 1970 UTC when it began.
    run: u64,
    ring: Mutex<Ring>,
}

impl Default for Activity {
    fn default() -> Self {
        Self {
            run: crate::unix_time::millis(SystemTime::now()),
            ring: Mutex::default(),
        }
    }
}

#[derive(Default)]
struct Ring {
    entries: VecDeque<Entry>,
    last_id: u64,
    last_change: u64,
    /// Entries the ring no longer keeps, the oldest ones.
    dropped: u64,
    /// The latest entry of COV notifications per device; counted in while its minute runs and
    /// the ring holds it.
    cov_minute: HashMap<u32, u64>,
}

struct Entry {
    id: u64,
    changed: u64,
    at: SystemTime,
    started: Instant,
    device: Option<u32>,
    source: Source,
    /// The AI's call it was sent for: the id of the call's entry.
    call: Option<u64>,
    kind: Kind,
}

enum Kind {
    Request {
        asked: Asked,
        patience: Patience,
        /// Times bacnetio's own timer asked again ([`Patience::per_ask`] client attempts each).
        asked_again: u32,
        ended: Option<(Instant, Outcome)>,
    },
    WhoIs {
        what: String,
        heard: Heard,
    },
    Cov {
        count: u64,
    },
    /// A call of the AI's tools.
    AiCall(Call),
}

struct Call {
    tool: String,
    /// Requests and Who-Is sent for it, those no longer kept too, and how many of them failed.
    requests: u32,
    failed: u32,
    ended: Option<(Instant, CallEnd)>,
}

#[derive(Debug, Clone, PartialEq)]
enum CallEnd {
    Answered,
    /// The tool answered with an error, in words.
    Failed(String),
    /// The AI program went away before the answer.
    Stopped,
    /// What the person decided about a proposal: "written", "declined" or "failed".
    Decided(&'static str),
}

/// How a request waits: each attempt this long, and how often it is asked again at most. The
/// client asks again by itself too, unseen; those retries are counted from the time waited while
/// a request is open, and in full when no answer came.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Patience {
    pub wait: Duration,
    pub retries: u32,
    /// Attempts of the client in one ask of bacnetio's timer.
    pub per_ask: u32,
}

/// What came of a Who-Is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Heard {
    /// The search it began is still running.
    Searching,
    /// This many devices answered with I-Am once the search ended.
    IAm(usize),
    /// The search ended in an error.
    Failed,
    /// The search was given up before it ended.
    Stopped,
    /// Sent without waiting for the answer: a device is asked to announce itself again.
    NotAwaited,
}

#[derive(Debug, Clone, PartialEq)]
enum Outcome {
    Answered,
    NoAnswer,
    /// An error, abort or reject, in words.
    Refused(String),
    /// Given up by bacnetio before it ended, such as a reading stopped.
    Stopped,
}

impl Activity {
    /// A confirmed request to `device` (none when only its address is known) is sent; its id.
    pub fn asking(&self, device: Option<u32>, asked: Asked, patience: Patience) -> u64 {
        self.push(
            device,
            Kind::Request {
                asked,
                patience,
                asked_again: 0,
                ended: None,
            },
        )
    }

    /// bacnetio's timer asks request `id` again.
    pub fn asked_again(&self, id: u64) {
        self.change(id, |kind| {
            if let Kind::Request { asked_again, .. } = kind {
                *asked_again += 1;
            }
        });
    }

    /// Request `id` has ended; `failed` is its error, if any.
    pub fn ended(&self, id: u64, failed: Option<&Error>) {
        let outcome = match failed {
            None => Outcome::Answered,
            Some(error) if crate::failure::is_timeout(error) => Outcome::NoAnswer,
            Some(error) => Outcome::Refused(words::refusal(error)),
        };
        self.end(id, outcome);
    }

    fn end(&self, id: u64, outcome: Outcome) {
        let now = Instant::now();
        let failed = matches!(outcome, Outcome::NoAnswer | Outcome::Refused(_));
        crate::locked(&self.ring).change_counted(id, failed, |kind| {
            if let Kind::Request { ended, .. } = kind {
                *ended = Some((now, outcome));
            }
        });
    }

    /// Request `id` was given up before it ended.
    pub fn stopped(&self, id: u64) {
        self.end(id, Outcome::Stopped);
    }

    /// A search sends its Who-Is to `what` (where, which IDs); stopped when dropped before
    /// [`Search::ended`].
    pub fn who_is(self: &Arc<Self>, what: String) -> Search {
        let id = self.push(
            None,
            Kind::WhoIs {
                what,
                heard: Heard::Searching,
            },
        );
        Search {
            activity: Arc::clone(self),
            id: Some(id),
        }
    }

    /// A Who-Is to `what` was sent without waiting for its answer, or `sent` is false when it
    /// could not be sent.
    pub fn who_is_not_awaited(&self, what: String, sent: bool) {
        let heard = if sent {
            Heard::NotAwaited
        } else {
            Heard::Failed
        };
        self.push(None, Kind::WhoIs { what, heard });
    }

    fn heard(&self, id: u64, what_came: Heard) {
        let failed = what_came == Heard::Failed;
        crate::locked(&self.ring).change_counted(id, failed, |kind| {
            if let Kind::WhoIs { heard, .. } = kind {
                *heard = what_came;
            }
        });
    }

    /// The AI calls `tool` about `device`; the id of its entry, for [`by_ai`] and
    /// [`Activity::call_ended`].
    pub fn call_began(&self, tool: &str, device: Option<u32>) -> u64 {
        crate::locked(&self.ring).push_by(device, Source::Ai, None, Kind::AiCall(Call::new(tool)))
    }

    /// The AI's call `id` was answered, or failed with `failure`.
    pub fn call_ended(&self, id: u64, failure: Option<&str>) {
        let end = failure.map_or(CallEnd::Answered, |reason| {
            CallEnd::Failed(reason.to_string())
        });
        self.end_call(id, end);
    }

    /// The AI's call `id` was given up before its answer: stopped, unless it ended before.
    pub fn call_stopped(&self, id: u64) {
        self.end_call(id, CallEnd::Stopped);
    }

    fn end_call(&self, id: u64, end: CallEnd) {
        let now = Instant::now();
        crate::locked(&self.ring).change_if(id, |entry| match &mut entry.kind {
            Kind::AiCall(call) if call.ended.is_none() => {
                call.ended = Some((now, end));
                true
            }
            _ => false,
        });
    }

    /// The person decided about a proposal of the AI to `tool` on `device`: "written", "declined"
    /// or "failed". An ended call without requests.
    pub fn decided(&self, tool: &str, device: u32, decision: &'static str) {
        let mut call = Call::new(tool);
        call.ended = Some((Instant::now(), CallEnd::Decided(decision)));
        crate::locked(&self.ring).push_by(Some(device), Source::Ai, None, Kind::AiCall(call));
    }

    /// The AI's calls the ring keeps, oldest first.
    pub fn calls(&self) -> Vec<EntryView> {
        let now = Instant::now();
        crate::locked(&self.ring)
            .entries
            .iter()
            .filter(|entry| matches!(entry.kind, Kind::AiCall(_)))
            .map(|entry| entry.view(now))
            .collect()
    }

    /// `device` sent a COV notification: counted in its entry of the minute, or a new one.
    pub fn cov(&self, device: u32) {
        let now = Instant::now();
        let mut ring = crate::locked(&self.ring);
        let current = ring.cov_minute.get(&device).copied();
        let counted = current.is_some_and(|id| {
            ring.change_if(id, |entry| {
                let Kind::Cov { count } = &mut entry.kind else {
                    return false;
                };
                if now.duration_since(entry.started) >= MINUTE {
                    return false;
                }
                *count += 1;
                true
            })
        });
        if !counted {
            let id = ring.push(Some(device), Kind::Cov { count: 1 });
            ring.cov_minute.insert(device, id);
        }
    }

    /// What changed after change `after`, the requests open now and the last minute's count;
    /// `name` gives a device's name where it is known. An `after` beyond the last change is of an
    /// earlier run of the server: every entry kept comes.
    pub fn since(&self, after: u64, name: impl Fn(u32) -> Option<String>) -> Traffic {
        let now = Instant::now();
        let ring = crate::locked(&self.ring);
        let after = if after > ring.last_change { 0 } else { after };
        let mut waiting: BTreeMap<Option<u32>, usize> = BTreeMap::new();
        let mut last_minute = LastMinute::default();
        for entry in &ring.entries {
            match &entry.kind {
                Kind::Request { ended: None, .. } => *waiting.entry(entry.device).or_default() += 1,
                Kind::Request {
                    ended: Some((end, outcome)),
                    ..
                } if now.duration_since(*end) < MINUTE => match outcome {
                    Outcome::Answered => last_minute.ok += 1,
                    Outcome::Stopped => {}
                    _ => last_minute.problems += 1,
                },
                _ => {}
            }
        }
        let named = |device: Option<u32>| device.and_then(&name);
        Traffic {
            run: self.run,
            next: ring.last_change,
            dropped: ring.dropped,
            waiting: waiting
                .into_iter()
                .map(|(device, count)| Waiting {
                    device,
                    name: named(device),
                    count,
                })
                .collect(),
            last_minute,
            entries: ring
                .entries
                .iter()
                .filter(|entry| entry.changed > after || entry.is_open())
                .map(|entry| {
                    let mut view = entry.view(now);
                    view.name = named(entry.device);
                    view
                })
                .collect(),
        }
    }

    fn push(&self, device: Option<u32>, kind: Kind) -> u64 {
        crate::locked(&self.ring).push(device, kind)
    }

    /// Changes entry `id`, if the ring still holds it.
    fn change(&self, id: u64, how: impl FnOnce(&mut Kind)) {
        crate::locked(&self.ring).change_if(id, |entry| {
            how(&mut entry.kind);
            true
        });
    }
}

impl Call {
    fn new(tool: &str) -> Self {
        Call {
            tool: tool.to_string(),
            requests: 0,
            failed: 0,
            ended: None,
        }
    }
}

impl Ring {
    /// An entry for whoever the running task asks for; a request or Who-Is is counted in the AI's
    /// call it is sent for.
    fn push(&mut self, device: Option<u32>, kind: Kind) -> u64 {
        let asker = asker();
        let id = self.push_by(device, asker.source, asker.call, kind);
        if let Some(call) = asker.call {
            self.count_in(call, |call| call.requests += 1);
        }
        id
    }

    fn push_by(
        &mut self,
        device: Option<u32>,
        source: Source,
        call: Option<u64>,
        kind: Kind,
    ) -> u64 {
        self.last_id += 1;
        self.last_change += 1;
        let entry = Entry {
            id: self.last_id,
            changed: self.last_change,
            at: SystemTime::now(),
            started: Instant::now(),
            device,
            source,
            call,
            kind,
        };
        if self.entries.len() == KEPT {
            self.entries.pop_front();
            self.dropped += 1;
        }
        self.entries.push_back(entry);
        self.last_id
    }

    /// Changes entry `id`, and counts a failure in the AI's call it was sent for when `failed`.
    fn change_counted(&mut self, id: u64, failed: bool, how: impl FnOnce(&mut Kind)) {
        let mut call = None;
        self.change_if(id, |entry| {
            how(&mut entry.kind);
            call = entry.call;
            true
        });
        if let Some(call) = call.filter(|_| failed) {
            self.count_in(call, |call| call.failed += 1);
        }
    }

    /// Counts in the AI's call `id`, if the ring still holds it.
    fn count_in(&mut self, id: u64, count: impl FnOnce(&mut Call)) {
        self.change_if(id, |entry| match &mut entry.kind {
            Kind::AiCall(call) => {
                count(call);
                true
            }
            _ => false,
        });
    }

    /// Changes entry `id` when the ring still holds it and `how` says it changed it.
    fn change_if(&mut self, id: u64, how: impl FnOnce(&mut Entry) -> bool) -> bool {
        let change = self.last_change + 1;
        // ids follow each other without gaps, so the entry's place follows from the first one's
        let Some(first) = self.entries.front().map(|entry| entry.id) else {
            return false;
        };
        let Some(entry) = id
            .checked_sub(first)
            .and_then(|place| self.entries.get_mut(place as usize))
        else {
            return false;
        };
        if !how(entry) {
            return false;
        }
        entry.changed = change;
        self.last_change = change;
        true
    }
}

/// The Who-Is of a running search; marked stopped in the activity when dropped before it ended.
pub struct Search {
    activity: Arc<Activity>,
    id: Option<u64>,
}

impl Search {
    /// The search does not wait for the answer: the device was known before.
    pub fn not_awaited(mut self) {
        if let Some(id) = self.id.take() {
            self.activity.heard(id, Heard::NotAwaited);
        }
    }

    /// The search ended: `i_am` devices answered with I-Am, none when it failed.
    pub fn ended(mut self, i_am: Option<usize>) {
        if let Some(id) = self.id.take() {
            self.activity
                .heard(id, i_am.map_or(Heard::Failed, Heard::IAm));
        }
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        if let Some(id) = self.id {
            self.activity.heard(id, Heard::Stopped);
        }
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

    fn asked() -> Asked {
        Asked {
            service: "ReadProperty",
            what: "Analog value 1 present-value".to_string(),
        }
    }

    #[test]
    fn a_changed_entry_comes_again_and_an_open_one_always() {
        let activity = Activity::default();
        let first = activity.asking(Some(5), asked(), PATIENCE);
        let second = activity.asking(Some(5), asked(), PATIENCE);
        activity.ended(second, None);
        let seen = activity.since(0, |_| None);
        assert_eq!(seen.entries.len(), 2);
        assert_eq!(seen.waiting.len(), 1);
        assert_eq!(seen.waiting[0].count, 1);
        assert_eq!(seen.last_minute.ok, 1);
        let again = activity.since(seen.next, |_| None);
        let ids: Vec<u64> = again.entries.iter().map(|entry| entry.id).collect();
        assert_eq!(ids, [first], "only the open one");
        activity.ended(first, None);
        let ended = activity.since(seen.next, |_| None);
        assert_eq!(ended.entries.len(), 1);
        assert!(!ended.entries[0].open);
        assert!(activity.since(ended.next, |_| None).entries.is_empty());
    }

    #[tokio::test]
    async fn each_entry_names_who_asked_also_from_a_task_started_for_them() {
        let activity = Arc::new(Activity::default());
        activity.asking(Some(5), asked(), PATIENCE);
        by_hand(async { activity.asking(Some(5), asked(), PATIENCE) }).await;
        let call = activity.call_began("read_property", Some(5));
        let shared = Arc::clone(&activity);
        by_ai(call, async move {
            shared.asking(Some(5), asked(), PATIENCE);
            let inner = Arc::clone(&shared);
            tokio::spawn(carried(async move {
                inner.asking(Some(5), asked(), PATIENCE);
            }))
            .await
            .unwrap();
            // a task spawned without carrying the asker is bacnetio's own
            let own = Arc::clone(&shared);
            tokio::spawn(async move { own.cov(5) }).await.unwrap();
        })
        .await;
        let seen: Vec<_> = activity
            .since(0, |_| None)
            .entries
            .iter()
            .map(|entry| (entry.source, entry.call))
            .collect();
        assert_eq!(
            seen,
            [
                ("program", None),
                ("hand", None),
                ("ai", None),
                ("ai", Some(call)),
                ("ai", Some(call)),
                ("program", None)
            ]
        );
    }

    #[tokio::test]
    async fn a_call_counts_its_requests_and_their_failures() {
        let activity = Activity::default();
        let call = activity.call_began("read_property", Some(5));
        let head = |activity: &Activity| activity.calls().pop().unwrap();
        assert_eq!(
            (head(&activity).open, head(&activity).result.as_str()),
            (true, "running")
        );
        let (first, second) = by_ai(call, async {
            (
                activity.asking(Some(5), asked(), PATIENCE),
                activity.asking(Some(5), asked(), PATIENCE),
            )
        })
        .await;
        activity.ended(first, None);
        activity.ended(second, Some(&Error::Encoding("broken".into())));
        activity.call_ended(call, None);
        let ended = head(&activity);
        assert_eq!(ended.kind, "ai_call");
        assert_eq!(ended.tool.as_deref(), Some("read_property"));
        assert_eq!(ended.requests, Some(2));
        assert!(ended.problem && !ended.open);
        assert_eq!(ended.result, "partly: 1 of 2 failed");
        // what ended once stays so
        activity.call_stopped(call);
        assert_eq!(head(&activity).result, "partly: 1 of 2 failed");

        let failed = activity.call_began("object", Some(5));
        activity.call_ended(failed, Some("device 5 is not known"));
        assert_eq!(head(&activity).result, "error: device 5 is not known");
        assert!(head(&activity).problem);
        let gone = activity.call_began("search", None);
        activity.call_stopped(gone);
        assert_eq!(head(&activity).result, "stopped");
        activity.decided("propose_write", 5, "declined");
        let decided = head(&activity);
        assert_eq!(
            (decided.decision, decided.requests),
            (Some("declined"), Some(0))
        );
        assert_eq!(decided.result, "ok");
        assert_eq!(activity.calls().len(), 4);
    }

    #[test]
    fn the_ring_keeps_5000_entries_and_counts_those_it_dropped() {
        assert_eq!(KEPT, 5000);
        let activity = Activity::default();
        for _ in 0..KEPT + 3 {
            activity.asking(Some(5), asked(), PATIENCE);
        }
        let seen = activity.since(0, |_| None);
        assert_eq!(seen.entries.len(), KEPT);
        assert_eq!(seen.dropped, 3);
    }

    #[test]
    fn cov_notifications_of_a_device_are_summed_up() {
        let activity = Activity::default();
        activity.cov(3);
        activity.cov(3);
        activity.cov(4);
        let seen = activity.since(0, |device| Some(format!("D{device}")));
        let counts: Vec<(Option<u32>, Option<u64>)> = seen
            .entries
            .iter()
            .map(|entry| (entry.device, entry.count))
            .collect();
        assert_eq!(counts, [(Some(3), Some(2)), (Some(4), Some(1))]);
        assert_eq!(seen.entries[0].name.as_deref(), Some("D3"));
        assert_eq!(seen.entries[0].kind, "cov");
    }

    #[test]
    fn a_search_is_searching_until_it_ends_and_stopped_when_dropped() {
        let activity = Arc::new(Activity::default());
        let result = |activity: &Activity| {
            let entry = activity.since(0, |_| None).entries.pop().unwrap();
            (entry.result, entry.open, entry.problem, entry.count)
        };
        let search = activity.who_is("everywhere".to_string());
        let searching = ("searching".to_string(), true, false, None);
        assert_eq!(result(&activity), searching);
        search.ended(Some(3));
        assert_eq!(
            result(&activity),
            ("3 I-Am".to_string(), false, false, Some(3))
        );
        activity.who_is("everywhere".to_string()).ended(None);
        let failed = ("search failed".to_string(), false, true, None);
        assert_eq!(result(&activity), failed);
        drop(activity.who_is("everywhere".to_string()));
        assert_eq!(
            result(&activity),
            ("stopped".to_string(), false, false, None)
        );
    }

    #[test]
    fn a_who_is_not_awaited_is_failed_when_it_was_not_sent() {
        let activity = Arc::new(Activity::default());
        let result =
            |activity: &Activity| activity.since(0, |_| None).entries.pop().unwrap().result;
        activity.who_is_not_awaited("everywhere, ID 5".to_string(), true);
        assert_eq!(result(&activity), "sent, answer not awaited");
        activity.who_is_not_awaited("everywhere, ID 5".to_string(), false);
        assert_eq!(result(&activity), "search failed");
        activity
            .who_is("everywhere, ID 5".to_string())
            .not_awaited();
        assert_eq!(result(&activity), "sent, answer not awaited");
    }

    #[test]
    fn an_after_beyond_the_last_change_is_of_an_earlier_run() {
        let activity = Activity::default();
        activity.asking(Some(5), asked(), PATIENCE);
        let id = activity.asking(Some(5), asked(), PATIENCE);
        activity.ended(id, None);
        let seen = activity.since(0, |_| None);
        assert_eq!(activity.since(seen.next + 1, |_| None).entries.len(), 2);
    }

    #[test]
    fn the_cov_notifications_of_a_new_minute_get_a_new_entry() {
        let activity = Activity::default();
        activity.cov(3);
        {
            let mut ring = crate::locked(&activity.ring);
            let entry = ring.entries.back_mut().unwrap();
            entry.started -= MINUTE;
        }
        activity.cov(3);
        activity.cov(3);
        let counts: Vec<Option<u64>> = activity
            .since(0, |_| None)
            .entries
            .iter()
            .map(|entry| entry.count)
            .collect();
        assert_eq!(counts, [Some(1), Some(2)]);
    }
}
