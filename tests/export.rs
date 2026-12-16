mod common;

use std::{
    io::{Cursor, Read},
    sync::atomic::{AtomicU64, Ordering},
};

use anki::core::{Error, decks, export::apkg, notes, scheduler::Rating, study};
use axum::http::{StatusCode, header};
use chrono::{DateTime, Utc};
use common::user;
use serde_json::Value;
use sqlx::PgPool;
use sqlx::{
    Connection, Row, SqliteConnection,
    sqlite::{SqliteConnectOptions, SqliteJournalMode},
};
use uuid::Uuid;

fn now() -> DateTime<Utc> {
    "2026-12-14T10:00:00Z".parse().unwrap()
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

async fn add_note(pool: &PgPool, user_id: Uuid, deck: Uuid, word: &str, explanation: &str) -> Uuid {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = Uuid::from_u128(NEXT.fetch_add(1, Ordering::Relaxed).into());
    let fields = notes::Fields {
        word: word.to_string(),
        translation: format!("{word} in Italian"),
        explanation: explanation.to_string(),
    };
    notes::create(pool, user_id, deck, id, &fields)
        .await
        .unwrap();
    id
}

/// The exported file's parts: the zip's entries by name, and the collection opened.
struct Unpacked {
    media: String,
    db: SqliteConnection,
    _dir: std::path::PathBuf,
}

impl Drop for Unpacked {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self._dir);
    }
}

async fn unpack(file: Vec<u8>) -> Unpacked {
    let mut archive = zip::ZipArchive::new(Cursor::new(file)).unwrap();
    let mut names: Vec<String> = archive
        .file_names()
        .map(|name| name.unwrap().to_string())
        .collect();
    names.sort();
    assert_eq!(names, ["collection.anki2", "media"]);
    let mut media = String::new();
    archive
        .by_name("media")
        .unwrap()
        .read_to_string(&mut media)
        .unwrap();
    let mut collection = Vec::new();
    archive
        .by_name("collection.anki2")
        .unwrap()
        .read_to_end(&mut collection)
        .unwrap();
    let dir = std::env::temp_dir().join(format!("export-test-{}", Uuid::from_u128(rand())));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("collection.anki2");
    std::fs::write(&path, collection).unwrap();
    let options = SqliteConnectOptions::new()
        .filename(&path)
        .journal_mode(SqliteJournalMode::Delete);
    let db = SqliteConnection::connect_with(&options).await.unwrap();
    Unpacked {
        media,
        db,
        _dir: dir,
    }
}

fn rand() -> u128 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    nanos ^ ((NEXT.fetch_add(1, Ordering::Relaxed) as u128) << 100)
}

async fn count(db: &mut SqliteConnection, table: &str) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!("select count(*) from {table}")))
        .fetch_one(db)
        .await
        .unwrap()
}

async fn texts(db: &mut SqliteConnection, sql: &'static str) -> Vec<String> {
    sqlx::query_scalar(sql).fetch_all(db).await.unwrap()
}

