//! What only the admin may do, and the feedback users send. Every admin handler
//! asks for `AdminUser` first, so nobody else gets as far as reading a request.

use axum::{
    Router,
    body::Bytes,
    extract::{State, rejection::BytesRejection},
    http::header,
    response::IntoResponse,
    routing::{delete, get, post, put},
};
use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    error::ApiError,
    extract::{Json, Path, Query},
    session::{AdminUser, AuthUser},
};
use crate::{
    AppState,
    core::{self, admin, feedback, prompts},
};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/invites", get(invites).post(invite))
        .route("/admin/invites/{id}", delete(revoke_invite))
        .route("/admin/invites/{id}/extend", post(extend_invite))
        .route("/admin/invites/{id}/new-link", post(new_invite_link))
        .route("/admin/users", get(users))
        .route("/admin/users/{id}", get(user))
        .route("/admin/users/{id}/limit", put(set_limit))
        .route("/admin/users/{id}/topups", post(add_topup))
        .route("/admin/users/{id}/topups/{topup_id}", delete(remove_topup))
        .route("/admin/users/{id}/suspend", post(suspend))
        .route("/admin/users/{id}/reactivate", post(reactivate))
        .route("/admin/users/{id}/reset-link", post(reset_link))
        .route(
            "/admin/default-limit",
            get(default_limit).put(set_default_limit),
        )
        .route("/admin/prompt", get(prompt).put(upload_prompt))
        .route(
            "/admin/language-instructions",
            get(all_language_instructions),
        )
        .route(
            "/admin/languages/{code}/instructions",
            get(language_instructions).put(set_language_instructions),
        )
        .route("/admin/feedback", get(messages))
        .route("/feedback", post(send_feedback))
}

#[derive(Deserialize)]
struct NewInvite {
    name: String,
    days: i64,
}

#[derive(Deserialize)]
struct Extension {
    days: i64,
}

async fn invite(
    admin: AdminUser,
    State(state): State<AppState>,
    Json(form): Json<NewInvite>,
) -> Result<axum::Json<admin::Invite>, ApiError> {
    let invite = admin::invite(&state.pool, admin.id, &form.name, form.days).await?;
    Ok(axum::Json(invite))
}

#[derive(Deserialize)]
struct InviteFilter {
    status: Option<String>,
}

async fn invites(
    admin: AdminUser,
    State(state): State<AppState>,
    Query(filter): Query<InviteFilter>,
) -> Result<axum::Json<Vec<admin::InviteRow>>, ApiError> {
    let rows = admin::invites(&state.pool, admin.id, filter.status.as_deref()).await?;
    Ok(axum::Json(rows))
}

async fn extend_invite(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(form): Json<Extension>,
) -> Result<axum::Json<Value>, ApiError> {
    let expires_at = admin::extend_invite(&state.pool, admin.id, &id, form.days).await?;
    Ok(axum::Json(json!({ "expires_at": expires_at })))
}

