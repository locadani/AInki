//! Studying: the next card of a deck, and rating it.

use axum::{
    Router,
    extract::State,
    routing::{get, post},
};
use chrono::{DateTime, Utc};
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
    core::{Error, scheduler::Rating, study, users},
};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/decks/{id}/study", get(next))
        .route("/cards/{id}/review", post(review))
}

/// The card to show, or none when there is nothing left, with the hour at which
/// the user's next day starts.
#[derive(Serialize)]
struct Study {
    card: Option<study::StudyCard>,
    day_start_hour: i16,
}

async fn next(
    user: AuthUser,
    State(state): State<AppState>,
    Path(deck_id): Path<Uuid>,
) -> Result<axum::Json<Study>, ApiError> {
    let card = study::next_card(&state.pool, user.id, deck_id, Utc::now()).await?;
    let day_start_hour = users::get(&state.pool, user.id).await?.day_start_hour;
    Ok(axum::Json(Study {
        card,
        day_start_hour,
    }))
}

#[derive(Deserialize)]
struct Review {
    /// 1 to 4: Again, Hard, Good, Easy.
    rating: i64,
    seen: Option<DateTime<Utc>>,
}

async fn review(
    user: AuthUser,
    State(state): State<AppState>,
    Path(card_id): Path<Uuid>,
    Json(review): Json<Review>,
) -> Result<axum::Json<Value>, ApiError> {
    let rating = match review.rating {
        1 => Rating::Again,
        2 => Rating::Hard,
        3 => Rating::Good,
        4 => Rating::Easy,
        _ => return Err(Error::Invalid.into()),
    };
    let now = Utc::now();
    study::rate(&state.pool, user.id, card_id, rating, review.seen, now).await?;
    Ok(axum::Json(json!({})))
}
