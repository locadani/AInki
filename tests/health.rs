mod common;

use anki::{core::Error, web::error::ApiError};
use axum::{body::to_bytes, http::StatusCode, response::IntoResponse};
use serde_json::{Value, json};
use sqlx::PgPool;

fn response_of(error: ApiError) -> (StatusCode, Value) {
    let response = error.into_response();
    let status = response.status();
    let bytes = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(to_bytes(response.into_body(), usize::MAX))
        .unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

fn body_of(error: ApiError) -> Value {
    response_of(error).1
}

#[sqlx::test]
async fn health_answers(pool: PgPool) {
    let (status, body) = common::Client::new(pool).get("/api/health").await;
    assert_eq!(status, 200);
    assert_eq!(body, json!({}));
}

#[sqlx::test]
async fn unknown_api_paths_answer_not_found(pool: PgPool) {
    let mut client = common::Client::new(pool);
    for path in ["/api/nothing", "/api/nothing/deeper", "/api", "/api/"] {
        let (status, body) = client.get(path).await;
        assert_eq!(status, 404, "{path}");
        assert_eq!(body, json!({"error": "not_found"}), "{path}");
    }
}

#[test]
fn database_errors_show_no_technical_text() {
    let body = body_of(ApiError::from(Error::Db(sqlx::Error::PoolTimedOut)));
    assert_eq!(body, json!({"error": "failed"}));
}

#[test]
fn every_error_has_its_status_and_code() {
    let cases = [
        (Error::WrongLogin, 401, "wrong_login"),
        (Error::NotLoggedIn, 401, "not_logged_in"),
        (Error::Suspended, 403, "suspended"),
        (Error::NotFound, 404, "not_found"),
        (Error::UsernameTaken, 409, "username_taken"),
        (Error::DeckNameTaken, 409, "deck_name_taken"),
        (Error::Stale, 409, "stale"),
        (Error::EmptyFields, 400, "empty_fields"),
        (Error::PasswordTooShort, 400, "password_too_short"),
        (Error::WrongCurrentPassword, 400, "wrong_current_password"),
        (Error::BadPromptFile, 400, "bad_prompt_file"),
        (Error::NothingHeard, 400, "nothing_heard"),
        (Error::Invalid, 400, "failed"),
        (Error::DeadLink, 410, "dead_link"),
        (Error::AiSilent, 502, "ai_silent"),
        (Error::Db(sqlx::Error::PoolTimedOut), 500, "failed"),
        (Error::Internal("secret detail".to_string()), 500, "failed"),
    ];
    for (error, status, code) in cases {
        let (actual_status, body) = response_of(ApiError::from(error));
        assert_eq!(actual_status, status, "{code}");
        assert_eq!(body, json!({"error": code}), "{code}");
    }
}

#[test]
fn word_problem_says_what_was_heard() {
    let error = Error::WordProblem {
        heard: "gelmek".to_string(),
    };
    let (status, body) = response_of(ApiError::from(error));
    assert_eq!(status, 422);
    assert_eq!(body, json!({"error": "word_problem", "heard": "gelmek"}));
}
