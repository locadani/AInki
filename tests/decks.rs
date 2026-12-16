mod common;

use anki::core::{Error, decks};
use axum::http::StatusCode;
use common::{Client, blocked, user};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn refused(status: u16, code: &str) -> (StatusCode, Value) {
    (
        StatusCode::from_u16(status).unwrap(),
        json!({"error": code}),
    )
}

fn done() -> (StatusCode, Value) {
    (StatusCode::OK, json!({}))
}

fn top(name: &str) -> Value {
    json!({"name": name, "learning": "tr", "starting": "it"})
}

fn inside(name: &str, parent: Uuid) -> Value {
    json!({"name": name, "parent_id": parent})
}

async fn create(client: &mut Client, deck: Value) -> (StatusCode, Value) {
    client.post("/api/decks", deck).await
}

/// Creates a deck that must be accepted.
async fn made(client: &mut Client, deck: Value) -> Uuid {
    let (status, body) = create(client, deck).await;
    assert_eq!(status, 200, "{body}");
    body["id"].as_str().unwrap().parse().unwrap()
}

async fn rename(client: &mut Client, id: Uuid, name: &str) -> (StatusCode, Value) {
    let path = format!("/api/decks/{id}");
    client.patch(&path, json!({"name": name})).await
}

async fn delete(client: &mut Client, id: Uuid) -> (StatusCode, Value) {
    client.delete(&format!("/api/decks/{id}"), json!({})).await
}

async fn get(client: &mut Client, id: Uuid) -> (StatusCode, Value) {
    client.get(&format!("/api/decks/{id}")).await
}

