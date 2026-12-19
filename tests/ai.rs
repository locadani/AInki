//! Spending limits, and the one way to call an AI provider.

mod common;

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use anki::{
    core::{
        Error,
        ai::{
            AiError, AiService, Kind, Meta, ModelId, OpenAiSettings, Prices, Reply, SpeechModel,
            TextModel, Usage, fake::Fake,
        },
        credits,
        limits::{self, Period},
        prompts,
    },
    web::error::ApiError,
};
use async_trait::async_trait;
use axum::{
    body::to_bytes,
    http::{Method, StatusCode},
    response::IntoResponse,
};
use chrono::{DateTime, Utc};
use common::Client;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const PRICES: &str = r#"
[[price]]
provider = "fake"
model = "fake-text"
input_per_million = 1.0
output_per_million = 4.0

[[price]]
provider = "fake"
model = "fake-speech"
per_minute = 0.006
max_per_call = 0.05
"#;

/// 1000 tokens in and 500 out, at the prices above.
const REPLY_COST: i64 = 3_000;
/// The prompt `abcd` and the schema `{}` are 6 bytes, then 1500 tokens out.
const TEXT_MAX: i64 = 6 + 6_000;
const SPEECH_MAX: i64 = 50_000;

fn reply() -> Reply {
    Reply {
        text: "hello".to_string(),
        usage: Usage::Tokens {
            input: 1_000,
            output: 500,
        },
    }
}

fn transcript() -> Reply {
    Reply {
        text: "ev".to_string(),
        usage: Usage::Seconds(10.5),
    }
}

fn prices(text: &str) -> Prices {
    Prices::parse(text).unwrap()
}

fn service(pool: &PgPool, fake: &Fake) -> AiService {
    let text: Arc<dyn TextModel> = Arc::new(fake.clone());
    let speech: Arc<dyn SpeechModel> = Arc::new(fake.clone());
    AiService::new(pool.clone(), Some(text), Some(speech), prices(PRICES)).unwrap()
}

fn meta(user_id: Uuid) -> Meta {
    Meta {
        user_id,
        kind: Kind::NewCard,
        deck_id: None,
        subject: "word".to_string(),
    }
}

fn voice(user_id: Uuid) -> Meta {
    Meta {
        kind: Kind::Transcription,
        subject: String::new(),
        ..meta(user_id)
    }
}

async fn ask(ai: &AiService, user: Uuid) -> Result<String, Error> {
    ai.text(meta(user), "abcd", &json!({})).await
}

async fn hear(ai: &AiService, user: Uuid) -> Result<String, Error> {
    ai.speech(voice(user), b"sound".to_vec(), "audio/webm", "")
        .await
}