async fn new_invite_link(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<axum::Json<admin::Invite>, ApiError> {
    let invite = admin::new_invite_link(&state.pool, admin.id, &id).await?;
    Ok(axum::Json(invite))
}

async fn revoke_invite(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<axum::Json<Value>, ApiError> {
    admin::revoke_invite(&state.pool, admin.id, &id).await?;
    Ok(axum::Json(json!({})))
}

#[derive(Deserialize)]
struct Range {
    from: NaiveDate,
    to: NaiveDate,
}

async fn users(
    admin: AdminUser,
    State(state): State<AppState>,
    Query(range): Query<Range>,
) -> Result<axum::Json<Vec<admin::UserRow>>, ApiError> {
    let rows = admin::users(&state.pool, admin.id, range.from, range.to).await?;
    Ok(axum::Json(rows))
}

async fn user(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<axum::Json<admin::UserPage>, ApiError> {
    let page = admin::user_page(&state.pool, admin.id, id, Utc::now()).await?;
    Ok(axum::Json(page))
}

/// The field must be there, and `null` is a value: it clears the limit.
fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<i64>, D::Error> {
    Option::<i64>::deserialize(deserializer)
}

#[derive(Deserialize)]
struct OwnLimit {
    #[serde(deserialize_with = "present")]
    micros: Option<i64>,
}

async fn set_limit(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(form): Json<OwnLimit>,
) -> Result<axum::Json<Value>, ApiError> {
    admin::set_limit(&state.pool, admin.id, id, form.micros).await?;
    Ok(axum::Json(json!({})))
}

#[derive(Deserialize)]
struct NewTopup {
    micros: i64,
    #[serde(default)]
    last_day: Option<NaiveDate>,
    #[serde(default)]
    note: String,
}

async fn add_topup(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(form): Json<NewTopup>,
) -> Result<axum::Json<Value>, ApiError> {
    let (micros, last_day, now) = (form.micros, form.last_day, Utc::now());
    admin::add_topup(&state.pool, admin.id, id, micros, last_day, &form.note, now).await?;
    Ok(axum::Json(json!({})))
}

async fn remove_topup(
    admin: AdminUser,
    State(state): State<AppState>,
    Path((id, topup_id)): Path<(Uuid, Uuid)>,
) -> Result<axum::Json<Value>, ApiError> {
    admin::remove_topup(&state.pool, admin.id, id, topup_id, Utc::now()).await?;
    Ok(axum::Json(json!({})))
}

async fn suspend(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<axum::Json<Value>, ApiError> {
    admin::set_suspended(&state.pool, admin.id, id, true).await?;
    Ok(axum::Json(json!({})))
}

async fn reactivate(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<axum::Json<Value>, ApiError> {
    admin::set_suspended(&state.pool, admin.id, id, false).await?;
    Ok(axum::Json(json!({})))
}

async fn reset_link(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<axum::Json<Value>, ApiError> {
    let token = admin::reset_link(&state.pool, admin.id, id).await?;
    Ok(axum::Json(json!({ "token": token })))
}

#[derive(Deserialize)]
struct DefaultLimit {
    micros: i64,
}

async fn default_limit(
    admin: AdminUser,
    State(state): State<AppState>,
) -> Result<axum::Json<Value>, ApiError> {
    let micros = admin::default_limit(&state.pool, admin.id).await?;
    Ok(axum::Json(json!({ "micros": micros })))
}

async fn set_default_limit(
    admin: AdminUser,
    State(state): State<AppState>,
    Json(form): Json<DefaultLimit>,
) -> Result<axum::Json<Value>, ApiError> {
    admin::set_default_limit(&state.pool, admin.id, form.micros).await?;
    Ok(axum::Json(json!({})))
}

async fn prompt(
    admin: AdminUser,
    State(state): State<AppState>,
) -> Result<impl IntoResponse, ApiError> {
    let text = admin::prompt(&state.pool, admin.id).await?;
    Ok(([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], text))
}

async fn upload_prompt(
    admin: AdminUser,
    State(state): State<AppState>,
    body: Result<Bytes, BytesRejection>,
) -> Result<axum::Json<Value>, ApiError> {
    let file = body.map_err(|_| core::Error::Invalid)?;
    admin::upload_prompt(&state.pool, admin.id, &file).await?;
    Ok(axum::Json(json!({})))
}

#[derive(Deserialize)]
struct Instructions {
    instructions: String,
}

async fn all_language_instructions(
    admin: AdminUser,
    State(state): State<AppState>,
) -> Result<axum::Json<Vec<prompts::Instructions>>, ApiError> {
    let all = admin::all_language_instructions(&state.pool, admin.id).await?;
    Ok(axum::Json(all))
}

async fn language_instructions(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(code): Path<String>,
) -> Result<axum::Json<Value>, ApiError> {
    let text = admin::language_instructions(&state.pool, admin.id, &code).await?;
    Ok(axum::Json(json!({ "instructions": text })))
}

async fn set_language_instructions(
    admin: AdminUser,
    State(state): State<AppState>,
    Path(code): Path<String>,
    Json(form): Json<Instructions>,
) -> Result<axum::Json<Value>, ApiError> {
    admin::set_language_instructions(&state.pool, admin.id, &code, &form.instructions).await?;
    Ok(axum::Json(json!({})))
}

async fn messages(
    admin: AdminUser,
    State(state): State<AppState>,
) -> Result<axum::Json<Vec<feedback::Message>>, ApiError> {
    let list = feedback::list(&state.pool, admin.id).await?;
    Ok(axum::Json(list))
}

#[derive(Deserialize)]
struct NewMessage {
    message: String,
}

async fn send_feedback(
    user: AuthUser,
    State(state): State<AppState>,
    Json(form): Json<NewMessage>,
) -> Result<axum::Json<Value>, ApiError> {
    feedback::send(&state.pool, user.id, &form.message).await?;
    Ok(axum::Json(json!({})))
}
