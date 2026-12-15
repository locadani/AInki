//! Decks, their settings, and the languages a deck can use.

use axum::{Router, extract::State, routing::get};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    error::ApiError,
    extract::{Json, Path},
    session::AuthUser,
};
use crate::{
    AppState,
    core::{decks, languages, study},
};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/languages", get(all_languages))
        .route("/decks", get(list).post(create))
        .route("/decks/{id}", get(deck).patch(rename).delete(delete))
        .route("/decks/{id}/settings", get(settings).put(save_settings))
}

async fn all_languages(
    _: AuthUser,
    State(state): State<AppState>,
) -> Result<axum::Json<Vec<languages::Language>>, ApiError> {
    Ok(axum::Json(languages::list(&state.pool).await?))
}

/// A deck in the list, with what it has to study today.
#[derive(Serialize)]
struct DeckRow {
    #[serde(flatten)]
    deck: decks::Deck,
    counts: study::Counts,
}

async fn list(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<axum::Json<Vec<DeckRow>>, ApiError> {
    let decks = decks::list(&state.pool, user.id).await?;
    let counts = study::counts(&state.pool, user.id, Utc::now()).await?;
    let rows = decks.into_iter().map(|deck| DeckRow {
        // A deck made just now has nothing in it yet.
        counts: counts.get(&deck.id).copied().unwrap_or_default(),
        deck,
    });
    Ok(axum::Json(rows.collect()))
}

async fn create(
    user: AuthUser,
    State(state): State<AppState>,
    Json(new): Json<decks::NewDeck>,
) -> Result<axum::Json<Value>, ApiError> {
    let id = decks::create(&state.pool, user.id, new).await?;
    Ok(axum::Json(json!({ "id": id })))
}

/// One deck, with the codes of the languages it uses.
#[derive(Serialize)]
struct DeckPage {
    #[serde(flatten)]
    deck: decks::Deck,
    learning: String,
    starting: String,
}

async fn deck(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<axum::Json<DeckPage>, ApiError> {
    let deck = decks::owned(&state.pool, user.id, id).await?;
    let (learning, starting) = decks::languages_of(&state.pool, user.id, id).await?;
    Ok(axum::Json(DeckPage {
        deck,
        learning: learning.code,
        starting: starting.code,
    }))
}

#[derive(Deserialize)]
struct Rename {
    name: String,
}

async fn rename(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(form): Json<Rename>,
) -> Result<axum::Json<Value>, ApiError> {
    decks::rename(&state.pool, user.id, id, &form.name).await?;
    Ok(axum::Json(json!({})))
}

async fn delete(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<axum::Json<Value>, ApiError> {
    decks::delete(&state.pool, user.id, id).await?;
    Ok(axum::Json(json!({})))
}

async fn settings(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<axum::Json<decks::Settings>, ApiError> {
    Ok(axum::Json(decks::settings(&state.pool, user.id, id).await?))
}

async fn save_settings(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(settings): Json<decks::Settings>,
) -> Result<axum::Json<Value>, ApiError> {
    decks::save_settings(&state.pool, user.id, id, settings).await?;
    Ok(axum::Json(json!({})))
}
