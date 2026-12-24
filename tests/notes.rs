mod common;

use std::sync::atomic::{AtomicU64, Ordering};

use anki::core::{Error, notes};
use axum::http::StatusCode;
use common::{Client, blocked, user};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// A note id as the app makes one: not used before.
fn new_id() -> Uuid {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    Uuid::from_u128(NEXT.fetch_add(1, Ordering::Relaxed).into())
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

async fn deck(client: &mut Client, name: &str, parent: Option<Uuid>) -> Uuid {
    let body = json!({"name": name, "parent_id": parent, "learning": "tr", "starting": "it"});
    let (status, body) = client.post("/api/decks", body).await;
    assert_eq!(status, 200, "{body}");
    body["id"].as_str().unwrap().parse().unwrap()
}

fn fields(word: &str, translation: &str, explanation: &str) -> Value {
    json!({"word": word, "translation": translation, "explanation": explanation})
}

async fn create(client: &mut Client, deck: Uuid, id: Uuid, mut note: Value) -> (StatusCode, Value) {
    note["id"] = json!(id);
    client.post(&format!("/api/decks/{deck}/notes"), note).await
}

/// Creates a note that must be accepted.
async fn made(client: &mut Client, deck: Uuid, word: &str, translation: &str) -> Uuid {
    let id = new_id();
    let answer = create(client, deck, id, fields(word, translation, "")).await;
    assert_eq!(answer, done());
    id
}

async fn get(client: &mut Client, id: Uuid) -> (StatusCode, Value) {
    client.get(&format!("/api/notes/{id}")).await
}

async fn update(client: &mut Client, id: Uuid, note: Value) -> (StatusCode, Value) {
    client.put(&format!("/api/notes/{id}"), note).await
}

async fn delete(client: &mut Client, id: Uuid) -> (StatusCode, Value) {
    client.delete(&format!("/api/notes/{id}"), json!({})).await
}

/// The words found, in the order they are listed.
async fn found(client: &mut Client, deck: Uuid, query: &str) -> Vec<String> {
    let path = format!("/api/decks/{deck}/notes?q={query}");
    let (status, body) = client.get(&path).await;
    assert_eq!(status, 200, "{body}");
    body.as_array()
        .unwrap()
        .iter()
        .map(|note| note["word"].as_str().unwrap().to_string())
        .collect()
}

/// Every card of a note: the layout, the state, and whether it is deleted.
async fn cards(pool: &PgPool, note: Uuid) -> Vec<(i32, String, bool)> {
    sqlx::query_as(
        "select l.position, c.state, c.deleted_at is not null
         from cards c join card_layouts l on l.id = c.layout_id
         where c.note_id = $1 order by l.position",
    )
    .bind(note)
    .fetch_all(pool)
    .await
    .unwrap()
}

/// The stored fields of every note, and the number of cards.
async fn stored(pool: &PgPool) -> (Vec<Value>, i64) {
    let notes: Vec<String> = sqlx::query_scalar("select fields::text from notes order by 1")
        .fetch_all(pool)
        .await
        .unwrap();
    let cards = sqlx::query_scalar("select count(*) from cards")
        .fetch_one(pool)
        .await
        .unwrap();
    let notes = notes.iter().map(|n| serde_json::from_str(n).unwrap());
    (notes.collect(), cards)
}

fn new_cards() -> Vec<(i32, String, bool)> {
    vec![(1, "new".to_string(), false), (2, "new".to_string(), false)]
}

#[sqlx::test]
async fn a_note_makes_two_new_cards_once(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let turkish = deck(&mut a, "Turkish", None).await;
    let id = new_id();

    let note = fields("  ev ", " casa\n", " Ev büyük. - La casa è grande. ");
    assert_eq!(create(&mut a, turkish, id, note).await, done());
    assert_eq!(cards(&pool, id).await, new_cards());
    let saved = json!({
        "Word": "ev",
        "Translation": "casa",
        "Explanation": "Ev büyük. - La casa è grande.",
    });
    assert_eq!(stored(&pool).await, (vec![saved.clone()], 2));
    let answer = json!({
        "id": id,
        "deck_id": turkish,
        "word": "ev",
        "translation": "casa",
        "explanation": "Ev büyük. - La casa è grande.",
    });
    assert_eq!(get(&mut a, id).await, (StatusCode::OK, answer));

    // The same save again, whatever it holds now, changes nothing.
    let again = fields("at", "cavallo", "");
    assert_eq!(create(&mut a, turkish, id, again).await, done());
    assert_eq!(stored(&pool).await, (vec![saved], 2));
}

#[sqlx::test]
async fn a_note_needs_a_word_and_a_translation(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let turkish = deck(&mut a, "Turkish", None).await;
    let kept = made(&mut a, turkish, "ev", "casa").await;
    let before = (stored(&pool).await, get(&mut a, kept).await);

    let long = "ü".repeat(10_001);
    let empty = refused(400, "empty_fields");
    let failed = refused(400, "failed");
    for (note, answer) in [
        (fields("", "casa", ""), &empty),
        (fields("ev", " \n ", ""), &empty),
        (fields(&long, "casa", ""), &failed),
        (fields("ev", &long, ""), &failed),
        (fields("ev", "casa", &long), &failed),
    ] {
        assert_eq!(
            &create(&mut a, turkish, new_id(), note.clone()).await,
            answer
        );
        assert_eq!(&update(&mut a, kept, note).await, answer);
    }
    assert_eq!((stored(&pool).await, get(&mut a, kept).await), before);

    // An empty explanation, and the longest fields allowed.
    let longest = "ü".repeat(10_000);
    let note = fields(&longest, &longest, &longest);
    assert_eq!(create(&mut a, turkish, new_id(), note).await, done());
    assert_eq!(update(&mut a, kept, fields("ev", "casa", "")).await, done());
}

type Schedule = (String, i32, Option<String>, Option<f32>, Option<f32>);

async fn schedules(pool: &PgPool) -> Vec<Schedule> {
    sqlx::query_as("select state, step, due_at::text, stability, difficulty from cards order by id")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[sqlx::test]
async fn an_update_leaves_the_schedules_alone(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let turkish = deck(&mut a, "Turkish", None).await;
    let id = made(&mut a, turkish, "ev", "casa").await;
    sqlx::query(
        "update cards set state = 'review', step = 1, due_at = now(), stability = 3.5,
         difficulty = 6.5, last_review_at = now()",
    )
    .execute(&pool)
    .await
    .unwrap();
    let before = schedules(&pool).await;

    let note = fields(" at ", "cavallo", "At hızlı.");
    assert_eq!(update(&mut a, id, note).await, done());

    assert_eq!(schedules(&pool).await, before);
    let saved = json!({"Word": "at", "Translation": "cavallo", "Explanation": "At hızlı."});
    assert_eq!(stored(&pool).await, (vec![saved], 2));
}

#[sqlx::test]
async fn search_looks_in_the_deck_and_those_inside_it(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let turkish = deck(&mut a, "Turkish", None).await;
    let verbs = deck(&mut a, "Verbs", Some(turkish)).await;
    let old = deck(&mut a, "Old", Some(verbs)).await;
    let german = deck(&mut a, "German", None).await;
    let ev = made(&mut a, turkish, "Ev", "casa").await;
    made(&mut a, verbs, "gitmek", "ANDARE").await;
    made(&mut a, old, "at", "cavallo").await;
    made(&mut a, german, "Haus", "casa").await;

    // Oldest first.
    assert_eq!(found(&mut a, turkish, "").await, ["Ev", "gitmek", "at"]);
    assert_eq!(found(&mut a, verbs, "").await, ["gitmek", "at"]);
    assert_eq!(found(&mut a, old, "").await, ["at"]);
    assert_eq!(found(&mut a, turkish, "eV").await, ["Ev"]);
    assert_eq!(found(&mut a, turkish, "andar").await, ["gitmek"]);
    assert_eq!(found(&mut a, turkish, "CA").await, ["Ev", "at"]);
    assert_eq!(found(&mut a, verbs, "casa").await, Vec::<String>::new());
    // A phone's keyboard leaves a space behind a suggested word.
    assert_eq!(found(&mut a, turkish, &encoded("ev ")).await, ["Ev"]);
    assert_eq!(
        found(&mut a, turkish, &encoded(" \n andar\t")).await,
        ["gitmek"]
    );

    // Without `q` everything is listed, as id, word and translation.
    let (status, body) = a.get(&format!("/api/decks/{turkish}/notes")).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body.as_array().unwrap().len(), 3);
    assert_eq!(
        body[0],
        json!({"id": ev, "word": "Ev", "translation": "casa"})
    );
}

#[sqlx::test]
async fn search_takes_every_character_literally(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let turkish = deck(&mut a, "Turkish", None).await;
    made(&mut a, turkish, "100%", "tutto").await;
    made(&mut a, turkish, "a_b", r"c\d").await;
    made(&mut a, turkish, "axb", "cd").await;

    assert_eq!(found(&mut a, turkish, "%25").await, ["100%"]);
    assert_eq!(found(&mut a, turkish, "_").await, ["a_b"]);
    assert_eq!(found(&mut a, turkish, "%5C").await, ["a_b"]);
    // The name of a field is not part of what it holds.
    assert_eq!(found(&mut a, turkish, "word").await, Vec::<String>::new());
}

/// Text as it is written in a query string.
fn encoded(text: &str) -> String {
    text.bytes().map(|byte| format!("%{byte:02X}")).collect()
}

#[sqlx::test]
async fn search_knows_no_difference_between_i_with_and_without_a_dot(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let turkish = deck(&mut a, "Turkish", None).await;
    made(&mut a, turkish, "Işık", "luce").await;
    made(&mut a, turkish, "ŞİŞE", "bottiglia").await;
    made(&mut a, turkish, "kapı", "İngresso").await;

    for query in ["ışık", "işik", "Işık", "IŞIK", "İŞİK"] {
        let words = found(&mut a, turkish, &encoded(query)).await;
        assert_eq!(words, ["Işık"], "{query}");
    }
    for query in ["şişe", "Şişe", "şışe", "ŞIŞE"] {
        let words = found(&mut a, turkish, &encoded(query)).await;
        assert_eq!(words, ["ŞİŞE"], "{query}");
    }
    // The translation as well, stored and typed.
    for query in ["ingresso", "ıngresso", "KAPİ"] {
        let words = found(&mut a, turkish, &encoded(query)).await;
        assert_eq!(words, ["kapı"], "{query}");
    }
}

/// The cards answered for `word`: their translations, in the order listed.
async fn same(client: &mut Client, deck: Uuid, word: &str) -> Vec<String> {
    let path = format!("/api/decks/{deck}/notes/same?word={}", encoded(word));
    let (status, body) = client.get(&path).await;
    assert_eq!(status, 200, "{body}");
    body.as_array()
        .unwrap()
        .iter()
        .map(|note| note["translation"].as_str().unwrap().to_string())
        .collect()
}

#[sqlx::test]
async fn the_same_word_is_found(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let turkish = deck(&mut a, "Turkish", None).await;
    let verbs = deck(&mut a, "Verbs", Some(turkish)).await;
    let face = new_id();
    let note = fields("yüz", "faccia", "Yüzüm.\nLa mia faccia.");
    assert_eq!(create(&mut a, turkish, face, note).await, done());
    made(&mut a, turkish, "yüz", "cento").await;
    made(&mut a, turkish, "yüzmek", "nuotare").await;
    made(&mut a, turkish, "Kız", "ragazza").await;
    made(&mut a, verbs, "yüz", "nuota").await;
    let gone = made(&mut a, turkish, "yüz", "superficie").await;
    assert_eq!(delete(&mut a, gone).await, done());

    assert_eq!(same(&mut a, turkish, "yüz").await, ["faccia", "cento"]);
    assert_eq!(same(&mut a, turkish, " YÜZ ").await, ["faccia", "cento"]);
    assert_eq!(same(&mut a, turkish, "kiz").await, ["ragazza"]);
    for word in ["yü", "faccia", "", "  "] {
        assert_eq!(
            same(&mut a, turkish, word).await,
            Vec::<String>::new(),
            "{word}"
        );
    }

    // A card is answered whole, to be shown and opened.
    let path = format!("/api/decks/{turkish}/notes/same?word={}", encoded("yüz"));
    let (_, body) = a.get(&path).await;
    assert_eq!(
        body[0],
        json!({"id": face, "deck_id": turkish, "word": "yüz", "translation": "faccia",
            "explanation": "Yüzüm.\nLa mia faccia."})
    );

    let (mut b, _) = user(&pool, "bruno").await;
    assert_eq!(b.get(&path).await, refused(404, "not_found"));
    let (status, _) = a.delete(&format!("/api/decks/{turkish}"), json!({})).await;
    assert_eq!(status, 200);
    assert_eq!(a.get(&path).await, refused(404, "not_found"));
}

#[sqlx::test]
async fn deleting_a_note_deletes_both_cards(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let turkish = deck(&mut a, "Turkish", None).await;
    let id = made(&mut a, turkish, "ev", "casa").await;
    let kept = made(&mut a, turkish, "at", "cavallo").await;

    assert_eq!(delete(&mut a, id).await, done());

    let deleted: Vec<bool> = cards(&pool, id).await.iter().map(|card| card.2).collect();
    assert_eq!(deleted, [true, true]);
    assert_eq!(cards(&pool, kept).await, new_cards());
    let marked: bool = sqlx::query_scalar("select deleted_at is not null from notes where id = $1")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(marked);
    assert_eq!(found(&mut a, turkish, "").await, ["at"]);

    let gone = refused(404, "not_found");
    assert_eq!(get(&mut a, id).await, gone);
    assert_eq!(update(&mut a, id, fields("ev", "casa", "")).await, gone);
    assert_eq!(delete(&mut a, id).await, gone);
    // A late repeat of the save does not bring it back.
    let note = fields("ev", "casa", "");
    assert_eq!(create(&mut a, turkish, id, note).await, done());
    assert_eq!(get(&mut a, id).await, gone);
}

#[sqlx::test]
async fn a_deleted_deck_has_no_notes(pool: PgPool) {
    let (mut a, _) = user(&pool, "anna").await;
    let turkish = deck(&mut a, "Turkish", None).await;
    let id = made(&mut a, turkish, "ev", "casa").await;
    let path = format!("/api/decks/{turkish}");
    assert_eq!(a.delete(&path, json!({})).await, done());

    let gone = refused(404, "not_found");
    assert_eq!(a.get(&format!("{path}/notes")).await, gone);
    assert_eq!(get(&mut a, id).await, gone);
    assert_eq!(update(&mut a, id, fields("ev", "casa", "")).await, gone);
    assert_eq!(delete(&mut a, id).await, gone);
    let note = fields("at", "cavallo", "");
    assert_eq!(create(&mut a, turkish, new_id(), note).await, gone);
}

async fn live(pool: &PgPool) -> (i64, i64) {
    sqlx::query_as(
        "select (select count(*) from notes where deleted_at is null),
             (select count(*) from cards where deleted_at is null)",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

fn new_fields() -> notes::Fields {
    notes::Fields {
        word: "ev".to_string(),
        translation: "casa".to_string(),
        explanation: String::new(),
    }
}

#[sqlx::test]
async fn deleting_a_deck_takes_a_note_being_made_in_it(pool: PgPool) {
    let (mut a, a_id) = user(&pool, "anna").await;
    let turkish = deck(&mut a, "Turkish", None).await;

    // Holds the new note back halfway: its cards cannot be made yet.
    let mut hold = pool.begin().await.unwrap();
    sqlx::query("lock table card_layouts in access exclusive mode")
        .execute(&mut *hold)
        .await
        .unwrap();
    let other = pool.clone();
    let creating =
        tokio::spawn(
            async move { notes::create(&other, a_id, turkish, new_id(), &new_fields()).await },
        );
    blocked(&pool, 1).await;
    let other = pool.clone();
    let deleting =
        tokio::spawn(async move { anki::core::decks::delete(&other, a_id, turkish).await });
    blocked(&pool, 2).await;
    hold.commit().await.unwrap();

    creating.await.unwrap().unwrap();
    deleting.await.unwrap().unwrap();
    assert_eq!(live(&pool).await, (0, 0));
}

#[sqlx::test]
async fn a_note_is_not_made_in_a_deck_being_deleted(pool: PgPool) {
    let (mut a, a_id) = user(&pool, "anna").await;
    let turkish = deck(&mut a, "Turkish", None).await;

    // Holds the delete back halfway.
    let mut hold = pool.begin().await.unwrap();
    sqlx::query("lock table cards in exclusive mode")
        .execute(&mut *hold)
        .await
        .unwrap();
    let other = pool.clone();
    let deleting =
        tokio::spawn(async move { anki::core::decks::delete(&other, a_id, turkish).await });
    blocked(&pool, 1).await;
    let other = pool.clone();
    let creating =
        tokio::spawn(
            async move { notes::create(&other, a_id, turkish, new_id(), &new_fields()).await },
        );
    blocked(&pool, 2).await;
    hold.commit().await.unwrap();

    deleting.await.unwrap().unwrap();
    let created = creating.await.unwrap();
    assert!(matches!(created, Err(Error::NotFound)), "{created:?}");
    assert_eq!(live(&pool).await, (0, 0));
}
