//! How long bacnetio waits for an answer and how often it asks again (docs/concept-mstp.md,
//! "Waiting for answers"). Without a value of its own the client of rusty-bacnet does it, per
//! answer part, as before. A value set in the search settings or for one device is bacnetio's own
//! timer around each whole request ([`Client`]), since the client takes one timeout for all
//! requests, fixed when it is built.

mod client;
mod known;
mod timed;

use std::collections::BTreeMap;
use std::time::Duration;

use bacnet_types::enums::AbortReason;
use bacnet_types::error::{Error, RemoteError};
use serde::{Deserialize, Serialize};

use crate::activity::Patience;

pub use client::Client;

/// The client's wait for an answer over BACnet/IP and BACnet/SC.
pub const IP_TIMEOUT_MS: u64 = 2000;
/// On MS/TP an answer waits for the token: a ring of many stations takes a while to come round.
pub const MSTP_TIMEOUT_MS: u64 = 3000;
/// How often the client asks again when no answer comes.
pub const RETRIES: u8 = 1;
/// The limits of a value set: shorter than half a second is no answer even from a fast device,
/// longer than a minute holds up every list waiting behind the request.
pub const SHORTEST_TIMEOUT_MS: u64 = 500;
pub const LONGEST_TIMEOUT_MS: u64 = 60_000;
pub const MOST_RETRIES: u32 = 5;
/// Requests in a row without any answer before a device counts as gone while it is read: one
/// unanswered request is a slow bus or a lost frame, not the end of the device.
pub const SILENT_IN_A_ROW: usize = 3;

/// A timeout and a number of retries as set in the search settings or for a device; each may be
/// left empty for what applies otherwise.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timing {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retries: Option<u32>,
}

impl Timing {
    pub fn is_set(&self) -> bool {
        self.timeout_ms.is_some() || self.retries.is_some()
    }

    /// The value as given, or why it is out of the limits, in words.
    pub fn checked(self) -> Result<Self, String> {
        if let Some(timeout) = self.timeout_ms
            && !(SHORTEST_TIMEOUT_MS..=LONGEST_TIMEOUT_MS).contains(&timeout)
        {
            return Err(format!(
                "the timeout is from {SHORTEST_TIMEOUT_MS} to {LONGEST_TIMEOUT_MS} ms"
            ));
        }
        if self.retries.is_some_and(|retries| retries > MOST_RETRIES) {
            return Err(format!("the retries are from 0 to {MOST_RETRIES}"));
        }
        Ok(self)
    }

    /// How a request with these values waits, for the activity: per attempt, and how often it is
    /// asked again in all, the client's own retry included; `client_timeout_ms` is the client's
    /// wait per answer part.
    pub fn patience(self, client_timeout_ms: u64) -> Patience {
        let client_attempts = u32::from(RETRIES) + 1;
        match self.timeout_ms {
            Some(timeout_ms) => Patience {
                wait: Duration::from_millis(timeout_ms),
                retries: self.retries.unwrap_or(u32::from(RETRIES)),
                per_ask: 1,
            },
            None => Patience {
                wait: Duration::from_millis(client_timeout_ms),
                retries: (self.retries.unwrap_or(0) + 1) * client_attempts - 1,
                per_ask: client_attempts,
            },
        }
    }

    /// Its own values, and those of `under` where it has none.
    fn over(self, under: Timing) -> Timing {
        Timing {
            timeout_ms: self.timeout_ms.or(under.timeout_ms),
            retries: self.retries.or(under.retries),
        }
    }
}

/// Everything set for a connection: in the search settings, and for the devices of the site.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Timings {
    pub search: Timing,
    pub devices: BTreeMap<u32, Timing>,
}

impl Timings {
    /// What applies to `device`: its own values, else those of the search.
    pub fn of(&self, device: u32) -> Timing {
        self.devices
            .get(&device)
            .copied()
            .unwrap_or_default()
            .over(self.search)
    }

    /// How long the client waits per answer part: the link's `default_ms` while nothing is set,
    /// else the longest timeout that applies anywhere, so that bacnetio's own timer is the one
    /// that ends a request with a value set.
    pub fn client_timeout_ms(&self, default_ms: u64) -> u64 {
        let anything_set =
            self.search.is_set() || self.devices.values().any(|timing| timing.is_set());
        if !anything_set {
            return default_ms;
        }
        self.devices
            .values()
            .filter_map(|timing| timing.timeout_ms)
            .chain([self.search.timeout_ms.unwrap_or(default_ms)])
            .max()
            .unwrap_or(default_ms)
    }
}

