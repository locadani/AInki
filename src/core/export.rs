//! Export of a deck as an Anki package (`.apkg`): a zip with a collection in
//! Anki's old schema 11, which every version of Anki can import, and an empty
//! list of media files. The deck and the decks inside it are exported with
//! their study history; nothing else of the user's, and nothing of anyone
//! else's.

use std::{
    collections::{HashMap, HashSet},
    io::{Cursor, Write},
    path::{Path, PathBuf},
};

use chrono::{DateTime, Utc};
use serde_json::{Map, Value, json};
use sha1::{Digest, Sha1};
use sqlx::{
    Connection, PgPool, SqliteConnection,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqliteSynchronous},
};
use uuid::Uuid;

use super::{Error, Result, decks, time::DayClock, users};

/// Anki's id of the deck every collection has.
const DEFAULT_DECK: i64 = 1;
/// The ids of the exported decks count up from here, as milliseconds would.
const FIRST_DECK: i64 = 1_600_000_000_000;
/// The ease factor Anki shows for a card that has been learned: 250 %.
const FACTOR: i64 = 2500;
/// Anki's base 91 digits, for the note's guid.
const BASE91: &[u8] =
    b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!#$%&()*+,-./:;<=>?@[]^_`{|}~";

/// The file for the deck: its name for the download, and its bytes.
pub async fn apkg(pool: &PgPool, user_id: Uuid, deck_id: Uuid) -> Result<(String, Vec<u8>)> {
    // Only the user's decks: anyone else's is not found.
    let tree = decks::subtree(pool, user_id, deck_id).await?;
    let user = users::get(pool, user_id).await?;
    let clock = DayClock {
        zone: user.time_zone.parse().unwrap_or(chrono_tz::UTC),
        start_hour: user.day_start_hour as u32,
    };
    let data = Data::load(pool, user_id, deck_id, &tree).await?;
    let root = data.decks.first().ok_or(Error::NotFound)?;
    let name = file_name(&root.path);

    // The collection is made in a private directory that goes away, whatever
    // happens next.
    let dir = TempDir::new()?;
    let path = dir.0.join("collection.anki2");
    write_collection(&path, &data, &clock, Utc::now()).await?;
    let bytes = tokio::task::spawn_blocking(move || zip_package(&path))
        .await
        .map_err(|error| Error::Internal(error.to_string()))??;
    drop(dir);
    Ok((name, bytes))
}

/// The name of the downloaded file: the deck's own, without what a file system
/// does not allow in one.
fn file_name(deck: &str) -> String {
    let name = deck.rsplit("::").next().unwrap_or(deck);
    let safe: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let safe = safe.trim().trim_matches('.');
    format!("{}.apkg", if safe.is_empty() { "deck" } else { safe })
}

/// A directory only the server can enter, removed with its content when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Result<TempDir> {
        use std::os::unix::fs::DirBuilderExt;
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).map_err(|error| Error::Internal(error.to_string()))?;
        let name = format!("anki-export-{}", Uuid::from_bytes(random).simple());
        let path = std::env::temp_dir().join(name);
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .map_err(internal)?;
        Ok(TempDir(path))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn internal(error: impl std::fmt::Display) -> Error {
    Error::Internal(error.to_string())
}

fn zip_package(collection: &Path) -> Result<Vec<u8>> {
    let content = std::fs::read(collection).map_err(internal)?;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("collection.anki2", options)
        .map_err(internal)?;
    zip.write_all(&content).map_err(internal)?;
    zip.start_file("media", options).map_err(internal)?;
    zip.write_all(b"{}").map_err(internal)?;
    Ok(zip.finish().map_err(internal)?.into_inner())
}

// ---- what is read from the database --------------------------------------

struct Data {
    /// The exported deck first, then those inside it.
    decks: Vec<DeckRow>,
    types: Vec<NoteType>,
    notes: Vec<NoteRow>,
    reviews: Vec<ReviewRow>,
}

struct DeckRow {
    id: Uuid,
    /// `Parent::Child`, from the exported deck downward.
    path: String,
}

struct NoteType {
    id: Uuid,
    name: String,
    fields: Vec<String>,
    layouts: Vec<Layout>,
}

struct Layout {
    front: Vec<String>,
    back: Vec<String>,
}

struct NoteRow {
    id: Uuid,
    deck_id: Uuid,
    type_id: Uuid,
    fields: Map<String, Value>,
    created_at: DateTime<Utc>,
    cards: Vec<CardRow>,
}

