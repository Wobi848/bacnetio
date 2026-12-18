//! What bacnetio tells the person besides the answers of the pages, for the Messages view and the
//! dot of the status bar (docs/concept-app-window.md section 9.5): the lines after the one the page
//! last saw.

use axum::Json;
use axum::extract::Query;
use serde::Deserialize;

use crate::messages::{self, Answer};

#[derive(Deserialize)]
pub struct MessagesQuery {
    /// The `next` of the previous answer; none for every line kept.
    #[serde(default)]
    after: u64,
}

pub async fn messages(Query(query): Query<MessagesQuery>) -> Json<Answer> {
    Json(messages::global().since(query.after))
}
