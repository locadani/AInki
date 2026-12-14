use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

use crate::core::Error;

/// A `core::Error` as an HTTP answer: `{"error": code, ...extra}`.
#[derive(Debug)]
pub struct ApiError(Error);

impl From<Error> for ApiError {
    fn from(error: Error) -> Self {
        ApiError(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = match &self.0 {
            Error::WrongLogin => (StatusCode::UNAUTHORIZED, "wrong_login"),
            Error::NotLoggedIn => (StatusCode::UNAUTHORIZED, "not_logged_in"),
            Error::Suspended => (StatusCode::FORBIDDEN, "suspended"),
            Error::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            Error::UsernameTaken => (StatusCode::CONFLICT, "username_taken"),
            Error::DeckNameTaken => (StatusCode::CONFLICT, "deck_name_taken"),
            Error::Stale => (StatusCode::CONFLICT, "stale"),
            Error::EmptyFields => (StatusCode::BAD_REQUEST, "empty_fields"),
            Error::PasswordTooShort => (StatusCode::BAD_REQUEST, "password_too_short"),
            Error::WrongCurrentPassword => (StatusCode::BAD_REQUEST, "wrong_current_password"),
            Error::BadPromptFile => (StatusCode::BAD_REQUEST, "bad_prompt_file"),
            Error::NothingHeard => (StatusCode::BAD_REQUEST, "nothing_heard"),
            Error::Invalid => (StatusCode::BAD_REQUEST, "failed"),
            Error::DeadLink => (StatusCode::GONE, "dead_link"),
            Error::WordProblem { .. } => (StatusCode::UNPROCESSABLE_ENTITY, "word_problem"),
            Error::AiSilent => (StatusCode::BAD_GATEWAY, "ai_silent"),
            Error::Db(_) | Error::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "failed"),
        };
        // The technical text goes to the log, never to the browser.
        if matches!(self.0, Error::Db(_) | Error::Internal(_)) {
            tracing::error!("{}", self.0);
        }
        let mut body = json!({ "error": code });
        if let Error::WordProblem { heard } = self.0 {
            body["heard"] = heard.into();
        }
        (status, Json(body)).into_response()
    }
}
