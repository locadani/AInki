mod common;

use std::sync::atomic::{AtomicU64, Ordering};

use anki::core::{
    Error, decks, notes,
    scheduler::Rating,
    study::{self, Counts, StudyCard},
};
use axum::http::StatusCode;
use chrono::{DateTime, TimeDelta, Utc};
use common::{Client, blocked, user};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const DAY: i64 = 24 * 60 * 60;

/// The moment these tests study at: their users are in UTC, so the study day
/// began at 04:00.
fn now() -> DateTime<Utc> {
    at("2026-12-14T10:00:00Z")
}

fn at(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

fn after(minutes: i64) -> DateTime<Utc> {
    now() + TimeDelta::minutes(minutes)
}

fn counts_of(new: i64, learn: i64, due: i64) -> Counts {
    Counts { new, learn, due }
}

async fn deck(pool: &PgPool, user_id: Uuid, name: &str, parent: Option<Uuid>) -> Uuid {
    let code = |code: &str| parent.is_none().then(|| code.to_string());
    let new = decks::NewDeck {
        name: name.to_string(),
        parent_id: parent,
        learning: code("tr"),
        starting: code("it"),
        settings: None,
    };
    decks::create(pool, user_id, new).await.unwrap()
}

/// Changes some of the deck's settings.
async fn set(pool: &PgPool, user_id: Uuid, deck: Uuid, change: impl FnOnce(&mut decks::Settings)) {
    let mut settings = decks::settings(pool, user_id, deck).await.unwrap();
    change(&mut settings);
    decks::save_settings(pool, user_id, deck, settings)
        .await
        .unwrap();
}

/// Writes notes into the deck; each makes two cards. Returns their ids.
async fn add_notes(pool: &PgPool, user_id: Uuid, deck: Uuid, count: usize) -> Vec<Uuid> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut ids = Vec::new();
    for _ in 0..count {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let id = Uuid::from_u128(n.into());
        let fields = notes::Fields {
            word: format!("w{n}"),
            translation: format!("t{n}"),
            explanation: format!("e{n}"),
        };
        notes::create(pool, user_id, deck, id, &fields)
            .await
            .unwrap();
        ids.push(id);
    }
    ids
}