fn utc(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

async fn spend(pool: &PgPool, user: Uuid, micros: i64, at: DateTime<Utc>) {
    sqlx::query(
        "insert into ai_costs (user_id, at, kind, provider, model, cost_micros)
         values ($1, $2, 'new_card', 'fake', 'fake-text', $3)",
    )
    .bind(user)
    .bind(at)
    .bind(micros)
    .execute(pool)
    .await
    .unwrap();
}

/// Kind, provider, model, subject and cost of each call, oldest first.
type Row = (String, String, String, String, i64);

async fn rows(pool: &PgPool, user: Uuid) -> Vec<Row> {
    sqlx::query_as(
        "select kind, provider, model, subject, cost_micros
         from ai_costs where user_id = $1 order by at",
    )
    .bind(user)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn costs(pool: &PgPool, user: Uuid) -> Vec<i64> {
    rows(pool, user)
        .await
        .into_iter()
        .map(|row| row.4)
        .collect()
}

async fn set_default(pool: &PgPool, micros: i64) {
    sqlx::query("update app_settings set default_monthly_limit_micros = $1")
        .bind(micros)
        .execute(pool)
        .await
        .unwrap();
}

async fn set_own(pool: &PgPool, user: Uuid, micros: Option<i64>) {
    sqlx::query("update users set monthly_limit_micros = $2 where id = $1")
        .bind(user)
        .bind(micros)
        .execute(pool)
        .await
        .unwrap();
}

async fn set_zone(pool: &PgPool, user: Uuid, zone: &str) {
    sqlx::query("update users set time_zone = $2 where id = $1")
        .bind(user)
        .bind(zone)
        .execute(pool)
        .await
        .unwrap();
}

async fn until_called(fake: &Fake) {
    while fake.calls() == 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

fn reached(result: Result<String, Error>) -> Period {
    match result {
        Err(Error::AiLimit(status)) => status.reached.unwrap(),
        other => panic!("not refused by a limit: {other:?}"),
    }
}

#[sqlx::test]
async fn a_call_is_recorded_with_what_it_cost(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    let fake = Fake::new();
    fake.script(Ok(reply()));

    let text = ask(&service(&pool, &fake), user).await.unwrap();

    assert_eq!(text, "hello");
    let row = |text: &str| text.to_string();
    assert_eq!(
        rows(&pool, user).await,
        [(
            row("new_card"),
            row("fake"),
            row("fake-text"),
            row("word"),
            REPLY_COST
        )]
    );
}

#[sqlx::test]
async fn a_transcription_is_recorded_with_its_transcript(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    let fake = Fake::new();
    fake.script(Ok(transcript()));

    let text = hear(&service(&pool, &fake), user).await.unwrap();

    assert_eq!(text, "ev");
    let row = |text: &str| text.to_string();
    // 10.5 seconds at 6000 micros a minute.
    assert_eq!(
        rows(&pool, user).await,
        [(
            row("transcription"),
            row("fake"),
            row("fake-speech"),
            row("ev"),
            1_050
        )]
    );
}

#[sqlx::test]
async fn the_daily_limit_is_a_twentieth_of_the_monthly_one(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    let (_, other) = common::user(&pool, "bob").await;
    let fake = Fake::new();
    let ai = service(&pool, &fake);
    spend(&pool, user, 49_999, Utc::now()).await;

    ask(&ai, user).await.unwrap();
    assert_eq!(fake.calls(), 1);

    spend(&pool, other, 50_000, Utc::now()).await;
    assert_eq!(reached(ask(&ai, other).await), Period::Day);
    assert_eq!(reached(hear(&ai, other).await), Period::Day);
    assert_eq!(fake.calls(), 1);
    assert_eq!(costs(&pool, other).await, [50_000]);
}

#[sqlx::test]
async fn the_status_says_what_is_used_and_left(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    let (_, other) = common::user(&pool, "bob").await;
    let now = utc("2026-12-14T12:00:00Z");
    spend(&pool, user, 20_000, now).await;
    spend(&pool, user, 100_000, utc("2026-12-02T12:00:00Z")).await;
    spend(&pool, other, 900_000, now).await;

    let status = limits::status(&pool, user, now).await.unwrap();

    assert_eq!(status.used_today, 20_000);
    assert_eq!(status.left_today, 30_000);
    assert_eq!(status.used_month, 120_000);
    assert_eq!(status.left_month, 880_000);
    assert_eq!(status.reached, None);

    // More than the limit leaves nothing, not less than nothing.
    spend(&pool, user, 2_000_000, now).await;
    let status = limits::status(&pool, user, now).await.unwrap();
    assert_eq!((status.left_today, status.left_month), (0, 0));
    // Both limits are reached: the month is the one that is said.
    assert_eq!(status.reached, Some(Period::Month));
}

#[sqlx::test]
async fn a_month_used_up_refuses_the_call(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    let fake = Fake::new();
    spend(&pool, user, 1_000_000, Utc::now()).await;

    let result = ask(&service(&pool, &fake), user).await;

    assert_eq!(reached(result), Period::Month);
    assert_eq!(fake.calls(), 0);
    assert_eq!(costs(&pool, user).await, [1_000_000]);
}

#[sqlx::test]
async fn a_users_own_limit_goes_before_the_default(pool: PgPool) {
    let (_, own) = common::user(&pool, "ada").await;
    let (_, default) = common::user(&pool, "bob").await;
    set_own(&pool, own, Some(2_000_000)).await;
    let now = Utc::now();
    let left = async |user| limits::status(&pool, user, now).await.unwrap().left_month;

    assert_eq!(left(own).await, 2_000_000);
    assert_eq!(left(default).await, 1_000_000);

    set_default(&pool, 3_000_000).await;
    assert_eq!(left(own).await, 2_000_000);
    assert_eq!(left(default).await, 3_000_000);

    set_own(&pool, own, None).await;
    assert_eq!(left(own).await, 3_000_000);

    set_own(&pool, own, Some(0)).await;
    let status = limits::status(&pool, own, now).await.unwrap();
    assert_eq!(status.reached, Some(Period::Month));
}

#[sqlx::test]
async fn the_day_begins_at_midnight_where_the_user_is(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    set_zone(&pool, user, "Europe/Rome").await;
    // 23:30 in Rome, an hour ahead of UTC in winter.
    spend(&pool, user, 100, utc("2026-12-14T22:30:00Z")).await;
    let today = async |now| limits::status(&pool, user, utc(now)).await.unwrap();
    assert_eq!(today("2026-12-14T22:45:00Z").await.used_today, 100);

    // 00:30 of the next day in Rome.
    spend(&pool, user, 7, utc("2026-12-14T23:30:00Z")).await;
    assert_eq!(today("2026-12-14T23:45:00Z").await.used_today, 7);

    // The hour at which a study day starts has no say.
    for hour in [0, 12, 23] {
        sqlx::query("update users set day_start_hour = $2 where id = $1")
            .bind(user)
            .bind(hour as i16)
            .execute(&pool)
            .await
            .unwrap();
        let status = today("2026-12-15T08:00:00Z").await;
        assert_eq!(status.used_today, 7, "day start {hour}");
        assert_eq!(status.used_month, 107);
    }
}

#[sqlx::test]
async fn the_month_begins_at_midnight_utc(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    spend(&pool, user, 5, utc("2026-11-30T23:59:59Z")).await;
    spend(&pool, user, 11, utc("2026-12-01T00:00:00Z")).await;
    let status = async |now| limits::status(&pool, user, utc(now)).await.unwrap();

    // The 2nd already where the user is.
    set_zone(&pool, user, "Pacific/Auckland").await;
    let ahead = status("2026-12-01T12:00:00Z").await;
    assert_eq!((ahead.used_today, ahead.used_month), (0, 11));

    // Still November where the user is: the day reaches into the month before.
    set_zone(&pool, user, "America/New_York").await;
    let behind = status("2026-12-01T00:30:00Z").await;
    assert_eq!((behind.used_today, behind.used_month), (16, 11));
}

#[sqlx::test]
async fn a_refused_call_costs_nothing(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    let fake = Fake::new();
    let ai = service(&pool, &fake);
    fake.script(Err(AiError::Refused("bad request".to_string())));
    fake.script(Err(AiError::Refused("bad request".to_string())));

    assert!(matches!(ask(&ai, user).await, Err(Error::AiSilent)));
    assert!(matches!(hear(&ai, user).await, Err(Error::AiSilent)));

    assert_eq!(costs(&pool, user).await, [0, 0]);
}

#[sqlx::test]
async fn a_call_with_no_answer_is_recorded_at_the_most_it_could_cost(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    let fake = Fake::new();
    let ai = service(&pool, &fake);
    fake.script(Err(AiError::NoAnswer("connection reset".to_string())));
    fake.script(Err(AiError::NoAnswer("connection reset".to_string())));

    assert!(matches!(ask(&ai, user).await, Err(Error::AiSilent)));
    assert!(matches!(hear(&ai, user).await, Err(Error::AiSilent)));

    assert_eq!(costs(&pool, user).await, [TEXT_MAX, SPEECH_MAX]);
}

#[sqlx::test]
async fn the_most_is_recorded_before_the_provider_answers(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    let fake = Fake::new();
    fake.script(Ok(reply()));
    fake.set_delay(Duration::from_millis(300));
    let ai = service(&pool, &fake);
    let call = tokio::spawn(async move { ask(&ai, user).await });

    until_called(&fake).await;
    // What a crash of the server would leave behind.
    assert_eq!(costs(&pool, user).await, [TEXT_MAX]);

    call.await.unwrap().unwrap();
    assert_eq!(costs(&pool, user).await, [REPLY_COST]);
}

#[sqlx::test]
async fn a_provider_has_a_minute_to_answer(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    let fake = Fake::new();
    fake.set_delay(Duration::from_secs(120));
    let ai = service(&pool, &fake);
    let call = tokio::spawn(async move { ask(&ai, user).await });
    until_called(&fake).await;

    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(61)).await;
    tokio::time::resume();

    assert!(matches!(call.await.unwrap(), Err(Error::AiSilent)));
    assert_eq!(costs(&pool, user).await, [TEXT_MAX]);
}

#[sqlx::test]
async fn a_call_nobody_waits_for_any_more_is_still_recorded(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    let fake = Fake::new();
    fake.script(Ok(reply()));
    fake.set_delay(Duration::from_millis(200));
    let ai = service(&pool, &fake);

    // The request is dropped while the provider is at work.
    tokio::select! {
        _ = ask(&ai, user) => panic!("the call was not dropped"),
        _ = until_called(&fake) => {}
    }

    for _ in 0..500 {
        if costs(&pool, user).await == [REPLY_COST] {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the row holds {:?}", costs(&pool, user).await);
}

#[sqlx::test]
async fn two_calls_at_once_cannot_both_use_the_last_of_the_limit(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    let fake = Fake::new();
    let ai = service(&pool, &fake);
    spend(&pool, user, 49_999, Utc::now()).await;
    // Costs can be read but not written, so that the first call has checked the
    // limit and not yet taken its share while the second gets as far as it can.
    let mut held = pool.begin().await.unwrap();
    sqlx::query("lock table ai_costs in exclusive mode")
        .execute(&mut *held)
        .await
        .unwrap();
    let start = || {
        let ai = ai.clone();
        tokio::spawn(async move { ask(&ai, user).await })
    };
    let (first, second) = (start(), start());
    common::blocked(&pool, 1).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    held.commit().await.unwrap();

    let results = (first.await.unwrap(), second.await.unwrap());
    let refused = match results {
        (Ok(_), refused @ Err(_)) | (refused @ Err(_), Ok(_)) => refused,
        other => panic!("not one of each: {other:?}"),
    };
    assert_eq!(reached(refused), Period::Day);
    assert_eq!(fake.calls(), 1);
}

#[sqlx::test]
async fn one_users_call_does_not_wait_for_anothers(pool: PgPool) {
    let (_, slow) = common::user(&pool, "ada").await;
    let (_, quick) = common::user(&pool, "bob").await;
    let fake = Fake::new();
    let ai = service(&pool, &fake);
    fake.set_delay(Duration::from_secs(30));
    let waiting = ai.clone();
    let call = tokio::spawn(async move { ask(&waiting, slow).await });
    until_called(&fake).await;

    fake.set_delay(Duration::ZERO);
    tokio::time::timeout(Duration::from_secs(5), ask(&ai, quick))
        .await
        .expect("held up by another user's call")
        .unwrap();
    call.abort();
}

#[sqlx::test]
async fn a_call_cannot_be_recorded_against_another_users_deck(pool: PgPool) {
    let (mut owner, _) = common::user(&pool, "ada").await;
    let (_, user) = common::user(&pool, "bob").await;
    let (status, deck) = owner
        .post(
            "/api/decks",
            json!({"name": "Turkish", "learning": "tr", "starting": "it"}),
        )
        .await;
    assert_eq!(status, 200, "{deck}");
    let deck_id = deck["id"].as_str().unwrap().parse().unwrap();
    let fake = Fake::new();

    let meta = Meta {
        deck_id: Some(deck_id),
        ..meta(user)
    };
    let result = service(&pool, &fake).text(meta, "abcd", &json!({})).await;

    assert!(matches!(result, Err(Error::NotFound)));
    assert_eq!(fake.calls(), 0);
    assert!(rows(&pool, user).await.is_empty());
}

#[sqlx::test]
async fn a_call_cannot_be_recorded_against_a_deleted_deck(pool: PgPool) {
    let (mut owner, user) = common::user(&pool, "ada").await;
    let (status, deck) = owner
        .post(
            "/api/decks",
            json!({"name": "Turkish", "learning": "tr", "starting": "it"}),
        )
        .await;
    assert_eq!(status, 200, "{deck}");
    let deck_id: Uuid = deck["id"].as_str().unwrap().parse().unwrap();
    sqlx::query("update decks set deleted_at = now() where id = $1")
        .bind(deck_id)
        .execute(&pool)
        .await
        .unwrap();
    let fake = Fake::new();

    let meta = Meta {
        deck_id: Some(deck_id),
        ..meta(user)
    };
    let result = service(&pool, &fake).text(meta, "abcd", &json!({})).await;

    assert!(matches!(result, Err(Error::NotFound)), "{result:?}");
    assert_eq!(fake.calls(), 0);
    assert!(rows(&pool, user).await.is_empty());
}

#[sqlx::test]
async fn without_a_provider_the_ai_is_silent_and_nothing_is_recorded(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    let ai = AiService::new(pool.clone(), None, None, prices("")).unwrap();

    assert!(matches!(ask(&ai, user).await, Err(Error::AiSilent)));
    assert!(matches!(hear(&ai, user).await, Err(Error::AiSilent)));
    assert!(rows(&pool, user).await.is_empty());
}

fn openai_settings(vars: &[(&str, &str)]) -> OpenAiSettings {
    OpenAiSettings::from_vars(|name| {
        vars.iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
    })
}

const OPENAI_PRICES: &str = r#"
[[price]]
provider = "openai"
model = "some-text"
input_per_million = 1.0
output_per_million = 4.0

[[price]]
provider = "openai"
model = "some-speech"
per_minute = 0.006
max_per_call = 0.05
"#;

/// Nothing here reaches the provider: the calls below have no key or no model.
#[sqlx::test]
async fn openai_without_a_key_or_a_model_is_silent_and_costs_nothing(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    let models = [
        ("AI_TEXT_MODEL", "some-text"),
        ("AI_SPEECH_MODEL", "some-speech"),
    ];
    for vars in [
        &models[..],
        &[("OPENAI_API_KEY", "sk-test")],
        // As the example file has them, before they are filled in.
        &[
            ("OPENAI_API_KEY", ""),
            ("AI_TEXT_MODEL", ""),
            ("AI_SPEECH_MODEL", ""),
        ],
    ] {
        let settings = openai_settings(vars);
        let ai = AiService::openai(pool.clone(), &settings, prices(OPENAI_PRICES)).unwrap();

        assert!(matches!(ask(&ai, user).await, Err(Error::AiSilent)));
        assert!(matches!(hear(&ai, user).await, Err(Error::AiSilent)));
    }
    assert!(rows(&pool, user).await.is_empty());
}

#[sqlx::test]
async fn an_openai_model_without_a_price_stops_the_start(pool: PgPool) {
    for (variable, name) in [("AI_TEXT_MODEL", "text"), ("AI_SPEECH_MODEL", "speech")] {
        let model = format!("unpriced-{name}");
        let settings = openai_settings(&[("OPENAI_API_KEY", "sk-test"), (variable, &model)]);

        let result = AiService::openai(pool.clone(), &settings, prices(OPENAI_PRICES));

        let why = result.map(|_| ()).unwrap_err().to_string();
        assert!(why.contains(&model), "{why}");
    }
    let settings = openai_settings(&[
        ("OPENAI_API_KEY", "sk-test"),
        ("AI_TEXT_MODEL", "some-text"),
        ("AI_SPEECH_MODEL", "some-speech"),
    ]);
    assert!(AiService::openai(pool, &settings, prices(OPENAI_PRICES)).is_ok());
}

#[test]
fn the_key_is_never_printed() {
    let settings = openai_settings(&[("OPENAI_API_KEY", "sk-test-secret")]);

    assert!(!format!("{settings:?}").contains("secret"));
}

/// `try_text` calls a model without a limit check or a record. It is for the
/// owner's own tool, and nothing the server runs may use it.
#[test]
fn only_the_owners_tool_calls_a_model_without_the_limits() {
    let mut folders = vec![std::path::PathBuf::from("src")];
    let mut users = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if std::fs::read_to_string(&path).unwrap().contains("try_text") {
                users.push(path.display().to_string());
            }
        }
    }
    users.sort();

    assert_eq!(users, ["src/bin/try_prompt.rs", "src/core/ai/mod.rs"]);
}

#[sqlx::test]
async fn the_fake_answers_a_card_and_a_transcript_of_its_own(pool: PgPool) {
    let (_, user) = common::user(&pool, "ada").await;
    let ai = service(&pool, &Fake::new());
    let card = async |prompt: &str| -> Result<Value, Error> {
        let text: String = ai.text(meta(user), prompt, &json!({})).await?;
        Ok(serde_json::from_str(&text).unwrap())
    };

    assert_eq!(card("ev").await.unwrap()["problem"], false);
    assert_eq!(card("a __problem__").await.unwrap()["problem"], true);
    assert!(matches!(card("__silent__").await, Err(Error::AiSilent)));
    assert_eq!(hear(&ai, user).await.unwrap(), "ev");
    let silent = ai.speech(voice(user), b"__silent__".to_vec(), "audio/webm", "");
    assert!(matches!(silent.await, Err(Error::AiSilent)));
}

#[tokio::test]
async fn a_reached_limit_is_answered_with_what_is_used_and_left() {
    let status = limits::LimitStatus {
        used_today: 50_000,
        left_today: 0,
        used_month: 60_000,
        left_month: 940_000,
        credits: 0,
        reached: Some(Period::Day),
    };

    let response = ApiError::from(Error::AiLimit(status)).into_response();

    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&body).unwrap(),
        json!({
            "error": "ai_limit",
            "used_today": 50_000,
            "left_today": 0,
            "used_month": 60_000,
            "left_month": 940_000,
            "credits": 0,
            "period": "day",
        })
    );
}