struct CardRow {
    id: Uuid,
    /// Index in the note type's layouts.
    ord: usize,
    state: String,
    step: i32,
    due_at: Option<DateTime<Utc>>,
    stability: Option<f32>,
    difficulty: Option<f32>,
    last_review_at: Option<DateTime<Utc>>,
    steps: usize,
}

struct ReviewRow {
    card_id: Uuid,
    at: DateTime<Utc>,
    rating: i16,
    state_before: String,
}

impl Data {
    async fn load(pool: &PgPool, user_id: Uuid, root: Uuid, tree: &[Uuid]) -> Result<Data> {
        let decks: Vec<(Uuid, String)> = sqlx::query_as(
            "with recursive tree (id, path, depth) as (
                 select id, name, 0 from decks where id = $2 and user_id = $1
                 union all
                 select d.id, tree.path || '::' || d.name, tree.depth + 1
                 from decks d join tree on d.parent_id = tree.id
                 where d.user_id = $1 and d.deleted_at is null
             )
             select id, path from tree order by depth, path",
        )
        .bind(user_id)
        .bind(root)
        .fetch_all(pool)
        .await?;
        let decks = decks
            .into_iter()
            .map(|(id, path)| DeckRow { id, path })
            .collect();

        let mut types: Vec<NoteType> = Vec::new();
        let rows: Vec<LayoutQuery> = sqlx::query_as(
            "select t.id, t.name, t.field_names, l.front_fields, l.back_fields
             from note_types t join card_layouts l on l.note_type_id = t.id
             where t.id in (select n.note_type_id from notes n where n.deck_id = any($1))
             order by t.name, t.id, l.position",
        )
        .bind(tree)
        .fetch_all(pool)
        .await?;
        for row in rows {
            if types.last().is_none_or(|last| last.id != row.id) {
                types.push(NoteType {
                    id: row.id,
                    name: row.name,
                    fields: row.field_names,
                    layouts: Vec::new(),
                });
            }
            if let Some(last) = types.last_mut() {
                last.layouts.push(Layout {
                    front: row.front_fields,
                    back: row.back_fields,
                });
            }
        }

        // Live notes with their live cards, in the order they were written.
        // The cards of a layout are told apart by the position of the layout.
        let rows: Vec<CardQuery> = sqlx::query_as(
            "select n.id as note_id, n.deck_id, n.note_type_id, n.fields::text as fields,
                 n.created_at, c.id as card_id,
                 (select count(*) from card_layouts o
                  where o.note_type_id = l.note_type_id and o.position < l.position) as ord,
                 c.state, c.step, c.due_at, c.stability, c.difficulty, c.last_review_at,
                 coalesce(cardinality(s.learning_steps), 2) as steps
             from notes n
             join cards c on c.note_id = n.id and c.deleted_at is null
             join card_layouts l on l.id = c.layout_id
             left join deck_settings s on s.deck_id = n.deck_id
             where n.deck_id = any($1) and n.deleted_at is null
             order by n.created_at, n.id, l.position",
        )
        .bind(tree)
        .fetch_all(pool)
        .await?;
        let mut notes: Vec<NoteRow> = Vec::new();
        for row in rows {
            if notes.last().is_none_or(|last| last.id != row.note_id) {
                let fields = match serde_json::from_str(&row.fields).map_err(internal)? {
                    Value::Object(fields) => fields,
                    _ => Map::new(),
                };
                notes.push(NoteRow {
                    id: row.note_id,
                    deck_id: row.deck_id,
                    type_id: row.note_type_id,
                    fields,
                    created_at: row.created_at,
                    cards: Vec::new(),
                });
            }
            if let Some(last) = notes.last_mut() {
                last.cards.push(CardRow {
                    id: row.card_id,
                    ord: row.ord as usize,
                    state: row.state,
                    step: row.step,
                    due_at: row.due_at,
                    stability: row.stability,
                    difficulty: row.difficulty,
                    last_review_at: row.last_review_at,
                    steps: row.steps as usize,
                });
            }
        }

