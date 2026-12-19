mod common;

use anki::{
    core::{Error, links, sessions, users},
    web::session::AdminUser,
};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
    routing::get,
};
use common::{Client, PASSWORD, logged_in, user};
use links::LinkKind;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

async fn invite(pool: &PgPool) -> String {
    links::create(pool, LinkKind::Invite, None, 7)
        .await
        .unwrap()
}

async fn reset_link(pool: &PgPool, user_id: Uuid) -> String {
    links::create(pool, LinkKind::Reset, Some(user_id), 7)
        .await
        .unwrap()
}

fn account(username: &str, password: &str) -> Value {
    json!({
        "username": username,
        "password": password,
        "app_language": "en",
        "time_zone": "Europe/Rome",
    })
}

async fn accept(client: &mut Client, token: &str, body: Value) -> (StatusCode, Value) {
    client
        .post(&format!("/api/links/{token}/invite"), body)
        .await
}

async fn reset(client: &mut Client, token: &str, password: &str) -> (StatusCode, Value) {
    let body = json!({"password": password});
    client
        .post(&format!("/api/links/{token}/reset"), body)
        .await
}

async fn change_password(client: &mut Client, current: &str, new: &str) -> (StatusCode, Value) {
    let body = json!({"current": current, "new": new});
    client.post("/api/me/password", body).await
}

async fn me(client: &mut Client) -> (StatusCode, Value) {
    client.get("/api/me").await
}

async fn suspend(pool: &PgPool, user_id: Uuid) {
    sqlx::query("update users set suspended = true where id = $1")
        .bind(user_id)
        .execute(pool)
        .await
        .unwrap();
}

fn refused(status: u16, code: &str) -> (StatusCode, Value) {
    (
        StatusCode::from_u16(status).unwrap(),
        json!({"error": code}),
    )
}

fn done() -> (StatusCode, Value) {
    (StatusCode::OK, json!({}))
}

#[sqlx::test]
async fn login_with_the_right_password(pool: PgPool) {
    let (_, id) = user(&pool, "anna").await;
    let mut client = Client::new(pool);
    let body = json!({"username": "anna", "password": PASSWORD, "time_zone": "Europe/Istanbul"});
    assert_eq!(client.post("/api/login", body).await, done());

    let (status, body) = me(&mut client).await;
    assert_eq!(status, 200);
    assert_eq!(
        body,
        json!({
            "id": id,
            "username": "anna",
            "is_admin": false,
            "app_language": "en",
            "day_start_hour": 4,
            "time_zone": "Europe/Istanbul",
        })
    );
}

#[sqlx::test]
async fn a_wrong_password_and_an_unknown_user_look_the_same(pool: PgPool) {
    user(&pool, "anna").await;
    let mut client = Client::new(pool);
    for (username, password) in [("anna", "wrong-password"), ("nobody", PASSWORD)] {
        let answer = client.log_in(username, password).await;
        assert_eq!(answer, refused(401, "wrong_login"), "{username}");
    }
    assert_eq!(me(&mut client).await, refused(401, "not_logged_in"));
}

#[sqlx::test]
async fn empty_fields_are_refused_everywhere(pool: PgPool) {
    let (mut anna, id) = user(&pool, "anna").await;
    let expected = refused(400, "empty_fields");
    let mut client = Client::new(pool.clone());

    assert_eq!(client.log_in("  ", PASSWORD).await, expected);
    assert_eq!(client.log_in("anna", "").await, expected);

    let token = invite(&pool).await;
    for body in [account("  ", PASSWORD), account("bea", "")] {
        assert_eq!(accept(&mut client, &token, body).await, expected);
    }
    let token = reset_link(&pool, id).await;
    assert_eq!(reset(&mut client, &token, "").await, expected);
    assert_eq!(change_password(&mut anna, "", PASSWORD).await, expected);
    assert_eq!(change_password(&mut anna, PASSWORD, "").await, expected);
}

#[sqlx::test]
async fn a_suspended_user_cannot_log_in_or_stay_logged_in(pool: PgPool) {
    let (mut anna, id) = user(&pool, "anna").await;
    suspend(&pool, id).await;

    assert_eq!(me(&mut anna).await, refused(401, "not_logged_in"));
    let mut client = Client::new(pool);
    assert_eq!(
        client.log_in("anna", PASSWORD).await,
        refused(403, "suspended")
    );
    assert_eq!(
        client.log_in("anna", "wrong-password").await,
        refused(401, "wrong_login")
    );
}

