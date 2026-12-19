//! The logged-in user's own account.

use axum::{
    Router,
    extract::State,
    http::HeaderMap,
    routing::{get, post},
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    error::ApiError,
    extract::Json,
    session::{self, AuthUser, CookieHeader},
};
use crate::{AppState, core, core::limits, core::users};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/me", get(me).patch(change))
        .route("/me/password", post(change_password))
        .route("/me/allowance", get(allowance))
}

/// The app asks this when it opens, which is when the cookie gets renewed: the
/// browser must not forget a session that the server has extended.
async fn me(
    user: AuthUser,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<([CookieHeader; 1], axum::Json<users::User>), ApiError> {
    let account = users::get(&state.pool, user.id).await?;
    let token = session::token(&headers).ok_or(core::Error::NotLoggedIn)?;
    Ok(([session::set_cookie(&state, token)], axum::Json(account)))
}

async fn change(
    user: AuthUser,
    State(state): State<AppState>,
    Json(changes): Json<users::Changes>,
) -> Result<axum::Json<Value>, ApiError> {
    users::update(&state.pool, user.id, changes).await?;
    Ok(axum::Json(json!({})))
}

/// What is left of the free allowance, and of the credits.
async fn allowance(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<axum::Json<limits::Allowance>, ApiError> {
    let allowance = limits::allowance(&state.pool, user.id, Utc::now()).await?;
    Ok(axum::Json(allowance))
}

#[derive(Deserialize)]
struct NewPassword {
    current: String,
    new: String,
}

async fn change_password(
    user: AuthUser,
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(form): Json<NewPassword>,
) -> Result<axum::Json<Value>, ApiError> {
    let token = session::token(&headers).ok_or(core::Error::NotLoggedIn)?;
    users::change_password(&state.pool, user.id, &form.current, &form.new, token).await?;
    Ok(axum::Json(json!({})))
}