        let reviews: Vec<(Uuid, DateTime<Utc>, i16, String)> = sqlx::query_as(
            "select r.card_id, r.reviewed_at, r.rating, r.state_before
             from reviews r
             join cards c on c.id = r.card_id and c.deleted_at is null
             join notes n on n.id = c.note_id and n.deleted_at is null
             where n.deck_id = any($1)
             order by r.reviewed_at, r.id",
        )
        .bind(tree)
        .fetch_all(pool)
        .await?;
        let reviews = reviews
            .into_iter()
            .map(|(card_id, at, rating, state_before)| ReviewRow {
                card_id,
                at,
                rating,
                state_before,
            })
            .collect();

        Ok(Data {
            decks,
            types,
            notes,
            reviews,
        })
    }
}

#[derive(sqlx::FromRow)]
struct LayoutQuery {
    id: Uuid,
    name: String,
    field_names: Vec<String>,
    front_fields: Vec<String>,
    back_fields: Vec<String>,
}

#[derive(sqlx::FromRow)]
struct CardQuery {
    note_id: Uuid,
    deck_id: Uuid,
    note_type_id: Uuid,
    fields: String,
    created_at: DateTime<Utc>,
    card_id: Uuid,
    ord: i64,
    state: String,
    step: i32,
    due_at: Option<DateTime<Utc>>,
    stability: Option<f32>,
    difficulty: Option<f32>,
    last_review_at: Option<DateTime<Utc>>,
    steps: i32,
}

// ---- what is written to the collection -----------------------------------

const SCHEMA: &[&str] = &[
    "create table col (
        id integer primary key, crt integer not null, mod integer not null,
        scm integer not null, ver integer not null, dty integer not null,
        usn integer not null, ls integer not null, conf text not null,
        models text not null, decks text not null, dconf text not null,
        tags text not null)",
    "create table notes (
        id integer primary key, guid text not null, mid integer not null,
        mod integer not null, usn integer not null, tags text not null,
        flds text not null, sfld integer not null, csum integer not null,
        flags integer not null, data text not null)",
    "create table cards (
        id integer primary key, nid integer not null, did integer not null,
        ord integer not null, mod integer not null, usn integer not null,
        type integer not null, queue integer not null, due integer not null,
        ivl integer not null, factor integer not null, reps integer not null,
        lapses integer not null, left integer not null, odue integer not null,
        odid integer not null, flags integer not null, data text not null)",
    "create table revlog (
        id integer primary key, cid integer not null, usn integer not null,
        ease integer not null, ivl integer not null, lastIvl integer not null,
        factor integer not null, time integer not null, type integer not null)",
    "create table graves (usn integer not null, oid integer not null, type integer not null)",
    "create index ix_notes_usn on notes (usn)",
    "create index ix_cards_usn on cards (usn)",
    "create index ix_revlog_usn on revlog (usn)",
    "create index ix_cards_nid on cards (nid)",
    "create index ix_cards_sched on cards (did, queue, due)",
    "create index ix_revlog_cid on revlog (cid)",
    "create index ix_notes_csum on notes (csum)",
];

/// Hands out ids that are the moment in milliseconds, one more when taken.
#[derive(Default)]
struct Ids(HashSet<i64>);

impl Ids {
    fn at(&mut self, moment: DateTime<Utc>) -> i64 {
        let mut id = moment.timestamp_millis();
        while !self.0.insert(id) {
            id += 1;
        }
        id
    }
}

