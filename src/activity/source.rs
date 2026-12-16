//! Who a request is sent for. The AI's tools run inside [`by_ai`]; a task started from there takes
//! the mark along with [`carried`], so that a reading or search the AI started stays the AI's.

use std::future::Future;

tokio::task_local! {
    static BY_AI: bool;
}

/// Runs `call`, a call of one of the AI's tools: what it asks on the network is the AI's.
pub async fn by_ai<F: Future>(call: F) -> F::Output {
    BY_AI.scope(true, call).await
}

/// `work` to be spawned as a task of its own, for the same asker as the task that spawns it.
pub fn carried<F: Future>(work: F) -> impl Future<Output = F::Output> {
    BY_AI.scope(is_by_ai(), work)
}

/// Whether the running task asks for the AI.
pub fn is_by_ai() -> bool {
    BY_AI.try_with(|by_ai| *by_ai).unwrap_or(false)
}
