//! Notes and the cards made from them. A note is its deck owner's; to everyone
//! else, and once deleted, it does not exist.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use super::{Error, Result, decks};

pub(super) const MAX_FIELD_CHARS: usize = 10_000;
/// The only note type there is: word, translation and explanation.
const NOTE_TYPE: &str = "Language";

/// What a note says.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Fields {
    pub word: String,
    pub translation: String,
    pub explanation: String,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Note {
    pub id: Uuid,
    pub deck_id: Uuid,
    #[serde(flatten)]
    #[sqlx(flatten)]
    pub fields: Fields,
}

/// A note in the list of a deck.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct NoteRow {
    pub id: Uuid,
    pub word: String,
    pub translation: String,
}

/// The fields as they are stored: without surrounding spaces.
fn checked(fields: &Fields) -> Result<[&str; 3]> {
    let trimmed =
        [&fields.word, &fields.translation, &fields.explanation].map(|field| field.trim());
    let [word, translation, _] = trimmed;
    if word.is_empty() || translation.is_empty() {
        Err(Error::EmptyFields)
    } else if trimmed
        .iter()
        .any(|field| field.chars().count() > MAX_FIELD_CHARS)
    {
        Err(Error::Invalid)
    } else {
        Ok(trimmed)
    }
}

/// Makes the note and a new card for every layout. The app chooses the id, so
/// that the same save sent twice makes one note: a repeat changes nothing.
pub async fn create(
    pool: &PgPool,
    user_id: Uuid,
    deck_id: Uuid,
    note_id: Uuid,
    fields: &Fields,
) -> Result<()> {
    let [word, translation, explanation] = checked(fields)?;
    let mut tx = pool.begin().await?;
    // A delete of the deck waits for the note, or the note finds the deck gone.
    decks::lock_tree(&mut tx, user_id).await?;
    decks::find(&mut *tx, user_id, deck_id).await?;
    let made = sqlx::query(
        "insert into notes (id, deck_id, note_type_id, fields)
         select $1, $2, id, jsonb_build_object(
             'Word', $3::text, 'Translation', $4::text, 'Explanation', $5::text)
         from note_types where name = $6
         on conflict (id) do nothing",
    )
    .bind(note_id)
    .bind(deck_id)
    .bind(word)
    .bind(translation)
    .bind(explanation)
    .bind(NOTE_TYPE)
    .execute(&mut *tx)
    .await?;
    if made.rows_affected() == 0 {
        // The id is taken: by this save, sent before, or by someone else.
        let own: bool = sqlx::query_scalar(
            "select exists (select from notes n join decks d on d.id = n.deck_id
             where n.id = $2 and d.user_id = $1)",
        )
        .bind(user_id)
        .bind(note_id)
        .fetch_one(&mut *tx)
        .await?;
        return if own { Ok(()) } else { Err(Error::NotFound) };
    }
    sqlx::query(
        "insert into cards (note_id, layout_id)
         select n.id, l.id from notes n
         join card_layouts l on l.note_type_id = n.note_type_id
         where n.id = $1",
    )
    .bind(note_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// A text as words are compared, in SQL: without capitals, and with Turkish I,
/// ı, İ and i all counting as i. `lower` alone keeps ı and i apart, and a phone
/// may capitalise the first letter of what is typed.
macro_rules! folded {
    ($text:literal) => {
        concat!("lower(translate(", $text, ", 'İı', 'ii'))")
    };
}

/// The notes of the deck and of every deck inside it whose word or translation
/// holds `query`, without the spaces around it, oldest first. An empty query
/// finds them all.
pub async fn search(
    pool: &PgPool,
    user_id: Uuid,
    deck_id: Uuid,
    query: &str,
) -> Result<Vec<NoteRow>> {
    // Only the user's decks, so only the user's notes.
    let decks = decks::subtree(pool, user_id, deck_id).await?;
    // `strpos`, unlike `like`, gives no character a meaning of its own.
    let notes = sqlx::query_as(concat!(
        "select id, fields->>'Word' as word, fields->>'Translation' as translation
         from notes
         where deck_id = any($1) and deleted_at is null
             and (strpos(",
        folded!("fields->>'Word'"),
        ", ",
        folded!("$2"),
        ") > 0 or strpos(",
        folded!("fields->>'Translation'"),
        ", ",
        folded!("$2"),
        ") > 0)
         order by created_at, id",
    ))
    .bind(decks)
    .bind(query.trim())
    .fetch_all(pool)
    .await?;
    Ok(notes)
}

/// The notes of this deck alone whose word is `word`, without the spaces around
/// it, oldest first. An empty word finds none: every note has a word.
pub async fn same_word(
    pool: &PgPool,
    user_id: Uuid,
    deck_id: Uuid,
    word: &str,
) -> Result<Vec<Note>> {
    decks::find(pool, user_id, deck_id).await?;
    let notes = sqlx::query_as(concat!(
        "select id, deck_id, fields->>'Word' as word,
             fields->>'Translation' as translation, fields->>'Explanation' as explanation
         from notes
         where deck_id = $1 and deleted_at is null and ",
        folded!("fields->>'Word'"),
        " = ",
        folded!("$2"),
        " order by created_at, id",
    ))
    .bind(deck_id)
    .bind(word.trim())
    .fetch_all(pool)
    .await?;
    Ok(notes)
}

pub async fn get(pool: &PgPool, user_id: Uuid, id: Uuid) -> Result<Note> {
    sqlx::query_as(
        "select n.id, n.deck_id, n.fields->>'Word' as word,
             n.fields->>'Translation' as translation, n.fields->>'Explanation' as explanation
         from notes n join decks d on d.id = n.deck_id
         where n.id = $2 and d.user_id = $1 and n.deleted_at is null and d.deleted_at is null",
    )
    .bind(user_id)
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or(Error::NotFound)
}

/// Changes what the note says. Its cards keep their schedules.
pub async fn update(pool: &PgPool, user_id: Uuid, id: Uuid, fields: &Fields) -> Result<()> {
    let [word, translation, explanation] = checked(fields)?;
    let updated = sqlx::query(
        "update notes n set fields = jsonb_build_object(
             'Word', $3::text, 'Translation', $4::text, 'Explanation', $5::text)
         from decks d
         where n.deck_id = d.id and n.id = $2 and d.user_id = $1
             and n.deleted_at is null and d.deleted_at is null",
    )
    .bind(user_id)
    .bind(id)
    .bind(word)
    .bind(translation)
    .bind(explanation)
    .execute(pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// Marks the note and its cards as deleted. Reviews are kept.
pub async fn delete(pool: &PgPool, user_id: Uuid, id: Uuid) -> Result<()> {
    let mut tx = pool.begin().await?;
    // A delete of the deck marks the same rows.
    decks::lock_tree(&mut tx, user_id).await?;
    let deleted = sqlx::query(
        "update notes n set deleted_at = now()
         from decks d
         where n.deck_id = d.id and n.id = $2 and d.user_id = $1
             and n.deleted_at is null and d.deleted_at is null",
    )
    .bind(user_id)
    .bind(id)
    .execute(&mut *tx)
    .await?;
    if deleted.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    sqlx::query("update cards set deleted_at = now() where note_id = $1 and deleted_at is null")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