async fn write_collection(
    path: &Path,
    data: &Data,
    clock: &DayClock,
    now: DateTime<Utc>,
) -> Result<()> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        // One file, and no waiting for the disk: it is thrown away on error.
        .journal_mode(SqliteJournalMode::Delete)
        .synchronous(SqliteSynchronous::Off);
    let mut db = SqliteConnection::connect_with(&options).await?;
    let mut tx = sqlx::Connection::begin(&mut db).await?;
    for statement in SCHEMA {
        sqlx::query(*statement).execute(&mut *tx).await?;
    }

    let deck_ids: HashMap<Uuid, i64> = data
        .decks
        .iter()
        .zip(FIRST_DECK..)
        .map(|(deck, id)| (deck.id, id))
        .collect();
    let model_ids: HashMap<Uuid, i64> = data
        .types
        .iter()
        .map(|kind| (kind.id, model_id(kind.id)))
        .collect();
    let types: HashMap<Uuid, &NoteType> = data.types.iter().map(|kind| (kind.id, kind)).collect();

    // Day zero of the collection: the day of the first thing in it, so that no
    // due day is negative.
    let first = data
        .notes
        .iter()
        .flat_map(|note| {
            std::iter::once(note.created_at).chain(
                note.cards
                    .iter()
                    .flat_map(|card| [card.due_at, card.last_review_at].into_iter().flatten()),
            )
        })
        .chain(data.reviews.iter().map(|review| review.at))
        .min()
        .unwrap_or(now);
    let first_day = clock.day_of(first);
    let crt = clock.start_of(first_day).timestamp();

    let mut reps: HashMap<Uuid, i64> = HashMap::new();
    let mut lapses: HashMap<Uuid, i64> = HashMap::new();
    for review in &data.reviews {
        *reps.entry(review.card_id).or_default() += 1;
        if review.rating == 1 && review.state_before == "review" {
            *lapses.entry(review.card_id).or_default() += 1;
        }
    }

    let mut note_ids = Ids::default();
    let mut card_ids = Ids::default();
    let mut card_numbers: HashMap<Uuid, i64> = HashMap::new();
    let mut new_position = 0;
    for note in &data.notes {
        let Some(kind) = types.get(&note.type_id) else {
            continue;
        };
        let (Some(&model_id), Some(&deck_id)) =
            (model_ids.get(&note.type_id), deck_ids.get(&note.deck_id))
        else {
            continue;
        };
        let note_id = note_ids.at(note.created_at);
        let stored: Vec<String> = kind
            .fields
            .iter()
            .map(|name| html(note.fields.get(name).and_then(Value::as_str).unwrap_or("")))
            .collect();
        let first_field = stored.first().map(String::as_str).unwrap_or("");
        let plain = note
            .fields
            .get(kind.fields.first().map(String::as_str).unwrap_or(""))
            .and_then(Value::as_str)
            .unwrap_or("");
        sqlx::query(
            "insert into notes (id, guid, mid, mod, usn, tags, flds, sfld, csum, flags, data)
             values (?, ?, ?, ?, -1, '', ?, ?, ?, 0, '')",
        )
        .bind(note_id)
        .bind(guid(note.id))
        .bind(model_id)
        .bind(note.created_at.timestamp())
        .bind(stored.join("\x1f"))
        .bind(plain)
        .bind(checksum(first_field))
        .execute(&mut *tx)
        .await?;

        for card in &note.cards {
            let card_id = card_ids.at(note.created_at);
            card_numbers.insert(card.id, card_id);
            let row = card_row(card, clock, first_day, &mut new_position);
            let changed = card.last_review_at.unwrap_or(note.created_at).timestamp();
            sqlx::query(
                "insert into cards (id, nid, did, ord, mod, usn, type, queue, due, ivl,
                     factor, reps, lapses, left, odue, odid, flags, data)
                 values (?, ?, ?, ?, ?, -1, ?, ?, ?, ?, ?, ?, ?, ?, 0, 0, 0, ?)",
            )
            .bind(card_id)
            .bind(note_id)
            .bind(deck_id)
            .bind(card.ord as i64)
            .bind(changed)
            .bind(row.kind)
            .bind(row.queue)
            .bind(row.due)
            .bind(row.interval)
            .bind(row.factor)
            .bind(reps.get(&card.id).copied().unwrap_or(0))
            .bind(lapses.get(&card.id).copied().unwrap_or(0))
            .bind(row.left)
            .bind(row.data)
            .execute(&mut *tx)
            .await?;
        }
    }

    let mut review_ids = Ids::default();
    for review in &data.reviews {
        let Some(card) = card_numbers.get(&review.card_id) else {
            continue;
        };
        let kind = match review.state_before.as_str() {
            "review" => 1,
            "relearning" => 2,
            _ => 0,
        };
        sqlx::query(
            "insert into revlog (id, cid, usn, ease, ivl, lastIvl, factor, time, type)
             values (?, ?, -1, ?, 0, 0, 0, 0, ?)",
        )
        .bind(review_ids.at(review.at))
        .bind(card)
        .bind(i64::from(review.rating))
        .bind(kind)
        .execute(&mut *tx)
        .await?;
    }

    let mut decks_json = Map::new();
    decks_json.insert(
        DEFAULT_DECK.to_string(),
        deck_json(DEFAULT_DECK, "Default", now),
    );
    for (deck, id) in data.decks.iter().zip(FIRST_DECK..) {
        decks_json.insert(id.to_string(), deck_json(id, &deck.path, now));
    }
    let mut models_json = Map::new();
    for kind in &data.types {
        let Some(&id) = model_ids.get(&kind.id) else {
            continue;
        };
        models_json.insert(id.to_string(), model_json(kind, id, FIRST_DECK, now));
    }
    let conf = json!({
        "activeDecks": [FIRST_DECK], "addToCur": true, "collapseTime": 1200,
        "curDeck": FIRST_DECK, "dueCounts": true, "estTimes": true, "newBury": true,
        "newSpread": 0, "nextPos": new_position + 1, "sortBackwards": false,
        "sortType": "noteFld", "timeLim": 0, "rollover": clock.start_hour,
    });
    let dconf = json!({"1": {
        "id": 1, "name": "Default", "mod": 0, "usn": 0, "maxTaken": 60, "autoplay": true,
        "timer": 0, "replayq": true,
        "new": {"bury": false, "delays": [1, 10], "initialFactor": FACTOR, "ints": [1, 4, 7],
                "order": 1, "perDay": 20, "separate": true},
        "lapse": {"delays": [10], "leechAction": 0, "leechFails": 8, "minInt": 1, "mult": 0},
        "rev": {"bury": false, "ease4": 1.3, "ivlFct": 1, "maxIvl": 36500, "perDay": 200,
                "hardFactor": 1.2},
    }});
    sqlx::query(
        "insert into col (id, crt, mod, scm, ver, dty, usn, ls, conf, models, decks, dconf, tags)
         values (1, ?, ?, ?, 11, 0, 0, 0, ?, ?, ?, ?, '{}')",
    )
    .bind(crt)
    .bind(now.timestamp_millis())
    .bind(now.timestamp_millis())
    .bind(conf.to_string())
    .bind(Value::Object(models_json).to_string())
    .bind(Value::Object(decks_json).to_string())
    .bind(dconf.to_string())
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    db.close().await?;
    Ok(())
}