fn model(name: &str) -> ModelId {
    ModelId {
        provider: "fake".to_string(),
        model: name.to_string(),
    }
}

#[test]
fn a_cost_is_rounded_up_to_the_next_micro() {
    let prices = prices(
        r#"
        [[price]]
        provider = "fake"
        model = "a"
        input_per_million = 0.1
        output_per_million = 0.4
        per_minute = 0.006
        "#,
    );
    let cost = |usage| prices.cost_micros(&model("a"), &usage).unwrap();
    let tokens = |input, output| cost(Usage::Tokens { input, output });

    assert_eq!(tokens(0, 0), 0);
    assert_eq!(tokens(1, 0), 1);
    // Exactly 100 micros: no rounding error adds one.
    assert_eq!(tokens(1_000, 0), 100);
    assert_eq!(tokens(1_000, 1), 101);
    assert_eq!(cost(Usage::Seconds(10.0)), 1_000);
    assert_eq!(cost(Usage::Seconds(10.001)), 1_001);
    assert_eq!(prices.cost_micros(&model("b"), &Usage::Seconds(1.0)), None);
}

#[sqlx::test]
async fn a_model_without_a_price_stops_the_start(pool: PgPool) {
    let start = |text: bool, list: &str| {
        let fake = Arc::new(Fake::new());
        let text_model: Option<Arc<dyn TextModel>> = text.then(|| fake.clone() as _);
        let speech_model: Option<Arc<dyn SpeechModel>> = (!text).then_some(fake as _);
        AiService::new(pool.clone(), text_model, speech_model, prices(list)).map(|_| ())
    };
    let entry = |model: &str, fields: &str| {
        format!("[[price]]\nprovider = \"fake\"\nmodel = \"{model}\"\n{fields}")
    };
    let refused = |result: Result<(), Error>| result.unwrap_err().to_string();

    assert!(refused(start(true, "")).contains("fake-text"));
    assert!(refused(start(false, "")).contains("fake-speech"));
    // A price that leaves part of a call unpriced is no price.
    assert!(start(true, &entry("fake-text", "input_per_million = 1.0")).is_err());
    assert!(start(false, &entry("fake-speech", "per_minute = 1.0")).is_err());
    assert!(start(false, &entry("fake-speech", "max_per_call = 1.0")).is_err());
}

