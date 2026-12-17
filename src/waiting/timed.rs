//! bacnetio's own timer around a request: each attempt ends after the timeout set, and the
//! request is asked again as often as the retries set allow (docs/concept-mstp.md).

use std::future::Future;
use std::time::Duration;

use bacnet_types::error::Error;

use super::{Timing, is_timeout, no_answer};

/// Runs `request` as the client does when nothing is set. With a timeout set, each attempt ends
/// after it, for the whole answer, and is asked again as often as the retries allow (without them
/// as often as the client's own, `client_retries`). With only retries set, the client keeps its own wait and retries for each
/// answer part, and the whole request is asked again that often after the client found no answer:
/// a long answer in many segments still comes through as before.
///
/// An attempt cut short is dropped, and with it the client's transaction (bacnet-client frees it on
/// drop), so nothing of it is sent again. `asked_again` hears of each attempt after the first.
pub(super) async fn ask_timed<R, F>(
    timing: Timing,
    client_retries: u8,
    asked_again: &(dyn Fn() + Sync),
    request: impl Fn() -> F,
) -> Result<R, Error>
where
    F: Future<Output = Result<R, Error>>,
{
    let Some(timeout_ms) = timing.timeout_ms else {
        let mut retries = timing.retries.unwrap_or(0);
        loop {
            match request().await {
                Err(error) if is_timeout(&error) && retries > 0 => {
                    retries -= 1;
                    asked_again();
                }
                result => return result,
            }
        }
    };
    let wait = Duration::from_millis(timeout_ms);
    let attempts = timing.retries.unwrap_or(u32::from(client_retries)) + 1;
    for attempt in 1..=attempts {
        if attempt > 1 {
            asked_again();
        }
        match tokio::time::timeout(wait, request()).await {
            // the client gave up first: it was built before this value was set
            Ok(Err(error)) if is_timeout(&error) && attempt < attempts => {}
            Ok(result) => return result,
            Err(_) => {}
        }
    }
    Err(no_answer())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    /// A request that takes `took` per attempt and answers from attempt `answering` on; the client's
    /// own wait is `client_wait`, after which it reports no answer.
    async fn attempt(
        asked: &AtomicU32,
        took: Duration,
        client_wait: Duration,
        answering: u32,
    ) -> Result<u32, Error> {
        let attempt = asked.fetch_add(1, Ordering::SeqCst) + 1;
        if attempt < answering || took > client_wait {
            tokio::time::sleep(client_wait).await;
            return Err(no_answer());
        }
        tokio::time::sleep(took).await;
        Ok(attempt)
    }

    fn timing(timeout_ms: Option<u64>, retries: Option<u32>) -> Timing {
        Timing {
            timeout_ms,
            retries,
        }
    }

    /// Retries alone keep the client's wait per answer part: an answer that takes longer than the
    /// client's 2 s in all, as a long one in segments does, still comes through.
    #[tokio::test(start_paused = true)]
    async fn retries_alone_do_not_cut_a_long_answer_short() {
        let asked = AtomicU32::new(0);
        let answer = ask_timed(timing(None, Some(2)), 1, &|| {}, || {
            attempt(&asked, Duration::from_secs(5), Duration::from_secs(60), 1)
        })
        .await;
        assert_eq!(answer.unwrap(), 1);
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn retries_alone_ask_again_after_the_client_found_no_answer() {
        let asked = AtomicU32::new(0);
        let answer = ask_timed(timing(None, Some(2)), 1, &|| {}, || {
            attempt(&asked, Duration::ZERO, Duration::from_secs(2), 3)
        })
        .await;
        assert_eq!(answer.unwrap(), 3);
        let asked = AtomicU32::new(0);
        let answer = ask_timed(timing(None, Some(1)), 1, &|| {}, || {
            attempt(&asked, Duration::ZERO, Duration::from_secs(2), 3)
        })
        .await;
        assert!(is_timeout(&answer.unwrap_err()));
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }

    /// A timeout set ends each attempt for the whole answer, even while the client would wait on.
    #[tokio::test(start_paused = true)]
    async fn a_timeout_ends_each_attempt_and_the_retries_ask_again() {
        let asked = AtomicU32::new(0);
        let slow = || attempt(&asked, Duration::from_secs(5), Duration::from_secs(60), 1);
        let answer = ask_timed(timing(Some(1000), Some(2)), 1, &|| {}, slow).await;
        assert!(is_timeout(&answer.unwrap_err()));
        assert_eq!(asked.load(Ordering::SeqCst), 3);
        let answer = ask_timed(timing(Some(8000), Some(0)), 1, &|| {}, slow).await;
        assert!(answer.is_ok());
    }
}