/// A note of which only the Word to Translation card is left.
async fn one_card(pool: &PgPool, user_id: Uuid, deck: Uuid) -> Uuid {
    let note = add_notes(pool, user_id, deck, 1).await[0];
    sqlx::query(
        "update cards c set deleted_at = now() from card_layouts l
         where l.id = c.layout_id and l.position = 2 and c.note_id = $1",
    )
    .bind(note)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query_scalar("select id from cards where note_id = $1 and deleted_at is null")
        .bind(note)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn counts(pool: &PgPool, user_id: Uuid, deck: Uuid, now: DateTime<Utc>) -> Counts {
    study::counts(pool, user_id, now).await.unwrap()[&deck]
}

async fn next(pool: &PgPool, user_id: Uuid, deck: Uuid, now: DateTime<Utc>) -> Option<StudyCard> {
    study::next_card(pool, user_id, deck, now).await.unwrap()
}

async fn rate(pool: &PgPool, user_id: Uuid, card: &StudyCard, rating: Rating, now: DateTime<Utc>) {
    study::rate(pool, user_id, card.card_id, rating, card.seen, now)
        .await
        .unwrap();
}

/// Rates cards until the deck has none left, and returns them.
async fn study_all(
    pool: &PgPool,
    user_id: Uuid,
    deck: Uuid,
    rating: Rating,
    now: DateTime<Utc>,
) -> Vec<Uuid> {
    let mut seen = Vec::new();
    while let Some(card) = next(pool, user_id, deck, now).await {
        rate(pool, user_id, &card, rating, now).await;
        seen.push(card.card_id);
        assert!(seen.len() <= 100, "the queue does not end");
    }
    seen
}

/// Turns a card into a review card that was due at `due`.
async fn make_review(pool: &PgPool, card: Uuid, due: DateTime<Utc>) {
    sqlx::query(
        "update cards set state = 'review', due_at = $2, stability = 10, difficulty = 5,
             last_review_at = $2 - interval '10 days'
         where id = $1",
    )
    .bind(card)
    .bind(due)
    .execute(pool)
    .await
    .unwrap();
}

async fn reviews(pool: &PgPool) -> i64 {
    sqlx::query_scalar("select count(*) from reviews")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn the_daily_limit_holds_until_the_next_day(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    add_notes(&pool, a, turkish, 15).await;
    assert_eq!(counts(&pool, a, turkish, now()).await, counts_of(20, 0, 0));

    let studied = study_all(&pool, a, turkish, Rating::Easy, now()).await;

    assert_eq!(studied.len(), 20);
    assert_eq!(counts(&pool, a, turkish, now()).await, counts_of(0, 0, 0));
    // The day ends at 04:00, not at midnight.
    let before = at("2026-12-15T03:59:00Z");
    assert_eq!(counts(&pool, a, turkish, before).await.new, 0);
    let next_day = at("2026-12-15T04:00:00Z");
    assert_eq!(counts(&pool, a, turkish, next_day).await.new, 10);
}

#[sqlx::test]
async fn each_deck_counts_as_if_it_were_the_one_opened(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    let verbs = deck(&pool, a, "Verbs", Some(turkish)).await;
    set(&pool, a, turkish, |s| s.new_per_day = 5).await;
    set(&pool, a, verbs, |s| s.new_per_day = 3).await;
    add_notes(&pool, a, verbs, 5).await;
    add_notes(&pool, a, turkish, 5).await;

    assert_eq!(counts(&pool, a, turkish, now()).await.new, 5);
    assert_eq!(counts(&pool, a, verbs, now()).await.new, 3);
    // The parent's limit does not count in the subdeck.
    set(&pool, a, turkish, |s| s.new_per_day = 1).await;
    assert_eq!(counts(&pool, a, turkish, now()).await.new, 1);
    assert_eq!(counts(&pool, a, verbs, now()).await.new, 3);
    assert_eq!(
        study_all(&pool, a, verbs, Rating::Easy, now()).await.len(),
        3
    );
}

#[sqlx::test]
async fn studying_a_parent_keeps_to_the_limit_of_each_subdeck(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    let verbs = deck(&pool, a, "Verbs", Some(turkish)).await;
    set(&pool, a, turkish, |s| s.new_per_day = 5).await;
    set(&pool, a, verbs, |s| s.new_per_day = 3).await;
    // The subdeck's cards are the oldest, so they are the first in line.
    add_notes(&pool, a, verbs, 5).await;
    add_notes(&pool, a, turkish, 5).await;

    let studied = study_all(&pool, a, turkish, Rating::Easy, now()).await;

    let from_verbs: i64 = sqlx::query_scalar(
        "select count(*) from cards c join notes n on n.id = c.note_id
         where c.id = any($1) and n.deck_id = $2",
    )
    .bind(&studied)
    .bind(verbs)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((studied.len(), from_verbs), (5, 3));
}

#[sqlx::test]
async fn without_reviews_there_are_no_new_cards_either(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    add_notes(&pool, a, turkish, 3).await;
    set(&pool, a, turkish, |s| s.reviews_per_day = 0).await;

    assert_eq!(counts(&pool, a, turkish, now()).await, counts_of(0, 0, 0));
    assert!(next(&pool, a, turkish, now()).await.is_none());
}

#[sqlx::test]
async fn due_reviews_and_new_cards_share_the_review_limit(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    for due in ["2026-12-13T04:00:00Z", "2026-12-14T04:00:00Z"] {
        let card = one_card(&pool, a, turkish).await;
        make_review(&pool, card, at(due)).await;
    }
    // Due tomorrow, so not yet.
    let card = one_card(&pool, a, turkish).await;
    make_review(&pool, card, at("2026-12-15T04:00:00Z")).await;
    add_notes(&pool, a, turkish, 3).await;

    assert_eq!(counts(&pool, a, turkish, now()).await, counts_of(6, 0, 2));
    set(&pool, a, turkish, |s| s.reviews_per_day = 5).await;
    assert_eq!(counts(&pool, a, turkish, now()).await, counts_of(3, 0, 2));
    assert_eq!(
        study_all(&pool, a, turkish, Rating::Easy, now())
            .await
            .len(),
        5
    );
    assert_eq!(counts(&pool, a, turkish, now()).await, counts_of(0, 0, 0));
}

#[sqlx::test]
async fn new_cards_use_up_the_review_limit(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    set(&pool, a, turkish, |s| s.reviews_per_day = 5).await;
    add_notes(&pool, a, turkish, 4).await;

    let studied = study_all(&pool, a, turkish, Rating::Easy, now()).await;

    assert_eq!(studied.len(), 5);
    assert_eq!(counts(&pool, a, turkish, now()).await, counts_of(0, 0, 0));
}

#[sqlx::test]
async fn a_card_that_comes_back_soon_is_shown_again(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    let only = one_card(&pool, a, turkish).await;

    let card = next(&pool, a, turkish, now()).await.unwrap();
    rate(&pool, a, &card, Rating::Good, now()).await;

    assert_eq!(counts(&pool, a, turkish, now()).await, counts_of(0, 1, 0));
    let again = next(&pool, a, turkish, now()).await.unwrap();
    assert_eq!(again.card_id, only);
    assert_eq!(again.seen, Some(now()));
    rate(&pool, a, &again, Rating::Easy, now()).await;
    assert!(next(&pool, a, turkish, now()).await.is_none());
    assert_eq!(counts(&pool, a, turkish, now()).await, counts_of(0, 0, 0));
}

#[sqlx::test]
async fn a_learning_card_comes_first_once_due_and_last_before_that(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    set(&pool, a, turkish, |s| s.learning_steps = vec![15, 30]).await;
    let first = one_card(&pool, a, turkish).await;
    let second = one_card(&pool, a, turkish).await;

    let card = next(&pool, a, turkish, now()).await.unwrap();
    assert_eq!(card.card_id, first);
    rate(&pool, a, &card, Rating::Again, now()).await;

    // Not due yet, so the new card goes first; due, it goes before it.
    let early = next(&pool, a, turkish, after(14)).await.unwrap();
    assert_eq!(early.card_id, second);
    let due = next(&pool, a, turkish, after(15)).await.unwrap();
    assert_eq!(due.card_id, first);
}

#[sqlx::test]
async fn a_learning_card_more_than_twenty_minutes_away_waits(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    set(&pool, a, turkish, |s| s.learning_steps = vec![30]).await;
    one_card(&pool, a, turkish).await;
    let card = next(&pool, a, turkish, now()).await.unwrap();
    rate(&pool, a, &card, Rating::Again, now()).await;

    assert!(next(&pool, a, turkish, after(9)).await.is_none());
    assert!(next(&pool, a, turkish, after(10)).await.is_some());
    // It is still counted: it comes back today.
    assert_eq!(counts(&pool, a, turkish, now()).await, counts_of(0, 1, 0));
}

#[sqlx::test]
async fn a_card_shows_its_sides_and_when_each_rating_brings_it_back(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    add_notes(&pool, a, turkish, 2).await;
    let words: Vec<String> =
        sqlx::query_scalar("select substr(fields->>'Word', 2) from notes order by created_at, id")
            .fetch_all(&pool)
            .await
            .unwrap();
    let [first, second] = [&words[0], &words[1]];

    let card = next(&pool, a, turkish, now()).await.unwrap();

    assert_eq!(card.front, [format!("w{first}")]);
    assert_eq!(card.back, [format!("t{first}"), format!("e{first}")]);
    assert_eq!(card.seen, None);
    assert_eq!(card.previews[..3], [60, 330, 600]);
    // Days are whole ones, however late in the day it is.
    assert!(card.previews[3] >= DAY && card.previews[3] % DAY == 0);

    // A note's reverse card would give its answer away if it came right after:
    // every Word to Translation card goes first.
    rate(&pool, a, &card, Rating::Easy, now()).await;
    let card = next(&pool, a, turkish, now()).await.unwrap();
    assert_eq!(card.front, [format!("w{second}")]);
    rate(&pool, a, &card, Rating::Easy, now()).await;
    let back = next(&pool, a, turkish, now()).await.unwrap();
    assert_eq!(back.front, [format!("t{first}")]);
    assert_eq!(back.back, [format!("w{first}"), format!("e{first}")]);
    rate(&pool, a, &back, Rating::Easy, now()).await;
    let back = next(&pool, a, turkish, now()).await.unwrap();
    assert_eq!(back.front, [format!("t{second}")]);
}

#[sqlx::test]
async fn a_card_follows_the_settings_of_its_own_deck(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    let verbs = deck(&pool, a, "Verbs", Some(turkish)).await;
    set(&pool, a, verbs, |s| s.learning_steps = vec![5]).await;
    one_card(&pool, a, verbs).await;

    let card = next(&pool, a, turkish, now()).await.unwrap();

    assert_eq!(card.previews[0], 5 * 60);
    rate(&pool, a, &card, Rating::Again, now()).await;
    let due: DateTime<Utc> = sqlx::query_scalar("select due_at from cards where id = $1")
        .bind(card.card_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(due, after(5));
}

#[sqlx::test]
async fn a_rating_is_stored_once(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    one_card(&pool, a, turkish).await;
    let card = next(&pool, a, turkish, now()).await.unwrap();

    rate(&pool, a, &card, Rating::Good, now()).await;
    let twice = study::rate(&pool, a, card.card_id, Rating::Good, card.seen, after(1)).await;

    assert!(matches!(twice, Err(Error::Stale)), "{twice:?}");
    let stored: (i16, String, DateTime<Utc>) =
        sqlx::query_as("select rating, state_before, reviewed_at from reviews")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored, (3, "new".to_string(), now()));
    let schedule: (String, i32, DateTime<Utc>, DateTime<Utc>, bool) = sqlx::query_as(
        "select state, step, due_at, last_review_at,
             stability is not null and difficulty is not null
         from cards where id = $1",
    )
    .bind(card.card_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        schedule,
        ("learning".to_string(), 1, after(10), now(), true)
    );
}

#[sqlx::test]
async fn a_rating_tapped_twice_at_once_gives_one_review(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    let card = one_card(&pool, a, turkish).await;

    // Holds the first rating back halfway.
    let mut hold = pool.begin().await.unwrap();
    sqlx::query("lock table reviews in exclusive mode")
        .execute(&mut *hold)
        .await
        .unwrap();
    let tap =
        |pool: PgPool| async move { study::rate(&pool, a, card, Rating::Good, None, now()).await };
    let first = tokio::spawn(tap(pool.clone()));
    blocked(&pool, 1).await;
    let second = tokio::spawn(tap(pool.clone()));
    blocked(&pool, 2).await;
    hold.commit().await.unwrap();

    first.await.unwrap().unwrap();
    let second = second.await.unwrap();
    assert!(matches!(second, Err(Error::Stale)), "{second:?}");
    assert_eq!(reviews(&pool).await, 1);
}

#[sqlx::test]
async fn a_card_being_deleted_is_not_reviewed(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    let card = one_card(&pool, a, turkish).await;

    let mut hold = pool.begin().await.unwrap();
    sqlx::query("update cards set deleted_at = now() where id = $1")
        .bind(card)
        .execute(&mut *hold)
        .await
        .unwrap();
    let other = pool.clone();
    let rating =
        tokio::spawn(async move { study::rate(&other, a, card, Rating::Good, None, now()).await });
    blocked(&pool, 1).await;
    hold.commit().await.unwrap();

    let rated = rating.await.unwrap();
    assert!(matches!(rated, Err(Error::NotFound)), "{rated:?}");
    assert_eq!(reviews(&pool).await, 0);
}

#[sqlx::test]
async fn what_is_deleted_is_not_studied(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    let verbs = deck(&pool, a, "Verbs", Some(turkish)).await;
    let note = add_notes(&pool, a, turkish, 1).await[0];
    let card = next(&pool, a, turkish, now()).await.unwrap();
    let inside = one_card(&pool, a, verbs).await;

    notes::delete(&pool, a, note).await.unwrap();

    assert_eq!(counts(&pool, a, turkish, now()).await, counts_of(1, 0, 0));
    assert_eq!(
        next(&pool, a, turkish, now()).await.unwrap().card_id,
        inside
    );
    let rated = study::rate(&pool, a, card.card_id, Rating::Good, None, now()).await;
    assert!(matches!(rated, Err(Error::NotFound)), "{rated:?}");

    decks::delete(&pool, a, verbs).await.unwrap();

    assert_eq!(counts(&pool, a, turkish, now()).await, counts_of(0, 0, 0));
    assert!(next(&pool, a, turkish, now()).await.is_none());
    let rated = study::rate(&pool, a, inside, Rating::Good, None, now()).await;
    assert!(matches!(rated, Err(Error::NotFound)), "{rated:?}");
    let gone = study::next_card(&pool, a, verbs, now()).await;
    assert!(matches!(gone, Err(Error::NotFound)), "{gone:?}");
    assert_eq!(reviews(&pool).await, 0);
}

#[sqlx::test]
async fn the_day_start_decides_which_reviews_are_todays(pool: PgPool) {
    let (mut client, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    set(&pool, a, turkish, |s| s.new_per_day = 1).await;
    add_notes(&pool, a, turkish, 1).await;
    study_all(&pool, a, turkish, Rating::Easy, at("2026-12-14T05:00:00Z")).await;
    let later = at("2026-12-14T07:00:00Z");
    assert_eq!(counts(&pool, a, turkish, later).await.new, 0);

    let change = json!({"day_start_hour": 6});
    assert_eq!(client.patch("/api/me", change).await.0, 200);

    assert_eq!(counts(&pool, a, turkish, later).await.new, 1);
}

#[sqlx::test]
async fn the_day_is_that_of_the_users_time_zone(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    set(&pool, a, turkish, |s| s.new_per_day = 1).await;
    add_notes(&pool, a, turkish, 1).await;
    study_all(&pool, a, turkish, Rating::Easy, now()).await;
    sqlx::query("update users set time_zone = 'Asia/Tokyo' where id = $1")
        .bind(a)
        .execute(&pool)
        .await
        .unwrap();

    // 04:00 in Tokyo is 19:00 UTC.
    let before = at("2026-12-14T18:59:00Z");
    assert_eq!(counts(&pool, a, turkish, before).await.new, 0);
    let next_day = at("2026-12-14T19:00:00Z");
    assert_eq!(counts(&pool, a, turkish, next_day).await.new, 1);
}

#[sqlx::test]
async fn a_memory_that_is_not_a_number_counts_as_none(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    let card = one_card(&pool, a, turkish).await;
    make_review(&pool, card, at("2026-12-14T04:00:00Z")).await;
    sqlx::query("update cards set stability = 'NaN', difficulty = 'Infinity'")
        .execute(&pool)
        .await
        .unwrap();

    let card = next(&pool, a, turkish, now()).await.unwrap();
    rate(&pool, a, &card, Rating::Good, now()).await;

    let stored: (f32, f32) =
        sqlx::query_as("select stability, difficulty from cards where id = $1")
            .bind(card.card_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(stored.0.is_finite() && stored.1.is_finite(), "{stored:?}");
}

async fn study_of(client: &mut Client, deck: Uuid) -> Value {
    let (status, body) = client.get(&format!("/api/decks/{deck}/study")).await;
    assert_eq!(status, 200, "{body}");
    body
}

#[sqlx::test]
async fn studying_over_the_api(pool: PgPool) {
    let (mut client, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    one_card(&pool, a, turkish).await;

    let (_, list) = client.get("/api/decks").await;
    assert_eq!(list[0]["counts"], json!({"new": 1, "learn": 0, "due": 0}));
    assert_eq!(list[0]["name"], "Turkish");

    let study = study_of(&mut client, turkish).await;
    assert_eq!(study["day_start_hour"], 4);
    assert_eq!(study["card"]["seen"], Value::Null);
    assert_eq!(study["card"]["previews"].as_array().unwrap().len(), 4);
    let path = format!(
        "/api/cards/{}/review",
        study["card"]["card_id"].as_str().unwrap()
    );
    let body = json!({"rating": 3, "seen": null});
    let answer = client.post(&path, body.clone()).await;
    assert_eq!(answer, (StatusCode::OK, json!({})));
    let stale = (StatusCode::CONFLICT, json!({"error": "stale"}));
    assert_eq!(client.post(&path, body).await, stale);

    // The app sends back the moment just as it got it.
    let study = study_of(&mut client, turkish).await;
    let seen = study["card"]["seen"].clone();
    assert!(seen.is_string(), "{study}");
    for rating in [0, 5] {
        let body = json!({"rating": rating, "seen": seen});
        let refused = (StatusCode::BAD_REQUEST, json!({"error": "failed"}));
        assert_eq!(client.post(&path, body).await, refused);
    }
    let body = json!({"rating": 4, "seen": seen});
    assert_eq!(client.post(&path, body).await.0, 200);
    assert_eq!(study_of(&mut client, turkish).await["card"], Value::Null);
    assert_eq!(reviews(&pool).await, 2);
}

#[sqlx::test]
async fn studying_is_only_for_those_logged_in(pool: PgPool) {
    let mut nobody = Client::new(pool);
    let id = Uuid::from_u128(1);
    let refused = (StatusCode::UNAUTHORIZED, json!({"error": "not_logged_in"}));

    let answer = nobody.get(&format!("/api/decks/{id}/study")).await;
    assert_eq!(answer, refused);
    let body = json!({"rating": 3, "seen": null});
    let answer = nobody.post(&format!("/api/cards/{id}/review"), body).await;
    assert_eq!(answer, refused);
}