/// A text call's most comes from its tokens: a set figure could be lower, and
/// a call with no answer would then be recorded too low.
#[sqlx::test]
async fn a_text_model_cannot_be_given_a_most_per_call(pool: PgPool) {
    let list = prices(
        r#"
        [[price]]
        provider = "fake"
        model = "fake-text"
        input_per_million = 1.0
        output_per_million = 4.0
        max_per_call = 0.000001
        "#,
    );

    let result = AiService::new(pool, Some(Arc::new(Fake::new())), None, list);

    let why = result.map(|_| ()).unwrap_err().to_string();
    assert!(why.contains("max_per_call"), "{why}");
}

#[test]
fn a_price_list_that_cannot_be_trusted_is_not_read() {
    let entry = |fields: &str| format!("[[price]]\nprovider = \"a\"\nmodel = \"b\"\n{fields}\n");

    assert!(Prices::parse(&entry("input_per_million = -1.0")).is_err());
    assert!(Prices::parse(&entry("per_minute = nan")).is_err());
    assert!(Prices::parse(&entry("per_minit = 1.0")).is_err());
    assert!(Prices::parse(&(entry("") + &entry(""))).is_err());
    assert!(Prices::load("config/no-such-file.toml").is_err());
}

#[test]
fn the_price_list_of_the_repository_covers_the_fake() {
    let prices = Prices::load("config/prices.toml").unwrap();
    let usage = Usage::Tokens {
        input: 1,
        output: 1,
    };

    assert!(prices.cost_micros(&model("fake-text"), &usage).is_some());
    assert!(prices.max_cost_micros(&model("fake-speech"), 0).is_some());
    assert!(
        prices
            .cost_micros(&model("fake-speech"), &Usage::Seconds(1.0))
            .is_some()
    );
}