#[sqlx::test]
async fn usernames_ignore_upper_and_lower_case(pool: PgPool) {
    user(&pool, "anna").await;
    let token = invite(&pool).await;
    let mut client = Client::new(pool);
    assert_eq!(client.log_in(" ANNA ", PASSWORD).await, done());
    assert_eq!(me(&mut client).await.1["username"], "anna");

    let answer = accept(&mut client, &token, account("Anna", PASSWORD)).await;
    assert_eq!(answer, refused(409, "username_taken"));
}

#[sqlx::test]
async fn an_invitation_logs_in_and_works_once(pool: PgPool) {
    let token = invite(&pool).await;
    let link = format!("/api/links/{token}");
    let mut client = Client::new(pool);
    assert_eq!(
        client.get(&link).await,
        (StatusCode::OK, json!({"kind": "invite"}))
    );

    let answer = accept(&mut client, &token, account("  Anna  ", PASSWORD)).await;
    assert_eq!(answer, done());
    let (status, body) = me(&mut client).await;
    assert_eq!(status, 200);
    assert_eq!(body["username"], "Anna");
    assert_eq!(body["time_zone"], "Europe/Rome");
    assert_eq!(body["is_admin"], false);

    assert_eq!(client.get(&link).await, refused(410, "dead_link"));
    let answer = accept(&mut client, &token, account("bea", PASSWORD)).await;
    assert_eq!(answer, refused(410, "dead_link"));
}

