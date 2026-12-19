//! The admin's tools and the feedback box.

mod common;

use anki::core::{
    admin,
    links::{self, LinkKind},
};
use axum::http::StatusCode;
use chrono::{DateTime, NaiveDate, Utc};
use common::{Client, PASSWORD, admin as make_admin, logged_in, user};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn spend(pool: &PgPool, user_id: Uuid, at: &str, micros: i64) {
    sqlx::query(
        "insert into ai_costs (user_id, at, kind, provider, model, cost_micros)
         values ($1, $2::timestamptz, 'new_card', 'fake', 'fake', $3)",
    )
    .bind(user_id)
    .bind(at)
    .bind(micros)
    .execute(pool)
    .await
    .unwrap();
}

fn row<'a>(list: &'a Value, username: &str) -> &'a Value {
    list.as_array()
        .unwrap()
        .iter()
        .find(|row| row["username"] == username)
        .unwrap_or_else(|| panic!("{username} is not listed: {list}"))
}

#[sqlx::test]
async fn an_invite_lasts_the_days_asked_for(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    let (status, made) = boss
        .post("/api/admin/invites", json!({"name": "Anna", "days": 3}))
        .await;
    assert_eq!(status, 200, "{made}");
    let expires: DateTime<Utc> = made["expires_at"].as_str().unwrap().parse().unwrap();
    let days = (expires - Utc::now()).num_hours();
    assert!((71..=72).contains(&days), "{days} hours");

    let path = format!("/api/links/{}", made["token"].as_str().unwrap());
    assert_eq!(Client::new(pool.clone()).get(&path).await.0, 200);

    for days in [0, -1, 366, 100_000_000_000_i64] {
        let answer = boss
            .post("/api/admin/invites", json!({"name": "Anna", "days": days}))
            .await;
        assert_eq!(
            answer,
            (
                StatusCode::from_u16(400).unwrap(),
                json!({"error": "failed"})
            )
        );
    }
    for days in [1, 365] {
        assert_eq!(
            boss.post("/api/admin/invites", json!({"name": "Anna", "days": days}))
                .await
                .0,
            200
        );
    }
}

#[sqlx::test]
async fn an_invitation_needs_a_name(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    for name in ["", "   ", &"a".repeat(41)] {
        let body = json!({"name": name, "days": 1});
        assert_eq!(
            boss.post("/api/admin/invites", body).await.0,
            400,
            "{name:?}"
        );
    }
    let body = json!({"name": "ş".repeat(40), "days": 1});
    assert_eq!(boss.post("/api/admin/invites", body).await.0, 200);

    // No emojis, whichever kind. Accents and punctuation are fine.
    for name in ["Anna 😀", "Anna ❤️", "Anna ✨", "🇮🇹", "1️⃣"] {
        let body = json!({"name": name, "days": 1});
        assert_eq!(
            boss.post("/api/admin/invites", body).await.0,
            400,
            "{name:?}"
        );
    }
    let body = json!({"name": "Zoe\u{308} O’Neil-D'Àngelo Jr. (2)", "days": 1});
    assert_eq!(boss.post("/api/admin/invites", body).await.0, 200);
}

#[sqlx::test]
async fn an_invitation_carries_its_name(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    let body = json!({"name": "  Anna {date} ", "days": 1});
    let (_, made) = boss.post("/api/admin/invites", body).await;
    let list = boss.get("/api/admin/invites").await.1;
    assert_eq!(list[0]["name"], "Anna {date}");

    let path = format!("/api/links/{}", made["token"].as_str().unwrap());
    assert_eq!(
        Client::new(pool.clone()).get(&path).await.1,
        json!({"kind": "invite", "name": "Anna {date}"})
    );

    // A dead link tells nobody whom it was for.
    sqlx::query("update links set expires_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        Client::new(pool.clone()).get(&path).await.1,
        json!({"error": "dead_link"})
    );
}

#[sqlx::test]
async fn a_new_link_replaces_the_old_one_of_a_pending_invitation(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    let body = json!({"name": "Anna", "days": 3});
    let (_, made) = boss.post("/api/admin/invites", body).await;
    let id = made["id"].as_str().unwrap();
    assert_eq!(boss.get("/api/admin/invites").await.1[0]["id"], id);

    let (status, again) = boss
        .post(&format!("/api/admin/invites/{id}/new-link"), json!({}))
        .await;
    assert_eq!(status, 200, "{again}");
    assert_eq!(again["expires_at"], made["expires_at"]);
    let list = boss.get("/api/admin/invites").await.1;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["id"], again["id"]);
    assert_eq!(list[0]["name"], "Anna");

    let mut guest = Client::new(pool.clone());
    let old = format!("/api/links/{}", made["token"].as_str().unwrap());
    assert_eq!(guest.get(&old).await.1, json!({"error": "dead_link"}));
    let new = format!("/api/links/{}", again["token"].as_str().unwrap());
    assert_eq!(guest.get(&new).await.0, 200);

    // Not for an expired one, the replaced id, or nonsense.
    sqlx::query("update links set expires_at = now()")
        .execute(&pool)
        .await
        .unwrap();
    for id in [again["id"].as_str().unwrap(), id, "nothing"] {
        let path = format!("/api/admin/invites/{id}/new-link");
        assert_eq!(boss.post(&path, json!({})).await.0, 404, "{id}");
    }
}

