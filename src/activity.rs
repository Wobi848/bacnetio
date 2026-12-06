//! What bacnetio does on the network, live (docs/concept-traffic.md): every confirmed request to a
//! device, each search's Who-Is with the I-Am it brought, and the COV notifications per device and
//! minute, in a ring of the last [`KEPT`] entries kept in memory. The client of a connection writes
//! to it (`waiting/client.rs`); the server reads it (`GET /api/traffic`).
//!
//! An entry keeps its id. Each change (a request sent, asked again or ended, a further COV
//! notification, the I-Am of a search counted) gets the next change number, so that a reader asking
//! for what changed after the number it last got sees an entry again when it changed.

mod view;
mod words;

use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use bacnet_types::error::Error;
pub use view::{EntryView, LastMinute, Retry, Traffic, Waiting};
pub use words::{Asked, in_words};

/// Entries kept, the latest ones: a long site visit belongs in the capture.
pub const KEPT: usize = 2000;
/// The COV notifications of a device are summed up per this long, and the head counts this long.
const MINUTE: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct Activity {
    ring: Mutex<Ring>,
}

#[derive(Default)]
struct Ring {
    entries: VecDeque<Entry>,
    last_id: u64,
    last_change: u64,
}

struct Entry {
    id: u64,
    changed: u64,
    at: SystemTime,
    started: Instant,
    device: Option<u32>,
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
        i_am: usize,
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
            Some(error) if crate::waiting::is_timeout(error) => Outcome::NoAnswer,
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

    /// A search sends its Who-Is to `what` (where, which IDs); its id.
    pub fn who_is(&self, what: String) -> u64 {
        self.push(None, Kind::WhoIs { what, i_am: 0 })
    }

    /// The search of Who-Is `id` heard `count` devices answer.
    pub fn heard(&self, id: u64, count: usize) {
        self.change(id, |kind| {
            if let Kind::WhoIs { i_am, .. } = kind {
                *i_am = count;
            }
        });
    }

    /// `device` sent a COV notification: counted in its entry of the minute, or a new one.
    pub fn cov(&self, device: u32) {
        let now = Instant::now();
        let current = crate::locked(&self.ring)
            .entries
            .iter()
            .rev()
            .take_while(|entry| now.duration_since(entry.started) < MINUTE)
            .find(|entry| entry.device == Some(device) && matches!(entry.kind, Kind::Cov { .. }))
            .map(|entry| entry.id);
        match current {
            Some(id) => self.change(id, |kind| {
                if let Kind::Cov { count } = kind {
                    *count += 1;
                }
            }),
            None => {
                self.push(Some(device), Kind::Cov { count: 1 });
            }
        }
    }

    /// What changed after change `after`, the requests open now and the last minute's count;
    /// `name` gives a device's name where it is known.
    pub fn since(&self, after: u64, name: impl Fn(u32) -> Option<String>) -> Traffic {
        let now = Instant::now();
        let ring = crate::locked(&self.ring);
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
        let mut ring = crate::locked(&self.ring);
        ring.last_id += 1;
        ring.last_change += 1;
        let entry = Entry {
            id: ring.last_id,
            changed: ring.last_change,
            at: SystemTime::now(),
            started: Instant::now(),
            device,
            kind,
        };
        if ring.entries.len() == KEPT {
            ring.entries.pop_front();
        }
        ring.entries.push_back(entry);
        ring.last_id
    }

    /// Changes entry `id`, if the ring still holds it.
    fn change(&self, id: u64, how: impl FnOnce(&mut Kind)) {
        let mut ring = crate::locked(&self.ring);
        let change = ring.last_change + 1;
        // ids follow each other without gaps, so the entry's place follows from the first one's
        let Some(first) = ring.entries.front().map(|entry| entry.id) else {
            return;
        };
        let Some(entry) = id
            .checked_sub(first)
            .and_then(|place| ring.entries.get_mut(place as usize))
        else {
            return;
        };
        how(&mut entry.kind);
        entry.changed = change;
        ring.last_change = change;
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
}
