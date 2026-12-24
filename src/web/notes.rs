//! The notes of a deck: writing, finding, changing and deleting them.

use axum::{Router, extract::State, routing::get};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    error::ApiError,
    extract::{Json, Path, Query},
    session::AuthUser,
};
use crate::{AppState, core::notes};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/decks/{id}/notes", get(search).post(create))
        .route("/decks/{id}/notes/same", get(same))
        .route("/notes/{id}", get(note).put(update).delete(delete))
}

#[derive(Deserialize)]
struct Search {
    #[serde(default)]
    q: String,
}

async fn search(
    user: AuthUser,
    State(state): State<AppState>,
    Path(deck_id): Path<Uuid>,
    Query(search): Query<Search>,
) -> Result<axum::Json<Vec<notes::NoteRow>>, ApiError> {
    let found = notes::search(&state.pool, user.id, deck_id, &search.q).await?;
    Ok(axum::Json(found))
}

#[derive(Deserialize)]
struct Same {
    word: String,
}

async fn same(
    user: AuthUser,
    State(state): State<AppState>,
    Path(deck_id): Path<Uuid>,
    Query(same): Query<Same>,
) -> Result<axum::Json<Vec<notes::Note>>, ApiError> {
    let found = notes::same_word(&state.pool, user.id, deck_id, &same.word).await?;
    Ok(axum::Json(found))
}

#[derive(Deserialize)]
struct NewNote {
    id: Uuid,
    #[serde(flatten)]
    fields: notes::Fields,
}

async fn create(
    user: AuthUser,
    State(state): State<AppState>,
    Path(deck_id): Path<Uuid>,
    Json(new): Json<NewNote>,
) -> Result<axum::Json<Value>, ApiError> {
    notes::create(&state.pool, user.id, deck_id, new.id, &new.fields).await?;
    Ok(axum::Json(json!({})))
}

async fn note(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<axum::Json<notes::Note>, ApiError> {
    Ok(axum::Json(notes::get(&state.pool, user.id, id).await?))
}

async fn update(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(fields): Json<notes::Fields>,
) -> Result<axum::Json<Value>, ApiError> {
    notes::update(&state.pool, user.id, id, &fields).await?;
    Ok(axum::Json(json!({})))
}

async fn delete(
    user: AuthUser,
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<axum::Json<Value>, ApiError> {
    notes::delete(&state.pool, user.id, id).await?;
    Ok(axum::Json(json!({})))
}