#[sqlx::test]
async fn a_deck_and_its_subdecks_are_exported_with_their_history(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    let verbs = deck(&pool, a, "Verbs", Some(turkish)).await;
    add_note(&pool, a, turkish, "ev", "").await;
    add_note(&pool, a, verbs, "git<mek>", "line one\nline two & more").await;
    let deleted = add_note(&pool, a, verbs, "silinmiş", "").await;
    notes::delete(&pool, a, deleted).await.unwrap();

    // Two reviews of one card.
    let card = study::next_card(&pool, a, verbs, now())
        .await
        .unwrap()
        .unwrap();
    study::rate(&pool, a, card.card_id, Rating::Good, card.seen, now())
        .await
        .unwrap();
    let later = now() + chrono::TimeDelta::minutes(15);
    let again = study::next_card(&pool, a, verbs, later)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(again.card_id, card.card_id);
    study::rate(&pool, a, again.card_id, Rating::Again, again.seen, later)
        .await
        .unwrap();

    let (name, file) = apkg(&pool, a, turkish).await.unwrap();
    assert_eq!(name, "Turkish.apkg");
    let mut out = unpack(file).await;
    assert_eq!(out.media, "{}");

    // Two cards per note; the deleted note is gone.
    assert_eq!(count(&mut out.db, "notes").await, 2);
    assert_eq!(count(&mut out.db, "cards").await, 4);
    assert_eq!(count(&mut out.db, "revlog").await, 2);
    assert_eq!(count(&mut out.db, "graves").await, 0);
    let flds = texts(&mut out.db, "select flds from notes order by id").await;
    assert!(
        flds.contains(
            &"git&lt;mek&gt;\x1fgit&lt;mek&gt; in Italian\x1fline one<br>line two &amp; more"
                .to_string()
        ),
        "{flds:?}"
    );
    assert!(!flds.iter().any(|f| f.contains("silinmi")));

    let decks_json: String = sqlx::query_scalar("select decks from col")
        .fetch_one(&mut out.db)
        .await
        .unwrap();
    let decks_json: Value = serde_json::from_str(&decks_json).unwrap();
    let mut names: Vec<&str> = decks_json
        .as_object()
        .unwrap()
        .values()
        .map(|d| d["name"].as_str().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["Default", "Turkish", "Turkish::Verbs"]);

    // The reviews: ease is the rating, type comes from the state before.
    let rows = sqlx::query("select id, ease, type from revlog order by id")
        .fetch_all(&mut out.db)
        .await
        .unwrap();
    let rated: Vec<(i64, i64)> = rows
        .iter()
        .map(|r| (r.get("ease"), r.get("type")))
        .collect();
    assert_eq!(rated, [(3, 0), (1, 0)]);
    assert_eq!(rows[0].get::<i64, _>("id"), now().timestamp_millis());

    // Card kinds: the studied card is learning (type 1, queue 1); the others are new.
    let kinds = sqlx::query("select type, queue from cards order by type desc")
        .fetch_all(&mut out.db)
        .await
        .unwrap();
    assert_eq!(kinds[0].get::<i64, _>("type"), 1);
    assert_eq!(kinds[0].get::<i64, _>("queue"), 1);
    assert_eq!(kinds[3].get::<i64, _>("queue"), 0);

    // The csum is the first 8 hex digits of the SHA-1 of the first field; the guid is stable.
    let note = sqlx::query("select csum, guid from notes where flds like 'git%'")
        .fetch_one(&mut out.db)
        .await
        .unwrap();
    let digest = sha1_hex("git&lt;mek&gt;");
    assert_eq!(
        note.get::<i64, _>("csum"),
        i64::from_str_radix(&digest[..8], 16).unwrap()
    );
    let guid: String = note.get("guid");
    assert!(!guid.is_empty());
    let again = apkg(&pool, a, turkish).await.unwrap().1;
    let mut second = unpack(again).await;
    let guids = texts(
        &mut second.db,
        "select guid from notes where flds like 'git%'",
    )
    .await;
    assert_eq!(guids, [guid]);
}

