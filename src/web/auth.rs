//! Getting in and out: log in, log out, invitation and reset links.

use axum::{
    Router,
    extract::State,
    http::HeaderMap,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    error::ApiError,
    extract::{Json, Path},
    session::{self, CookieHeader},
};
use crate::{
    AppState,
    core::{links, sessions, users},
};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/login", post(log_in))
        .route("/logout", post(log_out))
        .route("/links/{token}", get(link))
        .route("/links/{token}/invite", post(accept_invite))
        .route("/links/{token}/reset", post(reset))
}

/// An answer that also sets or clears the session cookie.
type WithCookie = ([CookieHeader; 1], axum::Json<Value>);

/// The answer that leaves the browser logged in as the user.
async fn logged_in(state: &AppState, user_id: Uuid) -> Result<WithCookie, ApiError> {
    let token = sessions::create(&state.pool, user_id).await?;
    Ok(([session::set_cookie(state, &token)], axum::Json(json!({}))))
}

#[derive(Deserialize)]
struct LogIn {
    username: String,
    password: String,
    time_zone: String,
}

async fn log_in(
    State(state): State<AppState>,
    Json(form): Json<LogIn>,
) -> Result<WithCookie, ApiError> {
    let user_id =
        users::log_in(&state.pool, &form.username, &form.password, &form.time_zone).await?;
    logged_in(&state, user_id).await
}

/// Works with a dead session too, so the browser can always drop its cookie.
async fn log_out(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<WithCookie, ApiError> {
    if let Some(token) = session::token(&headers) {
        sessions::end(&state.pool, token).await?;
    }
    Ok(([session::clear_cookie(&state)], axum::Json(json!({}))))
}

async fn link(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<axum::Json<Value>, ApiError> {
    let (kind, name) = links::live_link(&state.pool, &token).await?;
    let mut answer = json!({ "kind": kind });
    if let Some(name) = name {
        answer["name"] = name.into();
    }
    Ok(axum::Json(answer))
}

/// Accepting an invitation logs in: the screen leads straight to the app.
async fn accept_invite(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Json(account): Json<links::NewAccount>,
) -> Result<WithCookie, ApiError> {
    let user_id = links::accept_invite(&state.pool, &token, account).await?;
    logged_in(&state, user_id).await
}

#[derive(Deserialize)]
struct Reset {
    password: String,
}

/// A reset does not log in: the screen leads to "Log in".
async fn reset(
    State(state): State<AppState>,
    Path(token): Path<String>,
    Json(form): Json<Reset>,
) -> Result<axum::Json<Value>, ApiError> {
    links::use_reset(&state.pool, &token, &form.password).await?;
    Ok(axum::Json(json!({})))
}