#[sqlx::test]
async fn a_revoked_invitation_is_gone_and_an_accepted_one_stays(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    let body = json!({"name": "Anna", "days": 3});
    let (_, open) = boss.post("/api/admin/invites", body.clone()).await;
    let (_, old) = boss.post("/api/admin/invites", body.clone()).await;
    let (_, taken) = boss.post("/api/admin/invites", body).await;
    let account = links::NewAccount {
        username: "carla".to_string(),
        password: PASSWORD.to_string(),
        app_language: "en".to_string(),
        time_zone: "UTC".to_string(),
    };
    links::accept_invite(&pool, taken["token"].as_str().unwrap(), account)
        .await
        .unwrap();
    sqlx::query("update links set expires_at = now() where encode(token_hash, 'hex') = $1")
        .bind(old["id"].as_str().unwrap())
        .execute(&pool)
        .await
        .unwrap();

    let path = |made: &Value| format!("/api/admin/invites/{}", made["id"].as_str().unwrap());
    for made in [&open, &old] {
        assert_eq!(boss.delete(&path(made), json!({})).await.0, 200);
        assert_eq!(boss.delete(&path(made), json!({})).await.0, 404);
    }
    assert_eq!(boss.delete(&path(&taken), json!({})).await.0, 404);
    let list = boss.get("/api/admin/invites").await.1;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(list[0]["id"], taken["id"]);

    let link = format!("/api/links/{}", open["token"].as_str().unwrap());
    assert_eq!(
        Client::new(pool.clone()).get(&link).await.1,
        json!({"error": "dead_link"})
    );
}

#[sqlx::test]
async fn the_invitations_are_listed_by_status_and_extended(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    let (_, waiting) = boss
        .post("/api/admin/invites", json!({"name": "Anna", "days": 3}))
        .await;
    let (_, old) = boss
        .post("/api/admin/invites", json!({"name": "Anna", "days": 3}))
        .await;
    let (_, taken) = boss
        .post("/api/admin/invites", json!({"name": "Anna", "days": 3}))
        .await;

    let account = links::NewAccount {
        username: "carla".to_string(),
        password: PASSWORD.to_string(),
        app_language: "en".to_string(),
        time_zone: "UTC".to_string(),
    };
    links::accept_invite(&pool, taken["token"].as_str().unwrap(), account)
        .await
        .unwrap();

    let (status, list) = boss.get("/api/admin/invites").await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(list.as_array().unwrap().len(), 3);
    let id_of = |status: &str, list: &Value| {
        let found: Vec<&Value> = list
            .as_array()
            .unwrap()
            .iter()
            .filter(|one| one["status"] == status)
            .collect();
        found
            .first()
            .map(|one| one["id"].as_str().unwrap().to_string())
    };
    let accepted = boss.get("/api/admin/invites?status=accepted").await.1;
    assert_eq!(accepted.as_array().unwrap().len(), 1);
    assert_eq!(accepted[0]["accepted_by"], "carla");
    assert!(accepted[0]["used_at"].is_string());

    // Two are pending; one of them is made to have expired.
    let pending = boss.get("/api/admin/invites?status=pending").await.1;
    assert_eq!(pending.as_array().unwrap().len(), 2);
    let expired_id = pending[0]["id"].as_str().unwrap().to_string();
    let waiting_id = pending[1]["id"].as_str().unwrap().to_string();
    sqlx::query(
        "update links set expires_at = now() - interval '2 days' where token_hash = decode($1, 'hex')",
    )
    .bind(&expired_id)
    .execute(&pool)
    .await
    .unwrap();
    let list = boss.get("/api/admin/invites").await.1;
    assert_eq!(id_of("expired", &list), Some(expired_id.clone()));
    assert_eq!(id_of("pending", &list), Some(waiting_id.clone()));
    assert_eq!(
        boss.get("/api/admin/invites?status=expired")
            .await
            .1
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        boss.get("/api/admin/invites?status=other").await,
        (
            StatusCode::from_u16(400).unwrap(),
            json!({"error": "failed"})
        )
    );
    let _ = (waiting, old);

    // An expired invitation lives again for the days given, from now.
    let path = format!("/api/admin/invites/{expired_id}/extend");
    let (status, answer) = boss.post(&path, json!({"days": 5})).await;
    assert_eq!(status, 200, "{answer}");
    let expires: DateTime<Utc> = answer["expires_at"].as_str().unwrap().parse().unwrap();
    assert!((119..=120).contains(&(expires - Utc::now()).num_hours()));

    // One that still works gets the days added to its expiry.
    let path = format!("/api/admin/invites/{waiting_id}/extend");
    let (_, answer) = boss.post(&path, json!({"days": 2})).await;
    let expires: DateTime<Utc> = answer["expires_at"].as_str().unwrap().parse().unwrap();
    assert!((119..=120).contains(&(expires - Utc::now()).num_hours()));
    assert_eq!(
        boss.get("/api/admin/invites?status=expired").await.1,
        json!([])
    );

    // Not an accepted one, an unknown one, or a number of days out of range.
    let gone = (
        StatusCode::from_u16(404).unwrap(),
        json!({"error": "not_found"}),
    );
    let accepted_path = format!(
        "/api/admin/invites/{}/extend",
        accepted[0]["id"].as_str().unwrap()
    );
    assert_eq!(boss.post(&accepted_path, json!({"days": 1})).await, gone);
    for id in ["nothing", &"0".repeat(64)] {
        let path = format!("/api/admin/invites/{id}/extend");
        assert_eq!(boss.post(&path, json!({"days": 1})).await, gone);
    }
    for days in [0, 366] {
        let (status, _) = boss.post(&path, json!({"days": days})).await;
        assert_eq!(status, 400);
    }
}