#[sqlx::test]
async fn two_accepts_at_once_make_one_account(pool: PgPool) {
    let token = invite(&pool).await;
    let mut first = Client::new(pool.clone());
    let mut second = Client::new(pool.clone());
    let (a, b) = tokio::join!(
        accept(&mut first, &token, account("anna", PASSWORD)),
        accept(&mut second, &token, account("bea", PASSWORD)),
    );
    let mut statuses = [a.0.as_u16(), b.0.as_u16()];
    statuses.sort();
    assert_eq!(statuses, [200, 410]);

    let count: i64 = sqlx::query_scalar("select count(*) from users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
}

#[sqlx::test]
async fn expired_unknown_and_wrong_kind_links_are_dead(pool: PgPool) {
    let (_, id) = user(&pool, "anna").await;
    let expired_invite = links::create(&pool, LinkKind::Invite, None, -1)
        .await
        .unwrap();
    let expired_reset = links::create(&pool, LinkKind::Reset, Some(id), -1)
        .await
        .unwrap();
    let live_invite = invite(&pool).await;
    let live_reset = reset_link(&pool, id).await;
    let dead = refused(410, "dead_link");
    let mut client = Client::new(pool);

    for token in [expired_invite.as_str(), expired_reset.as_str(), "nonsense"] {
        let answer = client.get(&format!("/api/links/{token}")).await;
        assert_eq!(answer, dead);
    }
    let answer = accept(&mut client, &expired_invite, account("bea", PASSWORD)).await;
    assert_eq!(answer, dead);
    assert_eq!(reset(&mut client, &expired_reset, PASSWORD).await, dead);

    let answer = accept(&mut client, &live_reset, account("bea", PASSWORD)).await;
    assert_eq!(answer, dead);
    assert_eq!(reset(&mut client, &live_invite, PASSWORD).await, dead);
}

#[sqlx::test]
async fn a_failed_accept_does_not_use_up_the_invitation(pool: PgPool) {
    user(&pool, "anna").await;
    let token = invite(&pool).await;
    let mut client = Client::new(pool.clone());

    let mut unknown_language = account("bea", PASSWORD);
    unknown_language["app_language"] = "fr".into();
    let too_long = "a".repeat(41);
    for (body, expected) in [
        (
            account("bea", "seven77"),
            refused(400, "password_too_short"),
        ),
        (account("ANNA", PASSWORD), refused(409, "username_taken")),
        (account(&too_long, PASSWORD), refused(400, "failed")),
        (
            account(" Bea@example.com ", PASSWORD),
            refused(400, "username_is_email"),
        ),
        (
            account("bea@mail.example.co.uk", PASSWORD),
            refused(400, "username_is_email"),
        ),
        (unknown_language, refused(400, "failed")),
    ] {
        assert_eq!(accept(&mut client, &token, body).await, expected);
    }

    // An "@" alone does not make an email address.
    for name in ["@bea", "bea@home", "b@.", "bea.b"] {
        let token = invite(&pool).await;
        let mut other = Client::new(pool.clone());
        let answer = accept(&mut other, &token, account(name, PASSWORD)).await;
        assert_eq!(answer, done(), "{name}");
    }

    // Forty letters and eight characters are still allowed.
    let longest = "ü".repeat(40);
    let answer = accept(&mut client, &token, account(&longest, "eight888")).await;
    assert_eq!(answer, done());
}

#[sqlx::test]
async fn an_invalid_time_zone_is_stored_as_utc(pool: PgPool) {
    let token = invite(&pool).await;
    let mut client = Client::new(pool);
    let mut body = account("anna", PASSWORD);
    body["time_zone"] = "Mars/Olympus".into();
    assert_eq!(accept(&mut client, &token, body).await, done());
    assert_eq!(me(&mut client).await.1["time_zone"], "UTC");

    for (sent, stored) in [("Europe/Berlin", "Europe/Berlin"), ("", "UTC")] {
        let body = json!({"time_zone": sent});
        assert_eq!(client.patch("/api/me", body).await, done());
        assert_eq!(me(&mut client).await.1["time_zone"], stored);
    }

    let body = json!({"username": "anna", "password": PASSWORD, "time_zone": "nowhere"});
    assert_eq!(client.post("/api/login", body).await, done());
    assert_eq!(me(&mut client).await.1["time_zone"], "UTC");
}

#[sqlx::test]
async fn account_settings_can_be_changed(pool: PgPool) {
    let (mut anna, _) = user(&pool, "anna").await;
    for language in ["it", "de", "tr", "en"] {
        let body = json!({"app_language": language});
        assert_eq!(anna.patch("/api/me", body).await, done());
        assert_eq!(me(&mut anna).await.1["app_language"], language);
    }

    for (sent, stored) in [(0, 0), (23, 23), (-3, 0), (99, 23), (6, 6)] {
        let body = json!({"day_start_hour": sent});
        assert_eq!(anna.patch("/api/me", body).await, done());
        assert_eq!(me(&mut anna).await.1["day_start_hour"], stored, "{sent}");
    }

    // A refused change changes nothing, and what is left out stays.
    let body = json!({"app_language": "fr", "day_start_hour": 1});
    assert_eq!(anna.patch("/api/me", body).await, refused(400, "failed"));
    assert_eq!(anna.patch("/api/me", json!({})).await, done());
    let (_, body) = me(&mut anna).await;
    assert_eq!(body["app_language"], "en");
    assert_eq!(body["day_start_hour"], 6);
}

#[sqlx::test]
async fn a_reset_sets_the_password_and_ends_all_sessions(pool: PgPool) {
    let (mut phone, id) = user(&pool, "anna").await;
    let mut computer = logged_in(&pool, "anna").await;
    let token = reset_link(&pool, id).await;
    let mut visitor = Client::new(pool.clone());
    assert_eq!(
        visitor.get(&format!("/api/links/{token}")).await,
        (StatusCode::OK, json!({"kind": "reset"}))
    );
    // A refused password does not use the link up.
    assert_eq!(
        reset(&mut visitor, &token, "short").await,
        refused(400, "password_too_short")
    );

    assert_eq!(reset(&mut visitor, &token, "new-password").await, done());
    // The app sends the user to the log in screen.
    assert_eq!(visitor.cookie("session"), None);
    for client in [&mut phone, &mut computer] {
        assert_eq!(me(client).await, refused(401, "not_logged_in"));
    }
    assert_eq!(
        visitor.log_in("anna", PASSWORD).await,
        refused(401, "wrong_login")
    );
    assert_eq!(visitor.log_in("anna", "new-password").await, done());
    assert_eq!(
        reset(&mut visitor, &token, "other-password").await,
        refused(410, "dead_link")
    );
}

#[sqlx::test]
async fn changing_the_password_keeps_only_this_session(pool: PgPool) {
    let (mut phone, _) = user(&pool, "anna").await;
    let mut computer = logged_in(&pool, "anna").await;

    assert_eq!(
        change_password(&mut phone, "wrong-password", "new-password").await,
        refused(400, "wrong_current_password")
    );
    assert_eq!(
        change_password(&mut phone, PASSWORD, "short").await,
        refused(400, "password_too_short")
    );
    assert_eq!(me(&mut computer).await.0, 200);

    assert_eq!(
        change_password(&mut phone, PASSWORD, "new-password").await,
        done()
    );
    assert_eq!(me(&mut phone).await.0, 200);
    assert_eq!(me(&mut computer).await, refused(401, "not_logged_in"));
    let mut client = Client::new(pool);
    assert_eq!(client.log_in("anna", "new-password").await, done());
}

#[sqlx::test]
async fn logout_ends_the_session(pool: PgPool) {
    let (mut anna, _) = user(&pool, "anna").await;
    let token = anna.cookie("session").unwrap().to_string();

    assert_eq!(anna.post("/api/logout", json!({})).await, done());
    assert_eq!(anna.cookie("session"), None);
    // The token itself is dead, not only forgotten by the browser.
    assert!(sessions::user(&pool, &token).await.unwrap().is_none());
    // Logging out twice is not an error.
    assert_eq!(anna.post("/api/logout", json!({})).await, done());
}

#[sqlx::test]
async fn a_restart_logs_nobody_out(pool: PgPool) {
    let (mut anna, _) = user(&pool, "anna").await;
    anna.restart(pool);
    assert_eq!(me(&mut anna).await.0, 200);
}

#[sqlx::test]
async fn a_session_lasts_90_days_after_its_last_use(pool: PgPool) {
    let (mut anna, id) = user(&pool, "anna").await;
    let days_left = || {
        sqlx::query_scalar::<_, i32>(
            "select round(extract(epoch from expires_at - now()) / 86400)::int from sessions",
        )
        .fetch_one(&pool)
    };
    let set_expiry = |when: &'static str| {
        sqlx::query("update sessions set expires_at = now() + $1::interval")
            .bind(when)
            .execute(&pool)
    };
    assert_eq!(days_left().await.unwrap(), 90);

    set_expiry("1 day").await.unwrap();
    sqlx::query("update users set last_seen_at = null")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(me(&mut anna).await.0, 200);
    assert_eq!(days_left().await.unwrap(), 90);
    let seen: bool = sqlx::query_scalar(
        "select coalesce(last_seen_at > now() - interval '1 minute', false)
         from users where id = $1",
    )
    .bind(id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(seen);

    set_expiry("-1 second").await.unwrap();
    assert_eq!(me(&mut anna).await, refused(401, "not_logged_in"));
}

#[sqlx::test]
async fn the_cookie_is_protected_and_renewed(pool: PgPool) {
    user(&pool, "anna").await;
    let mut client = Client::new(pool);
    let body = json!({"username": "anna", "password": PASSWORD, "time_zone": "UTC"});
    let login = client
        .send_raw(
            Method::POST,
            "/api/login",
            Some("application/json"),
            body.to_string(),
        )
        .await;
    // Opening the app renews the browser's cookie along with the session.
    let me = client
        .send_raw(Method::GET, "/api/me", None, String::new())
        .await;

    for response in [login, me] {
        let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
        let token = client.cookie("session").unwrap();
        assert_eq!(
            cookie,
            format!("session={token}; Path=/; Max-Age=7776000; HttpOnly; SameSite=Lax")
        );
    }
}

#[sqlx::test]
async fn the_database_holds_no_usable_secret(pool: PgPool) {
    let link = invite(&pool).await;
    let (anna, _) = user(&pool, "anna").await;
    let session = anna.cookie("session").unwrap().to_string();

    for (table, token) in [("links", link), ("sessions", session)] {
        let stored: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "select count(*) from {table} where token_hash = sha256(convert_to($1, 'UTF8'))"
        )))
        .bind(token)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(stored, 1, "{table}");
    }
    let hash: String = sqlx::query_scalar("select password_hash from users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(hash.starts_with("$argon2id$"), "{hash}");
}

