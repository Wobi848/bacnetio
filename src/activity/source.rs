//! Who a request is sent for (docs/concept-ai-activity.md): the AI, the person, or bacnetio by
//! itself. A route of the page runs inside [`by_hand`], a call of the AI's tools inside [`by_ai`]
//! with its call's id; a task started from there takes the asker along with [`carried`], so that a
//! reading or search a click or the AI started stays theirs. What runs without either (asking known
//! devices again, COV notifications) is bacnetio's own.

use std::future::Future;

tokio::task_local! {
    static ASKER: Asker;
}

/// Who asked for an entry of the activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// A click or key in the page.
    Hand,
    /// A call of the AI's tools.
    Ai,
    /// bacnetio on its own, without a click.
    Program,
}

impl Source {
    /// As `GET /api/traffic` names it.
    pub fn word(self) -> &'static str {
        match self {
            Source::Hand => "hand",
            Source::Ai => "ai",
            Source::Program => "program",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Asker {
    pub source: Source,
    /// The AI's call the work is done for: the id of its entry in the activity.
    pub call: Option<u64>,
}

/// Runs `work` for the person: a route of the page.
pub async fn by_hand<F: Future>(work: F) -> F::Output {
    let asker = Asker {
        source: Source::Hand,
        call: None,
    };
    ASKER.scope(asker, work).await
}

/// Runs `call`, the AI's call with the activity's id `id`: what it asks on the network is the AI's.
pub async fn by_ai<F: Future>(id: u64, call: F) -> F::Output {
    let asker = Asker {
        source: Source::Ai,
        call: Some(id),
    };
    ASKER.scope(asker, call).await
}

/// `work` to be spawned as a task of its own, for the same asker as the task that spawns it.
pub fn carried<F: Future>(work: F) -> impl Future<Output = F::Output> {
    ASKER.scope(asker(), work)
}

/// Who the running task asks for; bacnetio itself outside of a route or a call.
pub(super) fn asker() -> Asker {
    ASKER.try_with(|asker| *asker).unwrap_or(Asker {
        source: Source::Program,
        call: None,
    })
}

/// Who the running task asks for.
pub fn source() -> Source {
    asker().source
}
