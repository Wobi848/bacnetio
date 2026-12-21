//! What a reading reports while it runs: each request with its duration and outcome (the request
//! log), and how far it is, with the points read so far.

use std::fmt::Display;
use std::future::Future;
use std::time::{Duration, Instant};

use bacnet_types::error::Error;

use crate::connection::ReadError;
use crate::failure;
use crate::points::Point;
use crate::waiting::is_timeout;

/// One request to a device, as the request log shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    /// "ReadPropertyMultiple, 16 objects"
    pub what: String,
    pub took: Duration,
    /// `None` when the device answered; else why not (`failure.rs`).
    pub failed: Option<String>,
    /// The library's own text of a BACnet failure, such as "BACnet abort: reason=10".
    pub code: Option<String>,
}

/// An error of a request, with the BACnet error in it if there is one.
pub trait RequestError: Display {
    fn bacnet(&self) -> Option<&Error>;
}

impl RequestError for Error {
    fn bacnet(&self) -> Option<&Error> {
        Some(self)
    }
}

impl RequestError for ReadError {
    fn bacnet(&self) -> Option<&Error> {
        match self {
            ReadError::Request(error) => Some(error),
            ReadError::Decode(_) => None,
        }
    }
}

pub enum Event<'a> {
    /// A request is sent; [`Event::Request`] follows once it has ended.
    Asking,
    Request(Request),
    /// Entries of the object list known so far, of all; `total` is `None` until the length is known.
    Listed {
        read: usize,
        total: Option<usize>,
    },
    /// Points whose values were read so far, and all points, read or not.
    Values {
        read: usize,
        points: &'a [Point],
    },
}

/// Receives the events of a reading; `&|_| {}` when nobody listens.
pub type Observer<'a> = &'a (dyn Fn(Event<'_>) + Sync);

/// Runs a request, measures it and reports it; `tries` is how often it is sent before it counts as
/// unanswered.
pub async fn timed<T, E: RequestError>(
    observe: Observer<'_>,
    tries: u32,
    what: impl FnOnce() -> String,
    request: impl Future<Output = Result<T, E>>,
) -> Result<T, E> {
    observe(Event::Asking);
    let started = Instant::now();
    let result = request.await;
    let took = started.elapsed();
    let error = result.as_ref().err();
    observe(Event::Request(Request {
        what: what(),
        took,
        failed: error.map(|error| match error.bacnet() {
            Some(bacnet) if is_timeout(bacnet) => failure::no_answer_after(tries, took),
            Some(bacnet) => failure::words(bacnet),
            None => error.to_string(),
        }),
        code: error
            .and_then(RequestError::bacnet)
            .map(ToString::to_string),
    }));
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[tokio::test]
    async fn a_request_without_answer_logs_how_long_it_waited() {
        let logged = Mutex::new(Vec::new());
        let observe = |event: Event<'_>| {
            if let Event::Request(request) = event {
                logged.lock().unwrap().push(request);
            }
        };
        let result: Result<(), Error> = timed(&observe, 2, || "ReadProperty".into(), async {
            tokio::time::sleep(Duration::from_millis(30)).await;
            Err(crate::waiting::no_answer())
        })
        .await;
        assert!(result.is_err());
        let logged = logged.into_inner().unwrap();
        assert_eq!(logged.len(), 1);
        assert!(logged[0].took >= Duration::from_millis(30));
        // a busy machine may wait longer than asked
        let waited = logged[0].took.as_secs_f64();
        assert_eq!(
            logged[0].failed,
            Some(format!("no answer (after 2 tries, {waited:.1} s)"))
        );
        assert_eq!(logged[0].code.as_deref(), Some("BACnet abort: reason=10"));
    }
}
