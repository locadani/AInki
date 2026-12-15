//! The download of a deck as an Anki file.

use axum::{
    Router,
    extract::State,
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
    routing::get,
};
use uuid::Uuid;

use super::{error::ApiError, extract::Path, session::AuthUser};
use crate::{AppState, core::export};

pub(super) fn router() -> Router<AppState> {
    Router::new().route("/decks/{id}/export", get(download))
}

async fn download(
    user: AuthUser,
    State(state): State<AppState>,
    Path(deck_id): Path<Uuid>,
) -> Result<Response, ApiError> {
    let (name, bytes) = export::apkg(&state.pool, user.id, deck_id).await?;
    let disposition = format!("attachment; filename*=UTF-8''{}", percent_encoded(&name));
    // The encoding leaves only characters a header may hold.
    let disposition =
        HeaderValue::from_str(&disposition).unwrap_or(HeaderValue::from_static("attachment"));
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/octet-stream"),
            ),
            (header::CONTENT_DISPOSITION, disposition),
            // A deck's cards are private.
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        bytes,
    )
        .into_response())
}

/// The name as RFC 8187 writes it: every byte but a letter, digit, dot, dash or
/// underscore as `%XX`.
fn percent_encoded(name: &str) -> String {
    let mut out = String::new();
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
