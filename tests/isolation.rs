//! No user may read or change another's data.

mod common;

use anki::core::links::{self, LinkKind};
use axum::http::{Method, StatusCode};
use common::{Client, PASSWORD, logged_in, user};
use serde_json::{Value, json};
use sqlx::PgPool;

/// Calls that name something of user A's. Every route with an id in it adds a
/// row here; user B makes the call and must get "not found".
fn calls_naming_another_users_things(
    deck: &str,
    note: &str,
    card: &str,
    own_deck: &str,
) -> Vec<(Method, String, Option<Value>)> {
    let path = format!("/api/decks/{deck}");
    let settings = format!("{path}/settings");
    let new_settings = json!({
        "new_per_day": 1, "reviews_per_day": 1, "retention_percent": 70, "learning_steps": [1],
        "relearning_step": 1, "max_interval_years": 1, "level": "A1", "focus": "bea",
        "detail": "short", "ai_note": "bea",
    });
    let notes = format!("{path}/notes");
    let one_note = format!("/api/notes/{note}");
    let fields = json!({"word": "bea", "translation": "bea", "explanation": "bea"});
    let mut new_note = fields.clone();
    new_note["id"] = json!("6b1f0f7e-6f55-4a3e-9d0c-3f2a3f1c9b11");
    // A's note id, sent into B's own deck.
    let mut taken_note = fields.clone();
    taken_note["id"] = json!(note);
    vec![
        (
            Method::POST,
            format!("{path}/ai/card"),
            Some(json!({"word": "bea", "sentence": ""})),
        ),
        // Sent as a recording: see `call`.
        (Method::POST, format!("{path}/ai/voice"), None),
        (
            Method::POST,
            format!("{path}/ai/regenerate"),
            Some(json!({
                "word": "bea", "translation": "bea", "explanation": "bea", "hints": "bea",
            })),
        ),
        (Method::GET, format!("{path}/study"), None),
        (Method::GET, format!("{path}/export"), None),
        (
            Method::POST,
            format!("/api/cards/{card}/review"),
            Some(json!({"rating": 3, "seen": null})),
        ),
        (Method::GET, notes.clone(), None),
        (Method::GET, format!("{notes}?q=ev"), None),
        (Method::POST, notes, Some(new_note)),
        (
            Method::POST,
            format!("/api/decks/{own_deck}/notes"),
            Some(taken_note),
        ),
        (Method::GET, one_note.clone(), None),
        (Method::PUT, one_note.clone(), Some(fields)),
        (Method::DELETE, one_note, None),
        (Method::GET, path.clone(), None),
        (Method::PATCH, path.clone(), Some(json!({"name": "Mine"}))),
        (Method::DELETE, path, None),
        (Method::GET, settings.clone(), None),
        (Method::PUT, settings, Some(new_settings)),
        (
            Method::POST,
            "/api/decks".to_string(),
            Some(json!({"name": "Inside", "parent_id": deck})),
        ),
    ]
}

async fn call(
    client: &mut Client,
    method: &Method,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    if path.ends_with("/ai/voice") {
        return client.post_audio(path, "audio/webm", "sound").await;
    }
    let body_or_empty = body.unwrap_or_else(|| json!({}));
    match *method {
        Method::GET => client.get(path).await,
        Method::POST => client.post(path, body_or_empty).await,
        Method::PUT => client.put(path, body_or_empty).await,
        Method::PATCH => client.patch(path, body_or_empty).await,
        Method::DELETE => client.delete(path, body_or_empty).await,
        _ => panic!("no helper for {method}"),
    }
}

async fn answers(client: &mut Client, paths: &[String]) -> Vec<(StatusCode, Value)> {
    let mut answers = Vec::new();
    for path in paths {
        answers.push(client.get(path).await);
    }
    answers
}

#[sqlx::test]
async fn another_users_things_are_not_found(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let (mut b, b_id) = user(&pool, "bea").await;

    let body = json!({"name": "Turkish", "learning": "tr", "starting": "it"});
    let (status, made) = a.post("/api/decks", body).await;
    assert_eq!(status, 200, "{made}");
    let deck = made["id"].as_str().unwrap();
    let note = "0d9c6f0a-58a4-4d55-8f3f-6c2a1b7e4a20";
    let body = json!({"id": note, "word": "ev", "translation": "casa", "explanation": ""});
    let notes = format!("/api/decks/{deck}/notes");
    assert_eq!(a.post(&notes, body).await.0, 200);
    let study = format!("/api/decks/{deck}/study");
    let card = a.get(&study).await.1["card"]["card_id"].clone();
    let card = card.as_str().unwrap();
    let body = json!({"name": "Hers", "learning": "tr", "starting": "it"});
    let (status, made) = b.post("/api/decks", body).await;
    assert_eq!(status, 200, "{made}");
    let own_deck = made["id"].as_str().unwrap();

    let read = [
        "/api/decks".to_string(),
        format!("/api/decks/{deck}"),
        format!("/api/decks/{deck}/settings"),
        study,
        notes,
        format!("/api/notes/{note}"),
    ];
    let mine = [
        "/api/decks".to_string(),
        format!("/api/decks/{own_deck}/notes"),
    ];
    let before = answers(&mut a, &read).await;
    let b_before = answers(&mut b, &mine).await;

    // B really is logged in, as B: a "not found" below means something.
    assert_eq!(b.get("/api/me").await.1["id"], json!(b_id));

    for (method, path, body) in calls_naming_another_users_things(deck, note, card, own_deck) {
        let answer = call(&mut b, &method, &path, body).await;
        let not_found = (StatusCode::NOT_FOUND, json!({"error": "not_found"}));
        assert_eq!(answer, not_found, "{method} {path}");
    }

    assert_eq!(answers(&mut a, &read).await, before);
    assert_eq!(answers(&mut b, &mine).await, b_before);
}

