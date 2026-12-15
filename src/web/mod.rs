mod account;
mod admin;
mod ai;
mod auth;
mod decks;
pub mod error;
mod export;
pub mod extract;
mod notes;
pub mod session;
mod study;

use axum::{Json, Router, http::StatusCode, response::IntoResponse, routing::get};
use serde_json::{Value, json};

use crate::{AppState, core};
use error::ApiError;

/// The routes under `/api`.
pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .merge(auth::router())
        .merge(account::router())
        .merge(decks::router())
        .merge(notes::router())
        .merge(ai::router())
        .merge(study::router())
        .merge(export::router())
        .merge(admin::router())
        .fallback(not_found)
        // Applies to the routes above it, so it stays last.
        .method_not_allowed_fallback(method_not_allowed)
}

async fn health() -> Json<Value> {
    Json(json!({}))
}

pub(crate) async fn not_found() -> ApiError {
    core::Error::NotFound.into()
}

/// The app never uses a wrong method, so this has no message of its own.
async fn method_not_allowed() -> impl IntoResponse {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        Json(json!({"error": "failed"})),
    )
}