#[sqlx::test]
async fn the_list_has_everyone_and_counts_both_end_days_in_utc(pool: PgPool) {
    let (mut boss, boss_id) = make_admin(&pool).await;
    let (_, anna) = user(&pool, "anna").await;
    let (_, bea) = user(&pool, "bea").await;
    let (_, _cy) = user(&pool, "cy").await;
    sqlx::query("update users set monthly_limit_micros = 5 where id = $1")
        .bind(bea)
        .execute(&pool)
        .await
        .unwrap();

    spend(&pool, anna, "2026-03-09 23:59:59.999+00", 1).await;
    spend(&pool, anna, "2026-03-10 00:00:00+00", 10).await;
    spend(&pool, anna, "2026-03-11 23:59:59.999+00", 100).await;
    spend(&pool, anna, "2026-03-12 00:00:00+00", 1000).await;
    // 00:30 on the 10th in UTC, though the 9th for a phone in Hawaii.
    spend(&pool, bea, "2026-03-10 00:30+00", 7).await;
    spend(&pool, boss_id, "2026-03-11 12:00+00", 70).await;

    let (status, list) = boss
        .get("/api/admin/users?from=2026-03-10&to=2026-03-11")
        .await;
    assert_eq!(status, 200, "{list}");
    assert_eq!(list.as_array().unwrap().len(), 4);
    assert_eq!(row(&list, "anna")["cost_micros"], 110);
    assert_eq!(row(&list, "bea")["cost_micros"], 7);
    assert_eq!(row(&list, "cy")["cost_micros"], 0);
    assert_eq!(row(&list, "admin")["cost_micros"], 70);
    assert_eq!(row(&list, "anna")["limit_micros"], 1_000_000);
    assert_eq!(row(&list, "bea")["limit_micros"], 5);
    assert_eq!(row(&list, "anna")["suspended"], false);
    assert_eq!(row(&list, "anna")["last_seen_at"], Value::Null);
    let keys: Vec<&str> = row(&list, "anna")
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "id",
            "username",
            "suspended",
            "last_seen_at",
            "cost_micros",
            "limit_micros"
        ]
    );

    // One day only.
    let (_, list) = boss
        .get("/api/admin/users?from=2026-03-10&to=2026-03-10")
        .await;
    assert_eq!(row(&list, "anna")["cost_micros"], 10);

    // A spending user who is suspended still shows.
    assert_eq!(
        boss.post(&format!("/api/admin/users/{anna}/suspend"), json!({}))
            .await
            .0,
        200
    );
    let (_, list) = boss
        .get("/api/admin/users?from=2026-03-10&to=2026-03-11")
        .await;
    assert_eq!(row(&list, "anna")["suspended"], true);
    assert_eq!(row(&list, "anna")["cost_micros"], 110);
}

#[sqlx::test]
async fn a_bad_range_is_refused(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    for query in [
        "",
        "?from=2026-03-10",
        "?from=2026-03-11&to=2026-03-10",
        "?from=yesterday&to=today",
        "?from=2026-02-30&to=2026-03-01",
    ] {
        let answer = boss.get(&format!("/api/admin/users{query}")).await;
        assert_eq!(answer.0, 400, "{query}: {}", answer.1);
        assert_eq!(answer.1, json!({"error": "failed"}));
    }
}

