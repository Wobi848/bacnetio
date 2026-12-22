//! What bacnetio tells the person besides the answers of the pages, for the Messages view and the
//! dot of the status bar (docs/concept-app-window.md section 9.5): the lines after the one the page
//! last saw. The answer also says what else changed outside the page, so that the one poll that
//! runs anyway keeps the page current (docs/api.md, "Changes").

use axum::Json;
use axum::extract::{Query, State};
use serde::{Deserialize, Serialize};

use super::session::{AppState, Shared};
use super::{recording, site};
use crate::messages::{self, Answer};

#[derive(Deserialize)]
pub struct MessagesQuery {
    /// The `next` of the previous answer; none for every line kept.
    #[serde(default)]
    after: u64,
}

/// Counters and revisions: a page compares them with those of the last answer and asks again only
/// for what differs.
#[derive(Serialize)]
pub struct Changes {
    /// Alarm messages received since the start.
    events: u64,
    /// Entries of the write log.
    log: usize,
    /// Values held by writes of this session.
    held: usize,
    recording: u64,
    sites: u64,
}

#[derive(Serialize)]
pub struct Polled {
    #[serde(flatten)]
    answer: Answer,
    changes: Changes,
}

fn changes(state: &AppState) -> Changes {
    let journal = crate::locked(&state.journal);
    Changes {
        events: state
            .events_received
            .load(std::sync::atomic::Ordering::Relaxed),
        log: journal.entries().len(),
        held: journal.held().len(),
        recording: recording::revision(state),
        sites: site::revision(state),
    }
}

pub async fn messages(
    State(state): State<Shared>,
    Query(query): Query<MessagesQuery>,
) -> Json<Polled> {
    Json(Polled {
        answer: messages::global().since(query.after),
        changes: changes(&state),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::write::{Action, Entry};
    use bacnet_types::enums::ObjectType;
    use bacnet_types::primitives::{ObjectIdentifier, PropertyValue};
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use std::time::SystemTime;

    async fn ask(state: &Shared) -> serde_json::Value {
        let Json(polled) =
            messages(State(Arc::clone(state)), Query(MessagesQuery { after: 0 })).await;
        serde_json::to_value(polled).unwrap()
    }

    /// A second window, or the AI after a confirmation, changes what the first one shows; the
    /// counters are how the first one finds out without asking for everything.
    #[tokio::test]
    async fn the_answer_says_what_changed_outside_the_page() {
        let state: Shared = Arc::new(AppState::default());
        let before = ask(&state).await;
        assert!(before["run"].is_u64() && before["entries"].is_array());

        state.events_received.fetch_add(1, Ordering::Relaxed);
        crate::locked(&state.journal).record(Entry {
            time: SystemTime::UNIX_EPOCH,
            device: 1,
            address: None,
            object: ObjectIdentifier::new(ObjectType::ANALOG_VALUE, 1).unwrap(),
            priority: Some(8),
            action: Action::Write(PropertyValue::Real(1.0)),
            error: None,
            proposed_by_ai: false,
        });
        crate::locked(&state.recording)
            .add(crate::record::RecordedPoint {
                device: 1,
                object: ObjectIdentifier::new(ObjectType::ANALOG_VALUE, 1).unwrap(),
                name: None,
                units: None,
            })
            .unwrap();
        let after = ask(&state).await;
        assert_ne!(
            after["changes"]["recording"],
            before["changes"]["recording"]
        );
        assert_eq!(after["changes"]["events"], 1);
        assert_eq!(after["changes"]["log"], 1);
        assert_eq!(after["changes"]["held"], 1);
        assert_eq!(after["changes"]["sites"], before["changes"]["sites"]);
        assert_eq!(after["run"], before["run"], "one process, one run");
    }
}