// The routes of the AI cards.

/// Every placeholder, so that a test sees what each was filled with.
const TEMPLATE: &str = "{{learning_language}};{{starting_language}};{{level}};{{focus}};\
    {{detail}};{{note}};{{input}};{{target}};{{current_card}};{{hints}}";

/// What a model was given.
#[derive(Debug, Default)]
struct Given {
    prompts: Vec<String>,
    /// Audio, type and hint.
    recordings: Vec<(String, String, String)>,
}

/// The fake, noting what it is given.
#[derive(Clone, Default)]
struct Spy {
    fake: Fake,
    given: Arc<Mutex<Given>>,
}

impl Spy {
    fn prompts(&self) -> Vec<String> {
        self.given.lock().unwrap().prompts.clone()
    }

    fn recordings(&self) -> Vec<(String, String, String)> {
        self.given.lock().unwrap().recordings.clone()
    }
}

#[async_trait]
impl TextModel for Spy {
    fn id(&self) -> ModelId {
        TextModel::id(&self.fake)
    }

    async fn complete(&self, prompt: &str, schema: &Value) -> Result<Reply, AiError> {
        self.given.lock().unwrap().prompts.push(prompt.to_string());
        self.fake.complete(prompt, schema).await
    }
}

#[async_trait]
impl SpeechModel for Spy {
    fn id(&self) -> ModelId {
        SpeechModel::id(&self.fake)
    }

    async fn transcribe(&self, audio: Vec<u8>, mime: &str, hint: &str) -> Result<Reply, AiError> {
        let text = String::from_utf8_lossy(&audio).into_owned();
        let recording = (text, mime.to_string(), hint.to_string());
        self.given.lock().unwrap().recordings.push(recording);
        self.fake.transcribe(audio, mime, hint).await
    }
}

/// A user with a Turkish deck for an Italian, at a server with a fake AI.
struct Learner {
    client: Client,
    user: Uuid,
    deck: String,
    spy: Spy,
}

impl Learner {
    fn path(&self, what: &str) -> String {
        format!("/api/decks/{}/ai/{what}", self.deck)
    }

    async fn card(&mut self, word: &str, sentence: &str) -> (StatusCode, Value) {
        let path = self.path("card");
        let body = json!({"word": word, "sentence": sentence});
        self.client.post(&path, body).await
    }

    async fn voice(&mut self, mime: &str, audio: &str) -> (StatusCode, Value) {
        let path = self.path("voice");
        self.client.post_audio(&path, mime, audio).await
    }

    async fn regenerate(&mut self, body: Value) -> (StatusCode, Value) {
        let path = self.path("regenerate");
        self.client.post(&path, body).await
    }
}

async fn make_deck(client: &mut Client, body: Value) -> String {
    let (status, made) = client.post("/api/decks", body).await;
    assert_eq!(status, 200, "{made}");
    made["id"].as_str().unwrap().to_string()
}

async fn learner(pool: &PgPool, name: &str) -> Learner {
    let (_, user) = common::user(pool, name).await;
    let spy = Spy::default();
    let ai = AiService::new(
        pool.clone(),
        Some(Arc::new(spy.clone())),
        Some(Arc::new(spy.clone())),
        prices(PRICES),
    )
    .unwrap();
    let mut client = Client::using(pool.clone(), ai);
    assert_eq!(client.log_in(name, common::PASSWORD).await.0, 200);
    let body = json!({"name": "Turkish", "learning": "tr", "starting": "it"});
    let deck = make_deck(&mut client, body).await;
    Learner {
        client,
        user,
        deck,
        spy,
    }
}

fn answered(reply: Value) -> Reply {
    Reply {
        text: reply.to_string(),
        usage: Usage::Tokens {
            input: 1_000,
            output: 500,
        },
    }
}

fn card_reply() -> Value {
    json!({
        "understood_word": " gelmek ",
        "from_sentence": false,
        "problem": false,
        "word": " gelmek\n",
        "translation": "venire ",
        "explanation": "\nDün gel-di-m.\n",
    })
}

fn error(code: &str) -> Value {
    json!({ "error": code })
}

/// Kind, subject and cost of each call.
async fn calls(pool: &PgPool, user: Uuid) -> Vec<(String, String, i64)> {
    rows(pool, user)
        .await
        .into_iter()
        .map(|row| (row.0, row.3, row.4))
        .collect()
}

fn call(kind: &str, subject: &str, cost: i64) -> (String, String, i64) {
    (kind.to_string(), subject.to_string(), cost)
}