#[sqlx::test]
async fn the_user_page_counts_the_users_day_and_the_utc_month(pool: PgPool) {
    let (_, boss_id) = make_admin(&pool).await;
    let (_, auckland) = user(&pool, "anna").await;
    let (_, hawaii) = user(&pool, "bea").await;
    for (id, zone) in [(auckland, "Pacific/Auckland"), (hawaii, "Pacific/Honolulu")] {
        sqlx::query("update users set time_zone = $2, monthly_limit_micros = 40 where id = $1")
            .bind(id)
            .bind(zone)
            .execute(&pool)
            .await
            .unwrap();
    }
    // 2026-04-01 06:00 UTC: April 1st 19:00 in Auckland (UTC+13), March 31st
    // 20:00 in Honolulu (UTC-10). Their days began 03-31 11:00 and 10:00 UTC.
    let now: DateTime<Utc> = "2026-04-01T06:00:00Z".parse().unwrap();
    for id in [auckland, hawaii] {
        spend(&pool, id, "2026-03-31 10:30+00", 1000).await; // Honolulu's day only
        spend(&pool, id, "2026-03-31 20:00+00", 1).await;
        spend(&pool, id, "2026-03-31 23:00+00", 10).await;
        spend(&pool, id, "2026-04-01 05:00+00", 100).await; // also in April
    }

    let a = admin::user_page(&pool, boss_id, auckland, now)
        .await
        .unwrap();
    assert_eq!((a.today, a.month), (111, 100));
    let h = admin::user_page(&pool, boss_id, hawaii, now).await.unwrap();
    assert_eq!((h.today, h.month), (1111, 100));
    assert_eq!(a.username, "anna");
    assert_eq!(a.own_limit_micros, Some(40));
    assert_eq!(a.default_limit_micros, 1_000_000);
}

#[sqlx::test]
async fn the_user_page_over_http(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    let (_, anna) = user(&pool, "anna").await;
    let (status, page) = boss.get(&format!("/api/admin/users/{anna}")).await;
    assert_eq!(status, 200, "{page}");
    assert_eq!(
        page,
        json!({
            "username": "anna", "suspended": false, "last_seen_at": null,
            "own_limit_micros": null, "default_limit_micros": 1_000_000,
            "month": 0, "today": 0, "credits": 0, "topups": [],
        })
    );
    let unknown = format!("/api/admin/users/{}", Uuid::from_u128(0x5eed));
    assert_eq!(boss.get(&unknown).await.1, json!({"error": "not_found"}));
    assert_eq!(
        boss.get("/api/admin/users/nope").await.1,
        json!({"error": "failed"})
    );
}

#[sqlx::test]
async fn limits_are_set_cleared_and_never_negative(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    let (_, anna) = user(&pool, "anna").await;
    let own = format!("/api/admin/users/{anna}/limit");
    let page = format!("/api/admin/users/{anna}");

    assert_eq!(boss.put(&own, json!({"micros": 250})).await.0, 200);
    assert_eq!(boss.get(&page).await.1["own_limit_micros"], 250);
    assert_eq!(boss.put(&own, json!({"micros": 0})).await.0, 200);
    assert_eq!(boss.get(&page).await.1["own_limit_micros"], 0);
    assert_eq!(boss.put(&own, json!({"micros": null})).await.0, 200);
    assert_eq!(boss.get(&page).await.1["own_limit_micros"], Value::Null);

    assert_eq!(boss.put(&own, json!({"micros": 7})).await.0, 200);
    let failed = (
        StatusCode::from_u16(400).unwrap(),
        json!({"error": "failed"}),
    );
    assert_eq!(boss.put(&own, json!({"micros": -1})).await, failed);
    // A missing field must not clear the limit.
    assert_eq!(boss.put(&own, json!({})).await, failed);
    assert_eq!(boss.put(&own, json!({"micros": "1"})).await, failed);
    assert_eq!(boss.get(&page).await.1["own_limit_micros"], 7);
    let nobody = format!("/api/admin/users/{}/limit", Uuid::from_u128(0x5eed));
    assert_eq!(boss.put(&nobody, json!({"micros": 1})).await.0, 404);

    let default = "/api/admin/default-limit";
    assert_eq!(boss.get(default).await.1, json!({"micros": 1_000_000}));
    assert_eq!(boss.put(default, json!({"micros": 2_500_000})).await.0, 200);
    assert_eq!(boss.get(default).await.1, json!({"micros": 2_500_000}));
    assert_eq!(boss.put(default, json!({"micros": -5})).await, failed);
    assert_eq!(boss.put(default, json!({})).await, failed);
    assert_eq!(boss.put(default, json!({"micros": null})).await, failed);
    assert_eq!(boss.get(default).await.1, json!({"micros": 2_500_000}));
    assert_eq!(boss.get(&page).await.1["default_limit_micros"], 2_500_000);
}