#[sqlx::test]
async fn a_session_reaches_only_its_own_account(pool: PgPool) {
    let (mut a, a_id) = user(&pool, "anna").await;
    let (mut b, b_id) = user(&pool, "bea").await;
    let a_before = a.get("/api/me").await;
    assert_eq!(a_before.1["id"], json!(a_id));

    let body = json!({"app_language": "tr", "day_start_hour": 9, "time_zone": "Europe/Berlin"});
    assert_eq!(b.patch("/api/me", body).await.0, 200);

    let (_, b_now) = b.get("/api/me").await;
    assert_eq!(b_now["id"], json!(b_id));
    assert_eq!(b_now["username"], "bea");
    assert_eq!(b_now["app_language"], "tr");
    assert_eq!(a.get("/api/me").await, a_before);
}

#[sqlx::test]
async fn new_passwords_and_logouts_leave_other_users_alone(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let (mut b, b_id) = user(&pool, "bea").await;

    let body = json!({"current": PASSWORD, "new": "bea-password"});
    assert_eq!(b.post("/api/me/password", body).await.0, 200);
    assert_eq!(a.get("/api/me").await.0, 200);
    logged_in(&pool, "anna").await;

    let token = links::create(&pool, LinkKind::Reset, Some(b_id), 1)
        .await
        .unwrap();
    let path = format!("/api/links/{token}/reset");
    let body = json!({"password": "bea-password-2"});
    assert_eq!(Client::new(pool.clone()).post(&path, body).await.0, 200);
    assert_eq!(a.get("/api/me").await.0, 200);
    logged_in(&pool, "anna").await;

    assert_eq!(b.post("/api/logout", json!({})).await.0, 200);
    assert_eq!(a.get("/api/me").await.0, 200);
}

/// Every admin route, with a body that would be accepted from the admin.
fn admin_routes(someone: &str) -> Vec<(Method, String, Option<Value>)> {
    let user = format!("/api/admin/users/{someone}");
    vec![
        (
            Method::POST,
            "/api/admin/invites".into(),
            Some(json!({"name": "Anna", "days": 1})),
        ),
        (
            Method::POST,
            format!("/api/admin/invites/{}/new-link", "0".repeat(64)),
            None,
        ),
        (
            Method::DELETE,
            format!("/api/admin/invites/{}", "0".repeat(64)),
            None,
        ),
        (
            Method::GET,
            "/api/admin/users?from=2026-03-01&to=2026-03-02".into(),
            None,
        ),
        (Method::GET, user.clone(), None),
        (
            Method::PUT,
            format!("{user}/limit"),
            Some(json!({"micros": 1})),
        ),
        (Method::POST, format!("{user}/suspend"), None),
        (Method::POST, format!("{user}/reactivate"), None),
        (Method::POST, format!("{user}/reset-link"), None),
        (Method::GET, "/api/admin/default-limit".into(), None),
        (
            Method::PUT,
            "/api/admin/default-limit".into(),
            Some(json!({"micros": 1})),
        ),
        (Method::GET, "/api/admin/prompt".into(), None),
        (
            Method::PUT,
            "/api/admin/prompt".into(),
            Some(json!({"prompt": "x"})),
        ),
        (
            Method::GET,
            "/api/admin/languages/tr/instructions".into(),
            None,
        ),
        (
            Method::PUT,
            "/api/admin/languages/tr/instructions".into(),
            Some(json!({"instructions": "x"})),
        ),
        (Method::GET, "/api/admin/language-instructions".into(), None),
        (Method::GET, "/api/admin/feedback".into(), None),
    ]
}

#[sqlx::test]
async fn admin_routes_are_not_there_for_users_and_closed_when_logged_out(pool: PgPool) {
    let (mut a, a_id) = user(&pool, "anna").await;
    let (mut boss, _) = common::admin(&pool).await;
    let mut nobody = Client::new(pool.clone());
    let routes = admin_routes(&a_id.to_string());
    let before = answers(&mut boss, &["/api/admin/default-limit".to_string()]).await;
    let page = format!("/api/admin/users/{a_id}");
    // Anna's own requests move `last_seen_at`; nothing else may change.
    let page_of = async |boss: &mut Client| {
        let mut page_now = boss.get(&page).await;
        page_now.1["last_seen_at"] = Value::Null;
        page_now
    };
    let page_before = page_of(&mut boss).await;

    for (method, path, body) in &routes {
        let answer = call(&mut a, method, path, body.clone()).await;
        let not_found = (StatusCode::NOT_FOUND, json!({"error": "not_found"}));
        assert_eq!(answer, not_found, "{method} {path}");
        let answer = call(&mut nobody, method, path, body.clone()).await;
        let logged_out = (StatusCode::UNAUTHORIZED, json!({"error": "not_logged_in"}));
        assert_eq!(answer, logged_out, "{method} {path}");
    }
    // Nothing changed.
    assert_eq!(
        answers(&mut boss, &["/api/admin/default-limit".to_string()]).await,
        before
    );
    assert_eq!(page_of(&mut boss).await, page_before);
    assert_eq!(a.get("/api/me").await.0, 200);

    let body = json!({"message": "hi"});
    assert_eq!(nobody.post("/api/feedback", body).await.0, 401);
    let count: i64 = sqlx::query_scalar("select count(*) from feedback")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}
