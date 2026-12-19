//! Top-ups: how long one lasts and what became of it.

mod common;

use anki::core::credits::{self, State, Topup};
use chrono::{DateTime, Utc};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

fn utc(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

async fn only(pool: &PgPool, user: Uuid, now: &str) -> Topup {
    let mut list = credits::list(pool, user, utc(now)).await.unwrap();
    assert_eq!(list.len(), 1);
    list.remove(0)
}

#[sqlx::test]
async fn a_top_up_lasts_to_the_end_of_its_day_where_the_user_is(pool: PgPool) {
    let (_, user) = common::user(&pool, "anna").await;
    sqlx::query("update users set time_zone = 'Pacific/Auckland' where id = $1")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    let last_day = "2026-04-01".parse().unwrap();
    let given = utc("2026-03-01T00:00:00Z");
    credits::add(&pool, user, 500, Some(last_day), "", given)
        .await
        .unwrap();
    // April 2nd begins in Auckland, 13 hours ahead, at 11:00 UTC on the 1st.
    let before = only(&pool, user, "2026-04-01T10:59:59Z").await;
    let after = only(&pool, user, "2026-04-01T11:00:00Z").await;
    assert_eq!(before.state, State::Active);
    assert_eq!((after.state, after.left_micros), (State::Expired, 500));
}

#[sqlx::test]
async fn a_removed_top_up_stays_listed_with_what_was_left(pool: PgPool) {
    let (_, user) = common::user(&pool, "anna").await;
    let now = utc("2026-12-19T12:00:00Z");
    let id = credits::add(&pool, user, 500, None, "PayPal", now)
        .await
        .unwrap();
    credits::remove(&pool, user, id, now).await.unwrap();
    let gone = only(&pool, user, "2026-12-20T00:00:00Z").await;
    assert_eq!(
        (gone.state, gone.left_micros, &*gone.note),
        (State::Removed, 500, "PayPal")
    );
}

#[sqlx::test]
async fn a_user_reads_their_own_allowance(pool: PgPool) {
    let (mut anna, id) = common::user(&pool, "anna").await;
    let last_day = "2099-01-31".parse().unwrap();
    credits::add(&pool, id, 2_600_000, None, "secret", Utc::now())
        .await
        .unwrap();
    credits::add(&pool, id, 2_000_000, Some(last_day), "secret", Utc::now())
        .await
        .unwrap();
    let (status, body) = anna.get("/api/me/allowance").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body,
        json!({
            "month_limit": 1_000_000, "left_month": 1_000_000,
            "day_limit": 50_000, "left_today": 50_000,
            "credits": 4_600_000,
            "topups": [
                {"left_micros": 2_000_000, "last_day": "2099-01-31"},
                {"left_micros": 2_600_000, "last_day": null},
            ],
        })
    );
}