#[sqlx::test]
async fn suspending_ends_sessions_and_keeps_everything_else(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    let (mut anna, anna_id) = user(&pool, "anna").await;
    let mut second_phone = logged_in(&pool, "anna").await;
    let made = anna
        .post(
            "/api/decks",
            json!({"name": "Turkish", "learning": "tr", "starting": "it"}),
        )
        .await
        .1;
    spend(&pool, anna_id, "2026-03-10 12:00+00", 33).await;

    let suspend = format!("/api/admin/users/{anna_id}/suspend");
    assert_eq!(boss.post(&suspend, json!({})).await.0, 200);
    assert_eq!(anna.get("/api/decks").await.0, 401);
    assert_eq!(second_phone.get("/api/me").await.0, 401);
    let sessions: i64 = sqlx::query_scalar("select count(*) from sessions where user_id = $1")
        .bind(anna_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(sessions, 0);
    let mut again = Client::new(pool.clone());
    let (status, body) = again.log_in("anna", PASSWORD).await;
    assert_eq!(
        (status, &body["error"]),
        (StatusCode::FORBIDDEN, &json!("suspended"))
    );

    // Decks and costs stay.
    let decks: i64 = sqlx::query_scalar("select count(*) from decks where user_id = $1")
        .bind(anna_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(decks, 1, "{made}");
    let (_, list) = boss
        .get("/api/admin/users?from=2026-03-10&to=2026-03-10")
        .await;
    assert_eq!(row(&list, "anna")["cost_micros"], 33);

    let reactivate = format!("/api/admin/users/{anna_id}/reactivate");
    assert_eq!(boss.post(&reactivate, json!({})).await.0, 200);
    let mut back = logged_in(&pool, "anna").await;
    let (status, decks) = back.get("/api/decks").await;
    assert_eq!(status, 200);
    assert_eq!(decks.as_array().unwrap().len(), 1);

    let nobody = format!("/api/admin/users/{}/suspend", Uuid::from_u128(0x5eed));
    assert_eq!(boss.post(&nobody, json!({})).await.0, 404);
}

#[sqlx::test]
async fn the_admin_cannot_suspend_themselves(pool: PgPool) {
    let (mut boss, boss_id) = make_admin(&pool).await;
    let answer = boss
        .post(&format!("/api/admin/users/{boss_id}/suspend"), json!({}))
        .await;
    assert_eq!(
        answer,
        (
            StatusCode::from_u16(400).unwrap(),
            json!({"error": "failed"})
        )
    );
    assert_eq!(boss.get("/api/me").await.0, 200);
    let suspended: bool = sqlx::query_scalar("select suspended from users where id = $1")
        .bind(boss_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!suspended);
}

#[sqlx::test]
async fn a_reset_link_lasts_seven_days_and_works_once(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    let (_, anna) = user(&pool, "anna").await;
    let path = format!("/api/admin/users/{anna}/reset-link");
    let (status, made) = boss.post(&path, json!({})).await;
    assert_eq!(status, 200, "{made}");
    assert_eq!(made.as_object().unwrap().len(), 1);
    let token = made["token"].as_str().unwrap();

    let (expires, user_id): (DateTime<Utc>, Uuid) =
        sqlx::query_as("select expires_at, user_id from links where kind = 'reset'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(user_id, anna);
    let hours = (expires - Utc::now()).num_minutes() as f64 / 60.0;
    assert!((167.9..=168.0).contains(&hours), "{hours} hours");

    let reset = format!("/api/links/{token}/reset");
    let body = json!({"password": "brand-new-password"});
    let mut visitor = Client::new(pool.clone());
    assert_eq!(visitor.post(&reset, body.clone()).await.0, 200);
    assert_eq!(visitor.post(&reset, body).await.0, 410);

    let nobody = format!("/api/admin/users/{}/reset-link", Uuid::from_u128(0x5eed));
    assert_eq!(boss.post(&nobody, json!({})).await.0, 404);
}

#[sqlx::test]
async fn a_link_must_fit_its_kind(pool: PgPool) {
    let (_, boss_id) = make_admin(&pool).await;
    let invalid = |error: anki::core::Error| matches!(error, anki::core::Error::Invalid);
    let reset_for_nobody = links::create(&pool, LinkKind::Reset, None, 1).await;
    assert!(invalid(reset_for_nobody.unwrap_err()));
    let invite_for_someone = links::create(&pool, LinkKind::Invite, Some(boss_id), 1).await;
    assert!(invalid(invite_for_someone.unwrap_err()));
    let unknown = links::create(&pool, LinkKind::Reset, Some(Uuid::from_u128(0x5eed)), 1).await;
    assert!(matches!(unknown.unwrap_err(), anki::core::Error::NotFound));
    let links_made: i64 = sqlx::query_scalar("select count(*) from links")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(links_made, 0);
    assert!(
        links::create(&pool, LinkKind::Reset, Some(boss_id), 1)
            .await
            .is_ok()
    );
    assert!(
        links::create(&pool, LinkKind::Invite, None, 1)
            .await
            .is_ok()
    );
}

#[sqlx::test]
async fn a_new_password_kills_the_unused_reset_links(pool: PgPool) {
    let (_, anna) = user(&pool, "anna").await;
    let (_, bea) = user(&pool, "bea").await;
    let mut visitor = Client::new(pool.clone());
    let token = async |id| {
        links::create(&pool, LinkKind::Reset, Some(id), 7)
            .await
            .unwrap()
    };
    let (first, second, third) = (token(anna).await, token(anna).await, token(anna).await);
    let beas = token(bea).await;

    // Using one reset kills the others of that user, not another user's.
    let body = json!({"password": "brand-new-password"});
    assert_eq!(
        visitor
            .post(&format!("/api/links/{first}/reset"), body.clone())
            .await
            .0,
        200
    );
    assert_eq!(
        visitor
            .post(&format!("/api/links/{second}/reset"), body.clone())
            .await
            .0,
        410
    );
    assert_eq!(visitor.get(&format!("/api/links/{second}")).await.0, 410);

    // Changing the password in the app does the same.
    let fourth = token(anna).await;
    let mut anna_phone = logged_in_with(&pool, "anna", "brand-new-password").await;
    let change = json!({"current": "brand-new-password", "new": "another-password"});
    assert_eq!(anna_phone.post("/api/me/password", change).await.0, 200);
    assert_eq!(
        visitor
            .post(&format!("/api/links/{third}/reset"), body.clone())
            .await
            .0,
        410
    );
    assert_eq!(
        visitor
            .post(&format!("/api/links/{fourth}/reset"), body.clone())
            .await
            .0,
        410
    );
    assert_eq!(
        visitor
            .post(&format!("/api/links/{beas}/reset"), body)
            .await
            .0,
        200
    );
}

async fn logged_in_with(pool: &PgPool, username: &str, password: &str) -> Client {
    let mut client = Client::new(pool.clone());
    assert_eq!(client.log_in(username, password).await.0, 200);
    client
}

#[sqlx::test]
async fn the_prompt_is_read_and_replaced(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    let standard = anki::core::prompts::current(&pool).await.unwrap();
    let response = boss
        .send_raw(
            axum::http::Method::GET,
            "/api/admin/prompt",
            None,
            String::new(),
        )
        .await;
    assert_eq!(response.status(), 200);
    let content_type = response.headers()["content-type"]
        .to_str()
        .unwrap()
        .to_string();
    assert!(content_type.starts_with("text/plain"), "{content_type}");
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(String::from_utf8(bytes.to_vec()).unwrap(), standard);

    let put = async |boss: &mut Client, body: &str| {
        let response = boss
            .send_raw(
                axum::http::Method::PUT,
                "/api/admin/prompt",
                Some("text/plain"),
                body.into(),
            )
            .await;
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, serde_json::from_slice::<Value>(&bytes).unwrap())
    };
    assert_eq!(put(&mut boss, "Make a card for {{input}}.\n").await.0, 200);
    let response = boss
        .send_raw(
            axum::http::Method::GET,
            "/api/admin/prompt",
            None,
            String::new(),
        )
        .await;
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(&bytes[..], b"Make a card for {{input}}.\n");

    let (status, body) = put(&mut boss, "   ").await;
    assert_eq!(
        (status, &body["error"]),
        (StatusCode::BAD_REQUEST, &json!("bad_prompt_file"))
    );
}

#[sqlx::test]
async fn instructions_of_a_language_are_saved_read_and_removed(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    let path = "/api/admin/languages/tr/instructions";
    let holds = |text: &str| (StatusCode::OK, json!({ "instructions": text }));

    assert_eq!(boss.get(path).await, holds(""));
    let given = json!({"instructions": "  Give the aorist.\nAnd the case.  "});
    assert_eq!(boss.put(path, given).await.0, StatusCode::OK);
    assert_eq!(
        boss.get(path).await,
        holds("Give the aorist.\nAnd the case.")
    );
    assert_eq!(
        boss.get("/api/admin/languages/de/instructions").await,
        holds("")
    );

    let listed = json!([{"language": "tr", "instructions": "Give the aorist.\nAnd the case."}]);
    let list = boss.get("/api/admin/language-instructions").await;
    assert_eq!(list, (StatusCode::OK, listed));

    for bad in ["a\u{0}b".to_string(), "x".repeat(10_001)] {
        let (status, body) = boss.put(path, json!({ "instructions": bad })).await;
        assert_eq!(
            (status, &body["error"]),
            (StatusCode::BAD_REQUEST, &json!("failed"))
        );
    }
    assert_eq!(
        boss.get(path).await,
        holds("Give the aorist.\nAnd the case.")
    );

    assert_eq!(
        boss.put(path, json!({"instructions": " \n "})).await.0,
        StatusCode::OK
    );
    assert_eq!(boss.get(path).await, holds(""));

    let list = boss.get("/api/admin/language-instructions").await;
    assert_eq!(list, (StatusCode::OK, json!([])));

    let unknown = "/api/admin/languages/xx/instructions";
    assert_eq!(boss.get(unknown).await.0, StatusCode::NOT_FOUND);
    let put = boss.put(unknown, json!({"instructions": "a"})).await;
    assert_eq!(put.0, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn feedback_is_sent_by_users_and_read_by_the_admin(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    let (mut anna, _) = user(&pool, "anna").await;
    let (mut bea, _) = user(&pool, "bea").await;

    assert_eq!(
        anna.post("/api/feedback", json!({"message": "  Great app  "}))
            .await,
        (StatusCode::from_u16(200).unwrap(), json!({}))
    );
    assert_eq!(
        bea.post("/api/feedback", json!({"message": "x".repeat(5_000)}))
            .await
            .0,
        200
    );
    assert_eq!(
        boss.post("/api/feedback", json!({"message": "from the boss"}))
            .await
            .0,
        200
    );

    let empty = (
        StatusCode::from_u16(400).unwrap(),
        json!({"error": "empty_fields"}),
    );
    for message in ["", "  \n\t "] {
        assert_eq!(
            anna.post("/api/feedback", json!({"message": message}))
                .await,
            empty
        );
    }
    let failed = (
        StatusCode::from_u16(400).unwrap(),
        json!({"error": "failed"}),
    );
    let long = "é".repeat(5_001);
    assert_eq!(
        anna.post("/api/feedback", json!({"message": long})).await,
        failed
    );
    assert_eq!(anna.post("/api/feedback", json!({})).await, failed);
    // 5_000 characters of two bytes each are fine.
    assert_eq!(
        anna.post("/api/feedback", json!({"message": "é".repeat(5_000)}))
            .await
            .0,
        200
    );

    let (status, list) = boss.get("/api/admin/feedback").await;
    assert_eq!(status, 200, "{list}");
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 4);
    let names: Vec<_> = list
        .iter()
        .map(|m| m["username"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["anna", "admin", "bea", "anna"]);
    assert_eq!(list[3]["message"], "Great app");
    assert!(list[3]["at"].is_string() && list[3]["id"].is_string());
    let mut keys: Vec<_> = list[3].as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(keys, ["at", "id", "message", "username"]);
}

#[sqlx::test]
async fn core_functions_refuse_whoever_is_not_the_admin(pool: PgPool) {
    let (_, anna) = user(&pool, "anna").await;
    let (_, bea) = user(&pool, "bea").await;
    let day = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
    let nope = |error: anki::core::Error| matches!(error, anki::core::Error::NotFound);
    assert!(nope(
        admin::invite(&pool, anna, "Anna", 1).await.unwrap_err()
    ));
    assert!(nope(admin::invites(&pool, anna, None).await.unwrap_err()));
    assert!(nope(
        admin::extend_invite(&pool, anna, &"0".repeat(64), 1)
            .await
            .unwrap_err()
    ));
    assert!(nope(admin::users(&pool, anna, day, day).await.unwrap_err()));
    assert!(nope(
        admin::user_page(&pool, anna, bea, Utc::now())
            .await
            .unwrap_err()
    ));
    assert!(nope(
        admin::set_limit(&pool, anna, bea, Some(1))
            .await
            .unwrap_err()
    ));
    assert!(nope(
        admin::set_suspended(&pool, anna, bea, true)
            .await
            .unwrap_err()
    ));
    assert!(nope(admin::reset_link(&pool, anna, bea).await.unwrap_err()));
    assert!(nope(
        admin::add_topup(&pool, anna, bea, 1, None, "", Utc::now())
            .await
            .unwrap_err()
    ));
    assert!(nope(
        admin::remove_topup(&pool, anna, bea, Uuid::from_u128(1), Utc::now())
            .await
            .unwrap_err()
    ));
    let id = "0".repeat(64);
    assert!(nope(
        admin::new_invite_link(&pool, anna, &id).await.unwrap_err()
    ));
    assert!(nope(
        admin::revoke_invite(&pool, anna, &id).await.unwrap_err()
    ));
    assert!(nope(admin::default_limit(&pool, anna).await.unwrap_err()));
    assert!(nope(admin::prompt(&pool, anna).await.unwrap_err()));
    assert!(nope(
        admin::language_instructions(&pool, anna, "tr")
            .await
            .unwrap_err()
    ));
    assert!(nope(
        admin::all_language_instructions(&pool, anna)
            .await
            .unwrap_err()
    ));
    assert!(nope(
        admin::set_language_instructions(&pool, anna, "tr", "x")
            .await
            .unwrap_err()
    ));
    assert!(nope(
        anki::core::feedback::list(&pool, anna).await.unwrap_err()
    ));
    assert!(nope(
        admin::invite(&pool, Uuid::from_u128(0x5eed), "Anna", 1)
            .await
            .unwrap_err()
    ));
}

#[sqlx::test]
async fn reactivating_also_ends_leftover_sessions(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    let (_, anna_id) = user(&pool, "anna").await;
    sqlx::query("update users set suspended = true where id = $1")
        .bind(anna_id)
        .execute(&pool)
        .await
        .unwrap();
    // A session that outlived the suspension, as one made by a race would.
    anki::core::sessions::create(&pool, anna_id).await.unwrap();

    let reactivate = format!("/api/admin/users/{anna_id}/reactivate");
    assert_eq!(boss.post(&reactivate, json!({})).await.0, 200);
    let sessions: i64 = sqlx::query_scalar("select count(*) from sessions where user_id = $1")
        .bind(anna_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(sessions, 0);
}

#[sqlx::test]
async fn a_top_up_is_added_listed_and_removed(pool: PgPool) {
    let (mut boss, _) = make_admin(&pool).await;
    let (_, anna) = user(&pool, "anna").await;
    let page = format!("/api/admin/users/{anna}");
    let form = json!({"micros": 5_000_000, "last_day": null, "note": " PayPal "});
    let (status, body) = boss.post(&format!("{page}/topups"), form).await;
    assert_eq!(status, 200, "{body}");

    let (_, seen) = boss.get(&page).await;
    assert_eq!(seen["credits"], 5_000_000);
    assert_eq!(seen["topups"][0]["state"], "active");
    assert_eq!(seen["topups"][0]["note"], "PayPal");

    let id = seen["topups"][0]["id"].as_str().unwrap();
    let (status, body) = boss.delete(&format!("{page}/topups/{id}"), json!({})).await;
    assert_eq!(status, 200, "{body}");
    let (_, seen) = boss.get(&page).await;
    assert_eq!(seen["credits"], 0);
    assert_eq!(seen["topups"][0]["state"], "removed");
}

#[sqlx::test]
async fn a_bad_top_up_is_refused(pool: PgPool) {
    let (_, boss) = make_admin(&pool).await;
    let (_, anna) = user(&pool, "anna").await;
    let now: DateTime<Utc> = "2026-12-19T12:00:00Z".parse().unwrap();
    let day = |text: &str| Some(text.parse::<NaiveDate>().unwrap());
    let add = async |who, micros, last_day, note: &str| {
        admin::add_topup(&pool, boss, who, micros, last_day, note, now).await
    };
    for micros in [0, -1] {
        assert!(matches!(
            add(anna, micros, None, "").await,
            Err(anki::core::Error::Invalid)
        ));
    }
    assert!(matches!(
        add(anna, 1, day("2026-12-18"), "").await,
        Err(anki::core::Error::PastDay)
    ));
    assert!(matches!(
        add(anna, 1, None, &"x".repeat(501)).await,
        Err(anki::core::Error::Invalid)
    ));
    assert!(matches!(
        add(Uuid::from_u128(0x5eed), 1, None, "").await,
        Err(anki::core::Error::NotFound)
    ));
    add(anna, 1, day("2026-12-19"), &"x".repeat(500))
        .await
        .unwrap();
}

#[sqlx::test]
async fn a_top_up_is_removed_only_from_its_owner(pool: PgPool) {
    let (mut boss, boss_id) = make_admin(&pool).await;
    let (_, anna) = user(&pool, "anna").await;
    let (_, bea) = user(&pool, "bea").await;
    let id = admin::add_topup(&pool, boss_id, anna, 500, None, "", Utc::now())
        .await
        .unwrap();
    let (status, body) = boss
        .delete(&format!("/api/admin/users/{bea}/topups/{id}"), json!({}))
        .await;
    assert_eq!(
        (status.as_u16(), body),
        (404, json!({"error": "not_found"}))
    );
    let (_, seen) = boss.get(&format!("/api/admin/users/{anna}")).await;
    assert_eq!(seen["credits"], 500);
}
