//! What bacnetio does on the network, live (docs/concept-traffic.md): every confirmed request to a
//! device, each search's Who-Is with the I-Am it brought, and the COV notifications per device and
//! minute, in a ring of the last [`KEPT`] entries kept in memory. The client of a connection writes
//! to it (`waiting/client.rs`); the server reads it (`GET /api/traffic`).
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
pub use source::{by_ai, carried, is_by_ai};
pub use view::{EntryView, LastMinute, Retry, Traffic, Waiting};
pub use words::Asked;

/// Entries kept, the latest ones: a long site visit belongs in the capture.
pub const KEPT: usize = 2000;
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
    /// Sent for a call of the AI's tools.
    by_ai: bool,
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
        self.change(id, |kind| {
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
        self.change(id, |kind| {
            if let Kind::WhoIs { heard, .. } = kind {
                *heard = what_came;
            }
        });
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

impl Ring {
    fn push(&mut self, device: Option<u32>, kind: Kind) -> u64 {
        self.last_id += 1;
        self.last_change += 1;
        let entry = Entry {
            id: self.last_id,
            changed: self.last_change,
            at: SystemTime::now(),
            started: Instant::now(),
            device,
            by_ai: is_by_ai(),
            kind,
        };
        if self.entries.len() == KEPT {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
        self.last_id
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
    async fn what_the_ai_asks_is_marked_also_from_a_task_it_started() {
        let activity = Arc::new(Activity::default());
        activity.asking(Some(5), asked(), PATIENCE);
        let shared = Arc::clone(&activity);
        by_ai(async move {
            shared.asking(Some(5), asked(), PATIENCE);
            let inner = Arc::clone(&shared);
            tokio::spawn(carried(async move {
                inner.asking(Some(5), asked(), PATIENCE);
            }))
            .await
            .unwrap();
        })
        .await;
        let marked: Vec<_> = activity
            .since(0, |_| None)
            .entries
            .iter()
            .map(|entry| entry.source)
            .collect();
        assert_eq!(marked, [None, Some("ai"), Some("ai")]);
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