#[sqlx::test]
async fn an_admin_account_can_be_created(pool: PgPool) {
    assert!(matches!(
        users::create_admin(&pool, "boss", "short").await,
        Err(Error::PasswordTooShort)
    ));
    users::create_admin(&pool, "boss", PASSWORD).await.unwrap();
    assert!(matches!(
        users::create_admin(&pool, "Boss", PASSWORD).await,
        Err(Error::UsernameTaken)
    ));

    let mut boss = logged_in(&pool, "boss").await;
    assert_eq!(me(&mut boss).await.1["is_admin"], true);
}

/// No admin route exists yet, so this one stands in for them.
#[sqlx::test]
async fn admin_routes_are_only_for_admins(pool: PgPool) {
    let (anna, _) = user(&pool, "anna").await;
    let (boss, _) = common::admin(&pool).await;
    let router = Router::new()
        .route("/admin", get(|_: AdminUser| async { "in" }))
        .with_state(common::state(pool, "app/build".into()));

    for (client, expected) in [(Some(&boss), 200), (Some(&anna), 404), (None, 401)] {
        let mut request = Request::builder().uri("/admin");
        if let Some(client) = client {
            let token = client.cookie("session").unwrap();
            request = request.header(header::COOKIE, format!("other=1; session={token}"));
        }
        let response = router
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), expected);
    }
}