#[sqlx::test]
async fn a_word_with_or_without_a_sentence_makes_a_draft(pool: PgPool) {
    let mut ada = learner(&pool, "ada").await;
    prompts::upload(&pool, TEMPLATE.as_bytes()).await.unwrap();
    // What was given, then what the prompt says of it and whether a sentence
    // was given. The reply claims the opposite: it has no say.
    let cases = [
        (" gelmek ", "  ", "gelmek;", "gelmek", false),
        (
            "gelmk",
            "Dün geldim.",
            "Dün geldim.;gelmk",
            "Dün geldim.",
            true,
        ),
    ];

    for (word, sentence, said, _, from_sentence) in cases {
        let mut reply = card_reply();
        reply["from_sentence"] = json!(!from_sentence);
        ada.spy.fake.script(Ok(answered(reply)));

        let answer = ada.card(word, sentence).await;

        let draft = json!({
            "word": "gelmek",
            "translation": "venire",
            "explanation": "Dün gel-di-m.",
            "understood_word": "gelmek",
            "from_sentence": from_sentence,
        });
        assert_eq!(answer, (StatusCode::OK, draft), "{word}/{sentence}");
        let prompt = ada.spy.prompts().pop().unwrap();
        assert_eq!(prompt, format!("Turkish;Italian;B1;;normal;;{said};;"));
    }
    let expected = cases.map(|case| call("new_card", case.3, REPLY_COST));
    assert_eq!(calls(&pool, ada.user).await, expected);
}

#[sqlx::test]
async fn the_settings_of_the_deck_and_the_languages_of_its_top_deck_are_asked(pool: PgPool) {
    let mut ada = learner(&pool, "ada").await;
    let body = json!({"name": "Verbs", "parent_id": ada.deck});
    let sub = make_deck(&mut ada.client, body).await;
    let settings = json!({
        "new_per_day": 1, "reviews_per_day": 1, "retention_percent": 90, "learning_steps": [1],
        "relearning_step": 1, "max_interval_years": 1, "level": "C1", "focus": "cooking",
        "detail": "detailed", "ai_note": "no slang",
    });
    let path = format!("/api/decks/{sub}/settings");
    assert_eq!(ada.client.put(&path, settings).await.0, 200);
    ada.deck = sub;

    // The standard prompt, without an upload.
    assert_eq!(ada.card("gelmek", "").await.0, 200);
    let prompt = ada.spy.prompts().pop().unwrap();
    for line in [
        "a person learning Turkish whose own language is Italian.",
        "What the learner typed or said: gelmek\n",
        "Level: C1\n",
        "Focus on: cooking\n",
        "Detail of the explanation: detailed\n",
        "Note from the learner: no slang\n",
    ] {
        assert!(prompt.contains(line), "{line}: {prompt}");
    }
    let deck: Uuid = sqlx::query_scalar("select deck_id from ai_costs where user_id = $1")
        .bind(ada.user)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(deck.to_string(), ada.deck);
}

#[sqlx::test]
async fn the_instructions_of_the_learning_language_are_asked(pool: PgPool) {
    let mut ada = learner(&pool, "ada").await;
    prompts::upload(&pool, b"A card.\n{{language_instructions}}\nEnd.")
        .await
        .unwrap();
    prompts::set_instructions(&pool, "tr", "Give the aorist.")
        .await
        .unwrap();
    // Those of another language stay out, also of the one explained in.
    prompts::set_instructions(&pool, "it", "Not this.")
        .await
        .unwrap();
    ada.spy.fake.script(Ok(answered(card_reply())));

    assert_eq!(ada.card("gelmek", "").await.0, StatusCode::OK);

    let prompt = ada.spy.prompts().pop().unwrap();
    assert_eq!(prompt, "A card.\nGive the aorist.\nEnd.");
}

#[sqlx::test]
async fn a_problem_with_the_word_says_what_was_given(pool: PgPool) {
    let mut ada = learner(&pool, "ada").await;

    for (word, sentence, heard) in [
        (" __problem__ ", "", "__problem__"),
        ("gelmk", "A __problem__.", "gelmk"),
    ] {
        let answer = ada.card(word, sentence).await;

        let body = json!({"error": "word_problem", "heard": heard});
        assert_eq!(answer, (StatusCode::UNPROCESSABLE_ENTITY, body));
    }
    // Both were asked, and both are paid.
    let costs = costs(&pool, ada.user).await;
    assert_eq!(costs.len(), 2);
    assert!(costs.iter().all(|&cost| cost > 0), "{costs:?}");
}

#[sqlx::test]
async fn a_reply_without_a_card_is_no_answer_and_is_paid(pool: PgPool) {
    let mut ada = learner(&pool, "ada").await;
    let with = |field: &str, value: Value| {
        let mut reply = card_reply();
        reply[field] = value;
        reply.to_string()
    };
    let replies = [
        String::new(),
        "not JSON".to_string(),
        "{}".to_string(),
        with("problem", json!("no")),
        with("word", json!("  ")),
        with("translation", json!("")),
    ];

    for text in &replies {
        let mut reply = answered(json!({}));
        reply.text = text.clone();
        ada.spy.fake.script(Ok(reply));

        let answer = ada.card("gelmek", "").await;

        assert_eq!(
            answer,
            (StatusCode::BAD_GATEWAY, error("ai_silent")),
            "{text}"
        );
    }
    let expected = vec![REPLY_COST; replies.len()];
    assert_eq!(costs(&pool, ada.user).await, expected);
}

#[sqlx::test]
async fn a_request_that_says_nothing_or_too_much_is_not_asked(pool: PgPool) {
    let mut ada = learner(&pool, "ada").await;
    let word = "ü".repeat(100);
    let sentence = "ş".repeat(500);
    let empty = (StatusCode::BAD_REQUEST, error("empty_fields"));
    let refused = (StatusCode::BAD_REQUEST, error("failed"));

    assert_eq!(ada.card("", "").await, empty);
    assert_eq!(ada.card(" ", " \n ").await, empty);
    // A sentence does not stand in for the word.
    assert_eq!(ada.card("", "Dün geldim.").await, empty);
    assert_eq!(ada.card("  ", "Dün geldim.").await, empty);
    assert_eq!(ada.card(&format!("{word}a"), "").await, refused);
    assert_eq!(ada.card("ev", &format!("{sentence}a")).await, refused);
    assert_eq!(ada.card(&format!("{word}a"), "Dün geldim.").await, refused);
    assert_eq!(ada.spy.fake.calls(), 0);
    assert_eq!(costs(&pool, ada.user).await, [0i64; 0]);

    // As long as allowed, the spaces around them not counted.
    let answer = ada
        .card(&format!(" {word} "), &format!(" {sentence} "))
        .await;
    assert_eq!(answer.0, 200, "{}", answer.1);
}

