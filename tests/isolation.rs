//! No user may read or change another's data.

mod common;

use anki::core::links::{self, LinkKind};
use axum::http::{Method, StatusCode};
use common::{Client, PASSWORD, logged_in, user};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Calls that name something of user A's. Every route with an id in it adds a
/// row here; user B makes the call and must get "not found".
fn calls_naming_another_users_things(_a: Uuid) -> Vec<(Method, String, Option<Value>)> {
    // No route has an id in it yet.
    Vec::new()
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
    let (_, a_id) = user(&pool, "anna").await;
    let (mut b, b_id) = user(&pool, "bea").await;

    // B really is logged in, as B: a "not found" below means something.
    assert_eq!(b.get("/api/me").await.1["id"], json!(b_id));

    for (method, path, body) in calls_naming_another_users_things(a_id) {
        let answer = call(&mut b, &method, &path, body).await;
        let not_found = (StatusCode::NOT_FOUND, json!({"error": "not_found"}));
        assert_eq!(answer, not_found, "{method} {path}");
    }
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