fn sha1_hex(text: &str) -> String {
    use sha1::{Digest, Sha1};
    Sha1::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[sqlx::test]
async fn a_subdeck_is_exported_without_the_decks_above_it(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    let verbs = deck(&pool, a, "Verbs", Some(turkish)).await;
    add_note(&pool, a, turkish, "ev", "").await;
    add_note(&pool, a, verbs, "gitmek", "").await;

    let (name, file) = apkg(&pool, a, verbs).await.unwrap();

    assert_eq!(name, "Verbs.apkg");
    let mut out = unpack(file).await;
    assert_eq!(count(&mut out.db, "notes").await, 1);
    assert_eq!(count(&mut out.db, "cards").await, 2);
    let decks_json: String = sqlx::query_scalar("select decks from col")
        .fetch_one(&mut out.db)
        .await
        .unwrap();
    assert!(decks_json.contains("\"Verbs\""));
    assert!(!decks_json.contains("Turkish"));
}

#[sqlx::test]
async fn another_users_deck_is_not_found(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let (_, b) = user(&pool, "bea").await;
    let turkish = deck(&pool, a, "Turkish", None).await;

    let result = apkg(&pool, b, turkish).await;

    assert!(matches!(result, Err(Error::NotFound)));
}

#[sqlx::test]
async fn the_route_sends_the_file_to_download(pool: PgPool) {
    let (mut client, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Türkçe/1", None).await;
    add_note(&pool, a, turkish, "ev", "").await;

    let response = client
        .send_raw(
            axum::http::Method::GET,
            &format!("/api/decks/{turkish}/export"),
            None,
            String::new(),
        )
        .await;

    assert_eq!(response.status(), StatusCode::OK);
    let headers = response.headers();
    assert_eq!(headers[header::CONTENT_TYPE], "application/octet-stream");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    let disposition = headers[header::CONTENT_DISPOSITION].to_str().unwrap();
    assert!(disposition.starts_with("attachment;"), "{disposition}");
    assert!(
        disposition.contains("filename*=UTF-8''T%C3%BCrk%C3%A7e_1.apkg"),
        "{disposition}"
    );
}

#[sqlx::test]
async fn cards_are_stored_by_what_they_are(pool: PgPool) {
    let (_, a) = user(&pool, "anna").await;
    let turkish = deck(&pool, a, "Turkish", None).await;
    let first = add_note(&pool, a, turkish, "ev", "").await;
    let second = add_note(&pool, a, turkish, "gitmek", "").await;
    let due = "2026-12-20T10:00:00Z";
    for (note, position, state, step) in [
        (first, 1, "review", 0),
        (first, 2, "learning", 1),
        (second, 1, "relearning", 0),
    ] {
        sqlx::query(
            "update cards c set state = $3, step = $4, due_at = $5::timestamptz,
                 stability = 10, difficulty = 5,
                 last_review_at = $5::timestamptz - interval '10 days'
             from card_layouts l
             where l.id = c.layout_id and l.position = $2 and c.note_id = $1",
        )
        .bind(note)
        .bind(position)
        .bind(state)
        .bind(step)
        .bind(due)
        .execute(&pool)
        .await
        .unwrap();
    }
    let (_, file) = apkg(&pool, a, turkish).await.unwrap();
    let mut out = unpack(file).await;

    let crt: i64 = sqlx::query_scalar("select crt from col")
        .fetch_one(&mut out.db)
        .await
        .unwrap();
    let day_of_due: DateTime<Utc> = "2026-12-20T04:00:00Z".parse().unwrap();
    let rows = sqlx::query(
        "select c.type, c.queue, c.due, c.ivl, c.data, c.ord from cards c
         join notes n on n.id = c.nid order by n.id, c.ord",
    )
    .fetch_all(&mut out.db)
    .await
    .unwrap();
    let get = |row: usize, column: &str| rows[row].get::<i64, _>(column);
    // Review: type and queue 2, due in days since the collection began, 10 days apart.
    assert_eq!((get(0, "type"), get(0, "queue")), (2, 2));
    assert_eq!(crt + get(0, "due") * 86400, day_of_due.timestamp());
    assert_eq!(get(0, "ivl"), 10);
    assert_eq!(rows[0].get::<String, _>("data"), r#"{"s":10.0,"d":5.0}"#);
    // Learning: queue 1, due in epoch seconds.
    assert_eq!((get(1, "type"), get(1, "queue")), (1, 1));
    assert_eq!(
        get(1, "due"),
        "2026-12-20T10:00:00Z"
            .parse::<DateTime<Utc>>()
            .unwrap()
            .timestamp()
    );
    // Relearning is type 3 in queue 1.
    assert_eq!((get(2, "type"), get(2, "queue")), (3, 1));
    // The unstudied card of the second note is new.
    assert_eq!((get(3, "type"), get(3, "queue")), (0, 0));
    assert_eq!(get(3, "ord"), 1);
}