/// How a card is stored in Anki.
struct CardValues {
    kind: i64,
    queue: i64,
    due: i64,
    interval: i64,
    factor: i64,
    left: i64,
    data: String,
}

fn card_row(
    card: &CardRow,
    clock: &DayClock,
    first_day: chrono::NaiveDate,
    new_position: &mut i64,
) -> CardValues {
    let data = match (card.stability, card.difficulty) {
        (Some(s), Some(d)) if s.is_finite() && d.is_finite() => json!({"s": s, "d": d}).to_string(),
        _ => String::new(),
    };
    let day = |moment: DateTime<Utc>| (clock.day_of(moment) - first_day).num_days();
    // The days between the last review and the next, at least one.
    let interval = |due: DateTime<Utc>| {
        let last = card.last_review_at.unwrap_or(due);
        (day(due) - day(last)).max(1)
    };
    let due_at = card.due_at.or(card.last_review_at);
    match (card.state.as_str(), due_at) {
        ("learning", Some(due)) => {
            let remaining = (card.steps as i64 - i64::from(card.step)).max(1);
            CardValues {
                kind: 1,
                queue: 1,
                due: due.timestamp(),
                interval: 0,
                factor: FACTOR,
                left: remaining * 1000 + remaining,
                data,
            }
        }
        ("relearning", Some(due)) => CardValues {
            kind: 3,
            queue: 1,
            due: due.timestamp(),
            interval: interval(due),
            factor: FACTOR,
            left: 1001,
            data,
        },
        ("review", Some(due)) => CardValues {
            kind: 2,
            queue: 2,
            due: day(due),
            interval: interval(due),
            factor: FACTOR,
            left: 0,
            data,
        },
        _ => {
            *new_position += 1;
            CardValues {
                kind: 0,
                queue: 0,
                due: *new_position,
                interval: 0,
                factor: 0,
                left: 0,
                data,
            }
        }
    }
}

fn deck_json(id: i64, name: &str, now: DateTime<Utc>) -> Value {
    json!({
        "id": id, "name": name, "mod": now.timestamp(), "usn": 0, "collapsed": false,
        "browserCollapsed": false, "desc": "", "dyn": 0, "conf": 1, "extendNew": 0,
        "extendRev": 0, "lrnToday": [0, 0], "newToday": [0, 0], "revToday": [0, 0],
        "timeToday": [0, 0],
    })
}