#[sqlx::test]
async fn a_recording_is_only_written_down(pool: PgPool) {
    let mut ada = learner(&pool, "ada").await;

    for (mime, kind) in [
        ("audio/mp4", "audio/mp4"),
        ("audio/webm;codecs=opus", "audio/webm"),
    ] {
        ada.spy.fake.script(Ok(Reply {
            text: " gelmek \n".to_string(),
            usage: Usage::Seconds(10.5),
        }));

        let answer = ada.voice(mime, "sound").await;

        assert_eq!(answer, (StatusCode::OK, json!({"heard": "gelmek"})));
        let (audio, passed, hint) = ada.spy.recordings().pop().unwrap();
        assert_eq!((audio.as_str(), passed.as_str()), ("sound", kind));
        assert!(
            hint.contains("Turkish") && hint.contains("Italian"),
            "{hint}"
        );
    }
    // No card is asked for.
    assert!(ada.spy.prompts().is_empty());
    let row = call("transcription", " gelmek \n", 1_050);
    assert_eq!(calls(&pool, ada.user).await, [row.clone(), row]);
}

#[sqlx::test]
async fn a_recording_in_which_nothing_is_heard_is_said_so(pool: PgPool) {
    let mut ada = learner(&pool, "ada").await;
    ada.spy.fake.script(Ok(Reply {
        text: " \n".to_string(),
        usage: Usage::Seconds(10.5),
    }));

    let answer = ada.voice("audio/webm", "sound").await;

    assert_eq!(answer, (StatusCode::BAD_REQUEST, error("nothing_heard")));
    assert_eq!(costs(&pool, ada.user).await, [1_050]);
}

#[sqlx::test]
async fn a_recording_that_cannot_be_taken_is_not_sent(pool: PgPool) {
    const MOST: usize = 2 * 1024 * 1024;
    let mut ada = learner(&pool, "ada").await;
    let refused = (StatusCode::BAD_REQUEST, error("failed"));

    for mime in ["audio/ogg", "video/webm", "text/plain", ""] {
        assert_eq!(ada.voice(mime, "sound").await, refused, "{mime}");
    }
    let big = "a".repeat(MOST);
    assert_eq!(ada.voice("audio/webm", &big).await, refused);
    assert_eq!(ada.voice("audio/webm", "").await, refused, "empty");
    // Not multipart, and multipart without the recording.
    let path = ada.path("voice");
    assert_eq!(ada.client.post(&path, json!({})).await, refused);
    let other = "--b\r\nContent-Disposition: form-data; name=\"other\"\r\n\r\nx\r\n--b--\r\n";
    let form = Some("multipart/form-data; boundary=b");
    let response = ada
        .client
        .send_raw(Method::POST, &path, form, other.to_string())
        .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(ada.spy.fake.calls(), 0);
    assert_eq!(costs(&pool, ada.user).await, [0i64; 0]);

    // The limit is of the whole request, so a little less goes through.
    let answer = ada.voice("audio/webm", &"a".repeat(MOST - 1024)).await;
    assert_eq!(answer.0, 200, "{}", answer.1);
}

#[sqlx::test]
async fn a_regeneration_sends_the_card_and_the_hints(pool: PgPool) {
    let mut ada = learner(&pool, "ada").await;
    prompts::upload(&pool, TEMPLATE.as_bytes()).await.unwrap();
    ada.spy.fake.script(Ok(answered(card_reply())));
    let body = json!({
        "word": " gelmek ", "translation": "arrivare",
        "explanation": "Geldim.\nSono arrivato.", "hints": " shorter ",
    });

    let answer = ada.regenerate(body).await;

    let draft = json!({
        "word": "gelmek",
        "translation": "venire",
        "explanation": "Dün gel-di-m.",
        "understood_word": "gelmek",
        "from_sentence": false,
    });
    assert_eq!(answer, (StatusCode::OK, draft));
    let card = "Word: gelmek\nTranslation: arrivare\nExplanation:\nGeldim.\nSono arrivato.";
    assert_eq!(
        ada.spy.prompts(),
        [format!(
            "Turkish;Italian;B1;;normal;;gelmek;;{card};shorter"
        )]
    );
    assert_eq!(
        calls(&pool, ada.user).await,
        [call("regeneration", "gelmek", REPLY_COST)]
    );
    let notes: i64 = sqlx::query_scalar("select count(*) from notes")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(notes, 0);
}

#[sqlx::test]
async fn a_regeneration_of_too_much_or_of_no_word_is_not_asked(pool: PgPool) {
    let mut ada = learner(&pool, "ada").await;
    let fields = json!({"word": "ev", "translation": "casa", "explanation": ""});
    let with = |field: &str, value: String| {
        let mut body = fields.clone();
        body[field] = json!(value);
        body
    };
    let refused = (StatusCode::BAD_REQUEST, error("failed"));

    let answer = ada.regenerate(with("word", " ".to_string())).await;
    assert_eq!(answer, (StatusCode::BAD_REQUEST, error("empty_fields")));
    assert_eq!(
        ada.regenerate(with("hints", "ü".repeat(501))).await,
        refused
    );
    for field in ["word", "translation", "explanation"] {
        let answer = ada.regenerate(with(field, "ü".repeat(10_001))).await;
        assert_eq!(answer, refused, "{field}");
    }
    assert_eq!(ada.spy.fake.calls(), 0);
    assert_eq!(costs(&pool, ada.user).await, [0i64; 0]);

    // As long as allowed; the hints may be left out.
    assert_eq!(ada.regenerate(with("hints", "ü".repeat(500))).await.0, 200);
    let long = with("explanation", "ü".repeat(10_000));
    assert_eq!(ada.regenerate(long).await.0, 200);
    assert_eq!(ada.regenerate(fields.clone()).await.0, 200);
}

#[sqlx::test]
async fn a_regeneration_lists_the_earlier_messages_before_the_new_one(pool: PgPool) {
    let mut ada = learner(&pool, "ada").await;
    prompts::upload(&pool, b"{{hints}}").await.unwrap();
    let body = json!({
        "word": "ev", "translation": "casa", "explanation": "",
        "earlier": [" shorter ", "", "in the past"], "hints": "even shorter",
    });

    assert_eq!(ada.regenerate(body).await.0, 200);

    assert_eq!(
        ada.spy.prompts(),
        [
            "Earlier requests, already in the current card:\n- shorter\n- in the past\n\
          Asked now: even shorter"
        ]
    );
}

