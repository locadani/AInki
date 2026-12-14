//! No user may read or change another's data.

mod common;

use anki::core::links::{self, LinkKind};
use axum::http::{Method, StatusCode};
use common::{Client, PASSWORD, logged_in, user};
use serde_json::{Value, json};
use sqlx::PgPool;

/// Calls that name something of user A's. Every route with an id in it adds a
/// row here; user B makes the call and must get "not found".
fn calls_naming_another_users_things(deck: &str) -> Vec<(Method, String, Option<Value>)> {
    let path = format!("/api/decks/{deck}");
    let settings = format!("{path}/settings");
    let new_settings = json!({
        "new_per_day": 1, "reviews_per_day": 1, "retention_percent": 70, "learning_steps": [1],
        "relearning_step": 1, "max_interval_years": 1, "level": "A1", "focus": "bea",
        "detail": "short", "ai_note": "bea",
    });
    vec![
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

#[sqlx::test]
async fn another_users_things_are_not_found(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let (mut b, b_id) = user(&pool, "bea").await;

    let body = json!({"name": "Turkish", "learning": "tr", "starting": "it"});
    let (status, made) = a.post("/api/decks", body).await;
    assert_eq!(status, 200, "{made}");
    let deck = made["id"].as_str().unwrap();
    let read = [
        format!("/api/decks/{deck}"),
        format!("/api/decks/{deck}/settings"),
    ];
    let before = [
        a.get("/api/decks").await,
        a.get(&read[0]).await,
        a.get(&read[1]).await,
    ];

    // B really is logged in, as B: a "not found" below means something.
    assert_eq!(b.get("/api/me").await.1["id"], json!(b_id));

    for (method, path, body) in calls_naming_another_users_things(deck) {
        let answer = call(&mut b, &method, &path, body).await;
        let not_found = (StatusCode::NOT_FOUND, json!({"error": "not_found"}));
        assert_eq!(answer, not_found, "{method} {path}");
    }

    let after = [
        a.get("/api/decks").await,
        a.get(&read[0]).await,
        a.get(&read[1]).await,
    ];
    assert_eq!(after, before);
    assert_eq!(b.get("/api/decks").await, (StatusCode::OK, json!([])));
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