/// A note type as Anki stores it: one template for each layout.
fn model_json(kind: &NoteType, id: i64, deck: i64, now: DateTime<Utc>) -> Value {
    let field_names = |names: &[String]| {
        names
            .iter()
            .map(|name| format!("{{{{{name}}}}}"))
            .collect::<Vec<_>>()
    };
    let index = |name: &String| kind.fields.iter().position(|field| field == name);
    let fields: Vec<Value> = kind
        .fields
        .iter()
        .enumerate()
        .map(|(ord, name)| {
            json!({"name": name, "ord": ord, "sticky": false, "rtl": false, "font": "Arial",
                   "size": 20, "media": []})
        })
        .collect();
    let templates: Vec<Value> = kind
        .layouts
        .iter()
        .enumerate()
        .map(|(ord, layout)| {
            let front = field_names(&layout.front).join("<br>");
            let back = format!(
                "{{{{FrontSide}}}}<hr id=answer>{}",
                field_names(&layout.back).join("<br>")
            );
            json!({"name": format!("Card {}", ord + 1), "ord": ord, "qfmt": front, "afmt": back,
                   "bqfmt": "", "bafmt": "", "did": null, "bfont": "", "bsize": 0})
        })
        .collect();
    let required: Vec<Value> = kind
        .layouts
        .iter()
        .enumerate()
        .map(|(ord, layout)| {
            let used: Vec<usize> = layout.front.iter().filter_map(index).collect();
            json!([ord, "any", used])
        })
        .collect();
    json!({
        "id": id, "name": kind.name, "type": 0, "mod": now.timestamp(), "usn": 0, "sortf": 0,
        "did": deck, "tmpls": templates, "flds": fields, "req": required, "tags": [], "vers": [],
        "css": ".card { font-family: arial; font-size: 20px; text-align: center; \
                color: black; background-color: white; }",
        "latexPre": "\\documentclass[12pt]{article}\n\\special{papersize=3in,5in}\n\
                     \\usepackage[utf8]{inputenc}\n\\usepackage{amssymb,amsmath}\n\
                     \\pagestyle{empty}\n\\setlength{\\parindent}{0in}\n\\begin{document}\n",
        "latexPost": "\\end{document}", "latexsvg": false,
    })
}

/// The id of a note type: the same in every export, so that Anki sees one type.
fn model_id(id: Uuid) -> i64 {
    // 52 bits, so that it is an exact number in every language.
    (id.as_u128() as i64 & ((1 << 52) - 1)).max(1)
}

/// A field as Anki shows it: text, not HTML, with line breaks.
fn html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\n', "<br>")
}

/// The first 8 hex digits of the SHA-1 of the first field, as a number.
fn checksum(first_field: &str) -> i64 {
    let digest = Sha1::digest(first_field.as_bytes());
    i64::from(u32::from_be_bytes([
        digest[0], digest[1], digest[2], digest[3],
    ]))
}

/// Anki's id of a note across collections: the same note always has the same one.
fn guid(note: Uuid) -> String {
    let bits = note.as_u128();
    let mut number = (bits >> 64) as u64 ^ bits as u64;
    let mut digits = Vec::new();
    while number > 0 {
        digits.push(BASE91[(number % 91) as usize]);
        number /= 91;
    }
    digits.reverse();
    String::from_utf8(digits).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_becomes_html() {
        assert_eq!(
            html("a<b & \"c\"\r\nd\ne"),
            "a&lt;b &amp; &quot;c&quot;<br>d<br>e"
        );
    }

    #[test]
    fn the_checksum_is_the_start_of_the_sha1() {
        // SHA-1 of "abc" is a9993e36...
        assert_eq!(checksum("abc"), 0xa9993e36);
    }

    #[test]
    fn a_file_has_no_characters_a_file_system_refuses() {
        assert_eq!(file_name("Turkish::A/B: C?"), "A_B_ C_.apkg");
        assert_eq!(file_name("..."), "deck.apkg");
    }

    #[test]
    fn ids_that_collide_move_on() {
        let mut ids = Ids::default();
        let moment: DateTime<Utc> = "2026-12-14T10:00:00Z".parse().unwrap();
        assert_eq!(ids.at(moment) + 1, ids.at(moment));
    }

    #[test]
    fn the_private_directory_goes_with_its_content() {
        let dir = TempDir::new().unwrap();
        let path = dir.0.clone();
        std::fs::write(path.join("collection.anki2"), b"x").unwrap();
        assert!(path.exists());
        drop(dir);
        assert!(!path.exists());
    }
}