async fn settings(client: &mut Client, id: Uuid) -> Value {
    let (status, body) = client.get(&format!("/api/decks/{id}/settings")).await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn save(client: &mut Client, id: Uuid, settings: Value) -> (StatusCode, Value) {
    let path = format!("/api/decks/{id}/settings");
    client.put(&path, settings).await
}

fn default_settings() -> Value {
    json!({
        "new_per_day": 20,
        "reviews_per_day": 200,
        "retention_percent": 90,
        "learning_steps": [1, 10],
        "relearning_step": 10,
        "max_interval_years": 100,
        "level": "B1",
        "focus": "",
        "detail": "normal",
        "ai_note": "",
    })
}

/// The default settings with some of them changed.
fn settings_with(changes: Value) -> Value {
    let mut settings = default_settings();
    for (key, value) in changes.as_object().unwrap() {
        settings[key] = value.clone();
    }
    settings
}

async fn names(client: &mut Client) -> Vec<String> {
    let (status, body) = client.get("/api/decks").await;
    assert_eq!(status, 200, "{body}");
    body.as_array()
        .unwrap()
        .iter()
        .map(|deck| deck["name"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test]
async fn the_languages_come_with_their_english_names(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;

    let (status, body) = a.get("/api/languages").await;

    assert_eq!(status, 200);
    let languages = body.as_array().unwrap();
    assert!(languages.len() >= 183);
    assert!(languages.contains(&json!({"code": "tr", "english_name": "Turkish"})));
}

#[sqlx::test]
async fn decks_are_only_for_those_logged_in(pool: PgPool) {
    let mut nobody = Client::new(pool);

    for path in ["/api/languages", "/api/decks"] {
        assert_eq!(nobody.get(path).await, refused(401, "not_logged_in"));
    }
    let answer = create(&mut nobody, top("Turkish")).await;
    assert_eq!(answer, refused(401, "not_logged_in"));
}

#[sqlx::test]
async fn a_new_deck_is_listed_by_name_with_the_name_trimmed(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    assert_eq!(names(&mut a).await, Vec::<String>::new());

    let turkish = made(&mut a, top("  TurKish \n")).await;
    made(&mut a, top("arabic")).await;
    let verbs = made(&mut a, inside("Verbs", turkish)).await;

    assert_eq!(names(&mut a).await, ["arabic", "TurKish", "Verbs"]);
    let (_, list) = a.get("/api/decks").await;
    let nothing = json!({"new": 0, "learn": 0, "due": 0});
    assert_eq!(
        list[1],
        json!({"id": turkish, "parent_id": null, "name": "TurKish", "counts": nothing})
    );
    let expected = json!({"id": verbs, "parent_id": turkish, "name": "Verbs",
                          "learning": "tr", "starting": "it"});
    assert_eq!(get(&mut a, verbs).await, (StatusCode::OK, expected));
}

#[sqlx::test]
async fn sibling_decks_cannot_share_a_name(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let turkish = made(&mut a, top("Turkish")).await;
    let german = made(&mut a, top("German")).await;
    let taken = refused(409, "deck_name_taken");

    assert_eq!(create(&mut a, top("turkish")).await, taken);
    assert_eq!(rename(&mut a, german, " TURKISH ").await, taken);

    // The same name under another parent is fine.
    made(&mut a, inside("Turkish", turkish)).await;
    made(&mut a, inside("Verbs", turkish)).await;
    made(&mut a, inside("Verbs", german)).await;
    let answer = create(&mut a, inside("verbs", german)).await;
    assert_eq!(answer, taken);
}

#[sqlx::test]
async fn a_deck_can_be_renamed(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let id = made(&mut a, top("turkish")).await;

    // Only the case changes: the deck does not clash with itself.
    assert_eq!(rename(&mut a, id, " Turkish ").await, done());
    assert_eq!(get(&mut a, id).await.1["name"], "Turkish");

    assert_eq!(rename(&mut a, id, "  ").await, refused(400, "empty_fields"));
    assert_eq!(get(&mut a, id).await.1["name"], "Turkish");
}

#[sqlx::test]
async fn a_deck_needs_a_name_and_a_top_deck_both_languages(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;

    for deck in [
        top(""),
        top("   "),
        json!({"name": "Turkish"}),
        json!({"name": "Turkish", "learning": "tr"}),
        json!({"name": "Turkish", "starting": "it"}),
        json!({"name": "Turkish", "learning": "tr", "starting": ""}),
    ] {
        let answer = create(&mut a, deck.clone()).await;
        assert_eq!(answer, refused(400, "empty_fields"), "{deck}");
    }
    // The app only offers languages it got from the server.
    let deck = json!({"name": "Turkish", "learning": "xx", "starting": "it"});
    assert_eq!(create(&mut a, deck).await, refused(400, "failed"));
    assert_eq!(names(&mut a).await, Vec::<String>::new());
}

#[sqlx::test]
async fn a_deck_name_has_at_most_100_characters(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    // Characters are counted, not bytes, and surrounding spaces are not part of the name.
    let longest = "ş".repeat(100);
    let id = made(&mut a, top(&format!("  {longest}  "))).await;
    let longer = "ş".repeat(101);

    assert_eq!(create(&mut a, top(&longer)).await, refused(400, "failed"));
    assert_eq!(rename(&mut a, id, &longer).await, refused(400, "failed"));
    assert_eq!(names(&mut a).await, [longest]);
}

#[sqlx::test]
async fn a_subdeck_uses_the_top_decks_languages(pool: PgPool) {
    let (mut a, a_id) = user(&pool, "anna").await;
    let turkish = made(&mut a, top("Turkish")).await;
    let verbs = made(&mut a, inside("Verbs", turkish)).await;
    // Languages sent with a subdeck are not taken.
    let deck = json!({"name": "Old", "parent_id": verbs, "learning": "de", "starting": "en"});
    let old = made(&mut a, deck).await;

    let own: i64 = sqlx::query_scalar("select count(*) from deck_languages")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(own, 1);
    for id in [turkish, verbs, old] {
        let (learning, starting) = decks::languages_of(&pool, a_id, id).await.unwrap();
        assert_eq!(
            (learning.code.as_str(), learning.english_name.as_str()),
            ("tr", "Turkish")
        );
        assert_eq!(starting.code, "it");
        assert_eq!(get(&mut a, id).await.1["learning"], "tr");
    }
}

#[sqlx::test]
async fn a_top_deck_can_be_made_with_its_settings(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let chosen = settings_with(json!({
        "level": "C1",
        "detail": "short",
        "focus": "verbs",
        "new_per_day": 5,
    }));
    let mut deck = top("Turkish");
    deck["settings"] = chosen.clone();
    let turkish = made(&mut a, deck).await;
    assert_eq!(settings(&mut a, turkish).await, chosen);

    // Not a level the app offers.
    let mut deck = top("German");
    deck["settings"] = settings_with(json!({"level": ""}));
    assert_eq!(create(&mut a, deck).await, refused(400, "failed"));
    assert_eq!(names(&mut a).await, ["Turkish"]);
}

#[sqlx::test]
async fn a_subdeck_starts_with_a_copy_of_its_parents_settings(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let turkish = made(&mut a, top("Turkish")).await;
    assert_eq!(settings(&mut a, turkish).await, default_settings());

    let changed = settings_with(json!({
        "new_per_day": 5, "reviews_per_day": 50, "retention_percent": 85,
        "learning_steps": [2, 20, 200], "relearning_step": 15, "max_interval_years": 3,
        "level": "A2", "focus": "Suffixes", "detail": "detailed", "ai_note": "Use Istanbul",
    }));
    assert_eq!(save(&mut a, turkish, changed.clone()).await, done());
    let verbs = made(&mut a, inside("Verbs", turkish)).await;
    assert_eq!(settings(&mut a, verbs).await, changed);

    // Later changes to the parent do not follow.
    assert_eq!(save(&mut a, turkish, default_settings()).await, done());
    assert_eq!(settings(&mut a, verbs).await, changed);
    assert_eq!(settings(&mut a, turkish).await, default_settings());
}

#[sqlx::test]
async fn settings_out_of_range_are_pulled_into_range(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let id = made(&mut a, top("Turkish")).await;

    let below = settings_with(json!({
        "new_per_day": -1, "reviews_per_day": -5, "retention_percent": 0,
        "learning_steps": [0, -3], "relearning_step": 0, "max_interval_years": 0,
    }));
    assert_eq!(save(&mut a, id, below).await, done());
    let expected = settings_with(json!({
        "new_per_day": 0, "reviews_per_day": 0, "retention_percent": 70,
        "learning_steps": [1, 1], "relearning_step": 1, "max_interval_years": 1,
    }));
    assert_eq!(settings(&mut a, id).await, expected);

    let above = settings_with(json!({
        "new_per_day": 10000, "reviews_per_day": 5_000_000_000_i64, "retention_percent": 100,
        "learning_steps": [1441, 2, 3, 4, 5, 6], "relearning_step": 2000,
        "max_interval_years": 101,
        "focus": "ş".repeat(201), "ai_note": "x".repeat(10_001),
    }));
    assert_eq!(save(&mut a, id, above).await, done());
    let expected = settings_with(json!({
        "new_per_day": 9999, "reviews_per_day": 9999, "retention_percent": 99,
        "learning_steps": [1440, 2, 3, 4, 5], "relearning_step": 1440,
        "max_interval_years": 100,
        "focus": "ş".repeat(200), "ai_note": "x".repeat(10_000),
    }));
    assert_eq!(settings(&mut a, id).await, expected);

    // There is always at least one learning step.
    let none = settings_with(json!({"learning_steps": []}));
    assert_eq!(save(&mut a, id, none).await, done());
    assert_eq!(settings(&mut a, id).await["learning_steps"], json!([1]));
}

#[sqlx::test]
async fn settings_the_app_cannot_send_are_refused(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let id = made(&mut a, top("Turkish")).await;

    for bad in [
        settings_with(json!({"level": "D1"})),
        settings_with(json!({"detail": "huge"})),
        settings_with(json!({"new_per_day": "many"})),
        json!({"new_per_day": 5}),
    ] {
        let answer = save(&mut a, id, bad.clone()).await;
        assert_eq!(answer, refused(400, "failed"), "{bad}");
    }
    assert_eq!(settings(&mut a, id).await, default_settings());
}

#[sqlx::test]
async fn a_subtree_is_the_deck_and_everything_inside(pool: PgPool) {
    let (mut a, a_id) = user(&pool, "anna").await;
    let (_, b_id) = user(&pool, "bea").await;
    let turkish = made(&mut a, top("Turkish")).await;
    let verbs = made(&mut a, inside("Verbs", turkish)).await;
    let old = made(&mut a, inside("Old", verbs)).await;
    made(&mut a, top("German")).await;

    let all = decks::subtree(&pool, a_id, turkish).await.unwrap();
    assert_eq!(all, [turkish, verbs, old]);
    let part = decks::subtree(&pool, a_id, verbs).await.unwrap();
    assert_eq!(part, [verbs, old]);

    let others = decks::subtree(&pool, b_id, turkish).await;
    assert!(matches!(others, Err(Error::NotFound)));

    assert_eq!(delete(&mut a, old).await, done());
    let left = decks::subtree(&pool, a_id, turkish).await.unwrap();
    assert_eq!(left, [turkish, verbs]);
}

#[sqlx::test]
async fn core_functions_do_not_reach_another_users_deck(pool: PgPool) {
    let (mut a, a_id) = user(&pool, "anna").await;
    let (_, b_id) = user(&pool, "bea").await;
    let id = made(&mut a, top("Turkish")).await;

    assert_eq!(decks::owned(&pool, a_id, id).await.unwrap().name, "Turkish");
    assert!(matches!(
        decks::owned(&pool, b_id, id).await,
        Err(Error::NotFound)
    ));
    assert!(matches!(
        decks::languages_of(&pool, b_id, id).await,
        Err(Error::NotFound)
    ));
    assert!(decks::list(&pool, b_id).await.unwrap().is_empty());
}

/// A note with its two cards in a deck, one of them reviewed, and a cost.
async fn fill(pool: &PgPool, user_id: Uuid, deck_id: Uuid) {
    let note: Uuid = sqlx::query_scalar(
        "insert into notes (deck_id, note_type_id, fields)
         select $1, id, '{}' from note_types returning id",
    )
    .bind(deck_id)
    .fetch_one(pool)
    .await
    .unwrap();
    sqlx::query("insert into cards (note_id, layout_id) select $1, id from card_layouts")
        .bind(note)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "insert into reviews (card_id, reviewed_at, rating, state_before)
         select id, now(), 3, 'new' from cards where note_id = $1 limit 1",
    )
    .bind(note)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into ai_costs (user_id, kind, provider, model, deck_id)
         values ($1, 'new_card', 'p', 'm', $2)",
    )
    .bind(user_id)
    .bind(deck_id)
    .execute(pool)
    .await
    .unwrap();
}

/// The decks that hold a live deck, note and card, and the reviews and costs.
async fn left(pool: &PgPool) -> (Vec<Uuid>, Vec<Uuid>, Vec<Uuid>, i64, i64) {
    let decks = sqlx::query_scalar("select id from decks where deleted_at is null order by name")
        .fetch_all(pool)
        .await
        .unwrap();
    let notes = sqlx::query_scalar("select deck_id from notes where deleted_at is null")
        .fetch_all(pool)
        .await
        .unwrap();
    let cards = sqlx::query_scalar(
        "select n.deck_id from cards c join notes n on n.id = c.note_id
         where c.deleted_at is null",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    let (reviews, costs) =
        sqlx::query_as("select (select count(*) from reviews), (select count(*) from ai_costs)")
            .fetch_one(pool)
            .await
            .unwrap();
    (decks, notes, cards, reviews, costs)
}

#[sqlx::test]
async fn deleting_a_deck_deletes_everything_inside_but_keeps_history(pool: PgPool) {
    let (mut a, a_id) = user(&pool, "anna").await;
    let turkish = made(&mut a, top("Turkish")).await;
    let verbs = made(&mut a, inside("Verbs", turkish)).await;
    let old = made(&mut a, inside("Old", verbs)).await;
    let german = made(&mut a, top("German")).await;
    for deck in [turkish, verbs, old, german] {
        fill(&pool, a_id, deck).await;
    }

    assert_eq!(delete(&mut a, turkish).await, done());

    let (decks, notes, cards, reviews, costs) = left(&pool).await;
    assert_eq!(decks, [german]);
    assert_eq!(notes, [german]);
    assert_eq!(cards, [german, german]);
    assert_eq!((reviews, costs), (4, 4));
    assert_eq!(names(&mut a).await, ["German"]);

    // A deleted deck is gone for every request, and its name is free again.
    let gone = refused(404, "not_found");
    for id in [turkish, old] {
        assert_eq!(get(&mut a, id).await, gone);
        assert_eq!(rename(&mut a, id, "Back").await, gone);
        assert_eq!(delete(&mut a, id).await, gone);
        assert_eq!(save(&mut a, id, default_settings()).await, gone);
        let path = format!("/api/decks/{id}/settings");
        assert_eq!(a.get(&path).await, gone);
        assert_eq!(create(&mut a, inside("New", id)).await, gone);
    }
    made(&mut a, top("Turkish")).await;
}

#[sqlx::test]
async fn deleting_a_deck_takes_a_subdeck_being_made_in_it(pool: PgPool) {
    let (mut a, a_id) = user(&pool, "anna").await;
    let turkish = made(&mut a, top("Turkish")).await;

    // Holds the new subdeck back halfway.
    let mut hold = pool.begin().await.unwrap();
    sqlx::query("lock table deck_settings in exclusive mode")
        .execute(&mut *hold)
        .await
        .unwrap();
    let other = pool.clone();
    let creating = tokio::spawn(async move {
        let deck = decks::NewDeck {
            name: "Verbs".to_string(),
            parent_id: Some(turkish),
            learning: None,
            starting: None,
            settings: None,
        };
        decks::create(&other, a_id, deck).await
    });
    blocked(&pool, 1).await;
    let other = pool.clone();
    let deleting = tokio::spawn(async move { decks::delete(&other, a_id, turkish).await });
    blocked(&pool, 2).await;
    hold.commit().await.unwrap();

    creating.await.unwrap().unwrap();
    deleting.await.unwrap().unwrap();
    assert_eq!(names(&mut a).await, Vec::<String>::new());
}
