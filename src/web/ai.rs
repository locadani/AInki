//! Cards written by the AI. Nothing here saves a card.

use axum::{
    Router,
    extract::{DefaultBodyLimit, State},
    routing::post,
};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    error::ApiError,
    extract::{Json, Multipart, Path},
    session::AuthUser,
};
use crate::{
    AppState,
    core::{self, cards_ai, notes},
};

/// The largest upload of a recording. The app records at most 60 seconds.
const MAX_AUDIO_BYTES: usize = 2 * 1024 * 1024;

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/decks/{id}/ai/voice",
            post(voice).layer(DefaultBodyLimit::max(MAX_AUDIO_BYTES)),
        )
        .route("/decks/{id}/ai/card", post(card))
        .route("/decks/{id}/ai/regenerate", post(regenerate))
}

/// Writes down the recording in the field `audio`, which stays in memory.
async fn voice(
    user: AuthUser,
    State(state): State<AppState>,
    Path(deck_id): Path<Uuid>,
    Multipart(mut form): Multipart,
) -> Result<axum::Json<Value>, ApiError> {
    while let Some(field) = form.next().await? {
        if field.name() != Some("audio") {
            continue;
        }
        let mime = field.content_type().unwrap_or_default().to_string();
        let audio = field.bytes().await?;
        let heard =
            cards_ai::transcribe(&state.pool, &state.ai, user.id, deck_id, audio, &mime).await?;
        return Ok(axum::Json(json!({ "heard": heard })));
    }
    Err(core::Error::Invalid.into())
}

/// What the two fields of the add screen hold.
#[derive(Deserialize)]
struct Given {
    #[serde(default)]
    word: String,
    #[serde(default)]
    sentence: String,
}

async fn card(
    user: AuthUser,
    State(state): State<AppState>,
    Path(deck_id): Path<Uuid>,
    Json(given): Json<Given>,
) -> Result<axum::Json<cards_ai::Draft>, ApiError> {
    let draft = cards_ai::draft(
        &state.pool,
        &state.ai,
        user.id,
        deck_id,
        &given.word,
        &given.sentence,
    )
    .await?;
    Ok(axum::Json(draft))
}

#[derive(Deserialize)]
struct Regenerate {
    #[serde(flatten)]
    card: notes::Fields,
    /// What was asked before in the same chat.
    #[serde(default)]
    earlier: Vec<String>,
    #[serde(default)]
    hints: String,
}

async fn regenerate(
    user: AuthUser,
    State(state): State<AppState>,
    Path(deck_id): Path<Uuid>,
    Json(form): Json<Regenerate>,
) -> Result<axum::Json<cards_ai::Draft>, ApiError> {
    let draft = cards_ai::regenerate(
        &state.pool,
        &state.ai,
        user.id,
        deck_id,
        &form.card,
        &form.earlier,
        &form.hints,
    )
    .await?;
    Ok(axum::Json(draft))
}
