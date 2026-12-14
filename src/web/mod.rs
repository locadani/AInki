pub mod error;

use axum::{Json, Router, routing::get};
use serde_json::{Value, json};

use crate::{AppState, core};
use error::ApiError;

/// The routes under `/api`.
pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .fallback(not_found)
}

async fn health() -> Json<Value> {
    Json(json!({}))
}

pub(crate) async fn not_found() -> ApiError {
    core::Error::NotFound.into()
}