#[sqlx::test]
async fn requests_the_server_cannot_read_answer_failed(pool: PgPool) {
    let mut client = Client::new(pool);
    let json = Some("application/json");
    let cases = [
        // Not JSON, a missing field, a wrong type, no content type.
        (Method::POST, "/api/login", json, "{", 400),
        (Method::POST, "/api/login", json, "{}", 400),
        (Method::POST, "/api/login", json, "[1]", 400),
        (Method::POST, "/api/login", None, "{}", 400),
        // A path value that is not text.
        (Method::GET, "/api/links/%FF", None, "", 400),
        // Wrong method.
        (Method::DELETE, "/api/login", None, "", 405),
        (Method::POST, "/api/health", None, "", 405),
        (Method::PUT, "/api/me", None, "", 405),
    ];
    for (method, path, content_type, body, expected) in cases {
        let case = format!("{method} {path} {body}");
        let response = client
            .send_raw(method, path, content_type, body.to_string())
            .await;
        assert_eq!(response.status(), expected, "{case}");
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        assert_eq!(bytes, br#"{"error":"failed"}"#.as_slice(), "{case}");
    }
}

/// A request from another device locks its session, then its user. Setting a
/// password at that moment must take them in the same order, or one of the two
/// fails with a deadlock.
#[sqlx::test]
async fn a_new_password_does_not_clash_with_a_running_request(pool: PgPool) {
    let (mut phone, id) = user(&pool, "anna").await;
    for by_reset in [false, true] {
        // A new password kills the unused links, so each round needs its own.
        let token = reset_link(&pool, id).await;
        let computer = logged_in(&pool, "anna").await;
        let session = computer.cookie("session").unwrap().to_string();

        let mut request = pool.begin().await.unwrap();
        sqlx::query(
            "update sessions set expires_at = expires_at
             where token_hash = sha256(convert_to($1, 'UTF8'))",
        )
        .bind(session)
        .execute(&mut *request)
        .await
        .unwrap();

        let finish_request = async {
            // Wait until setting the password is stuck behind the request.
            while sqlx::query_scalar::<_, i64>(
                "select count(*) from pg_stat_activity
                 where datname = current_database() and wait_event_type = 'Lock'",
            )
            .fetch_one(&pool)
            .await
            .unwrap()
                == 0
            {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            sqlx::query("update users set last_seen_at = now() where id = $1")
                .bind(id)
                .execute(&mut *request)
                .await
                .unwrap();
            request.commit().await.unwrap();
        };
        let new_password = async {
            if by_reset {
                let mut visitor = Client::new(pool.clone());
                reset(&mut visitor, &token, "third-password").await
            } else {
                change_password(&mut phone, PASSWORD, PASSWORD).await
            }
        };
        let (answer, ()) = tokio::join!(new_password, finish_request);
        assert_eq!(answer, done(), "reset: {by_reset}");
    }
}