#[sqlx::test]
async fn too_many_or_too_long_earlier_messages_are_not_asked(pool: PgPool) {
    let mut ada = learner(&pool, "ada").await;
    let with = |earlier: Vec<String>| json!({"word": "ev", "translation": "casa", "explanation": "", "earlier": earlier});
    let refused = (StatusCode::BAD_REQUEST, error("failed"));
    let short = "a".to_string();

    assert_eq!(ada.regenerate(with(vec![short.clone(); 11])).await, refused);
    assert_eq!(ada.regenerate(with(vec!["ü".repeat(501)])).await, refused);
    assert_eq!(ada.spy.fake.calls(), 0);

    assert_eq!(ada.regenerate(with(vec![short; 10])).await.0, 200);
    assert_eq!(ada.regenerate(with(vec!["ü".repeat(500)])).await.0, 200);
}

#[sqlx::test]
async fn a_reached_limit_stops_every_route(pool: PgPool) {
    let mut ada = learner(&pool, "ada").await;
    spend(&pool, ada.user, 50_000, Utc::now()).await;
    let fields = json!({"word": "ev", "translation": "casa", "explanation": ""});

    let answers = [
        ada.card("ev", "").await,
        ada.voice("audio/webm", "sound").await,
        ada.regenerate(fields).await,
    ];

    for (status, body) in answers {
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{body}");
        assert_eq!(body["error"], "ai_limit");
        assert_eq!(body["period"], "day");
    }
    assert_eq!(ada.spy.fake.calls(), 0);
    assert_eq!(costs(&pool, ada.user).await, [50_000]);
}

#[sqlx::test]
async fn another_users_deck_is_not_asked_about(pool: PgPool) {
    let ada = learner(&pool, "ada").await;
    let mut bob = learner(&pool, "bob").await;
    bob.deck = ada.deck.clone();
    let fields = json!({"word": "ev", "translation": "casa", "explanation": ""});

    let answers = [
        bob.card("ev", "").await,
        bob.voice("audio/webm", "sound").await,
        bob.regenerate(fields).await,
    ];

    for answer in answers {
        assert_eq!(answer, (StatusCode::NOT_FOUND, error("not_found")));
    }
    assert_eq!(bob.spy.fake.calls(), 0);
    assert_eq!(costs(&pool, ada.user).await, [0i64; 0]);
    assert_eq!(costs(&pool, bob.user).await, [0i64; 0]);
}

/// Gives the user credits that never expire.
async fn give(pool: &PgPool, user: Uuid, micros: i64) -> Uuid {
    credits::add(pool, user, micros, None, "", Utc::now())
        .await
        .unwrap()
}

/// A user whose free allowance is `monthly`, with `micros` of credits.
async fn with_credits(pool: &PgPool, monthly: i64, micros: i64) -> (Uuid, Uuid) {
    let (_, id) = common::user(pool, "anna").await;
    sqlx::query("update users set monthly_limit_micros = $2 where id = $1")
        .bind(id)
        .bind(monthly)
        .execute(pool)
        .await
        .unwrap();
    (id, give(pool, id, micros).await)
}

async fn credits_left(pool: &PgPool, user: Uuid) -> i64 {
    limits::status(pool, user, Utc::now())
        .await
        .unwrap()
        .credits
}

#[sqlx::test]
async fn credits_pay_what_the_allowance_does_not(pool: PgPool) {
    // 80_000 a month is 4_000 a day. A call reserves 6_006 and costs 3_000.
    let (user, _) = with_credits(&pool, 80_000, 10_000).await;
    let fake = Fake::new();
    let ai = service(&pool, &fake);
    for expected in [(3_000, 1_000, 10_000), (4_000, 0, 8_000), (4_000, 0, 5_000)] {
        fake.script(Ok(reply()));
        ask(&ai, user).await.unwrap();
        let now = limits::status(&pool, user, Utc::now()).await.unwrap();
        assert_eq!((now.used_today, now.left_today, now.credits), expected);
        assert_eq!(now.reached, None);
    }
}

#[sqlx::test]
async fn a_call_dearer_than_the_credits_runs_and_leaves_none(pool: PgPool) {
    let (user, _) = with_credits(&pool, 0, 1_000).await;
    let fake = Fake::new();
    let ai = service(&pool, &fake);
    fake.script(Ok(reply()));
    ask(&ai, user).await.unwrap();
    assert_eq!(credits_left(&pool, user).await, 0);
    assert!(matches!(ask(&ai, user).await, Err(Error::AiLimit(_))));
}

#[sqlx::test]
async fn a_refused_call_gives_its_credits_back(pool: PgPool) {
    let (user, _) = with_credits(&pool, 0, 10_000).await;
    let fake = Fake::new();
    fake.script(Err(AiError::Refused("no".to_string())));
    assert!(ask(&service(&pool, &fake), user).await.is_err());
    assert_eq!(credits_left(&pool, user).await, 10_000);
}

#[sqlx::test]
async fn a_call_without_answer_keeps_what_it_reserved(pool: PgPool) {
    let (user, _) = with_credits(&pool, 0, 10_000).await;
    let fake = Fake::new();
    fake.script(Err(AiError::NoAnswer("no".to_string())));
    assert!(ask(&service(&pool, &fake), user).await.is_err());
    assert_eq!(credits_left(&pool, user).await, 10_000 - TEXT_MAX);
}

#[sqlx::test]
async fn a_top_up_removed_during_a_call_does_not_stop_it(pool: PgPool) {
    let (user, topup) = with_credits(&pool, 0, 10_000).await;
    let fake = Fake::new();
    fake.script(Ok(reply()));
    fake.set_delay(Duration::from_millis(500));
    let ai = service(&pool, &fake);
    let call = tokio::spawn(async move { ask(&ai, user).await });
    while fake.calls() == 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    credits::remove(&pool, user, topup, Utc::now())
        .await
        .unwrap();
    assert_eq!(call.await.unwrap().unwrap(), "hello");
}