/// No answer at all, as opposed to an answer that refuses.
pub fn is_timeout(error: &Error) -> bool {
    matches!(
        error,
        Error::Remote(RemoteError::Abort {
            reason: AbortReason::TSM_TIMEOUT
        })
    )
}

/// The error of the client's own timeout, so a request ended by bacnetio's timer reads the same.
pub(crate) fn no_answer() -> Error {
    Error::Remote(RemoteError::Abort {
        reason: AbortReason::TSM_TIMEOUT,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_local_tsm_timeout_counts_as_no_answer() {
        assert!(is_timeout(&no_answer()));
        assert!(!is_timeout(&Error::Remote(RemoteError::Abort {
            reason: AbortReason::SEGMENTATION_NOT_SUPPORTED
        })));
    }

    #[test]
    fn a_device_takes_its_own_values_before_those_of_the_search() {
        let mut timings = Timings {
            search: Timing {
                timeout_ms: Some(4000),
                retries: Some(2),
            },
            ..Timings::default()
        };
        timings.devices.insert(
            7,
            Timing {
                timeout_ms: Some(9000),
                retries: None,
            },
        );
        assert_eq!(
            timings.of(7),
            Timing {
                timeout_ms: Some(9000),
                retries: Some(2)
            }
        );
        assert_eq!(timings.of(8), timings.search);
    }

    #[test]
    fn the_client_waits_as_long_as_the_longest_value_set_and_as_before_without_one() {
        let mut timings = Timings::default();
        assert_eq!(timings.client_timeout_ms(MSTP_TIMEOUT_MS), MSTP_TIMEOUT_MS);
        timings.devices.insert(
            3,
            Timing {
                timeout_ms: None,
                retries: Some(3),
            },
        );
        assert_eq!(timings.client_timeout_ms(IP_TIMEOUT_MS), IP_TIMEOUT_MS);
        timings.search.timeout_ms = Some(1000);
        assert_eq!(timings.client_timeout_ms(IP_TIMEOUT_MS), 1000);
        timings.devices.insert(
            4,
            Timing {
                timeout_ms: Some(8000),
                retries: None,
            },
        );
        assert_eq!(timings.client_timeout_ms(IP_TIMEOUT_MS), 8000);
    }

    #[test]
    fn the_retries_of_the_client_count_as_retries_of_the_request() {
        let nothing = Timing::default().patience(IP_TIMEOUT_MS);
        assert_eq!(nothing.wait, Duration::from_millis(IP_TIMEOUT_MS));
        assert_eq!((nothing.retries, nothing.per_ask), (1, 2));
        let retries = Timing {
            timeout_ms: None,
            retries: Some(2),
        };
        assert_eq!(retries.patience(IP_TIMEOUT_MS).retries, 5);
        let own = Timing {
            timeout_ms: Some(700),
            retries: Some(3),
        }
        .patience(IP_TIMEOUT_MS);
        assert_eq!(own.wait, Duration::from_millis(700));
        assert_eq!((own.retries, own.per_ask), (3, 1));
    }

    #[test]
    fn a_value_out_of_the_limits_is_refused_in_words() {
        let timing = |timeout_ms, retries| Timing {
            timeout_ms,
            retries,
        };
        assert!(timing(None, None).checked().is_ok());
        assert!(timing(Some(SHORTEST_TIMEOUT_MS), Some(0)).checked().is_ok());
        assert!(
            timing(Some(LONGEST_TIMEOUT_MS), Some(MOST_RETRIES))
                .checked()
                .is_ok()
        );
        assert!(
            timing(Some(SHORTEST_TIMEOUT_MS - 1), None)
                .checked()
                .unwrap_err()
                .contains("timeout")
        );
        assert!(
            timing(Some(LONGEST_TIMEOUT_MS + 1), None)
                .checked()
                .is_err()
        );
        assert!(
            timing(None, Some(MOST_RETRIES + 1))
                .checked()
                .unwrap_err()
                .contains("retries")
        );
    }
}
