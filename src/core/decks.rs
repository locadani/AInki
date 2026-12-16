//! Decks, decks inside decks, and their settings. A deck belongs to one user;
//! to everyone else, and once deleted, it does not exist.

use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use super::{Error, Result, languages::Language};

const MAX_NAME_CHARS: usize = 100;
const MAX_FOCUS_CHARS: usize = 200;
const MAX_NOTE_CHARS: usize = 10_000;
const MAX_LEARNING_STEPS: usize = 5;
const MINUTES_PER_DAY: i64 = 24 * 60;
const LEVELS: [&str; 6] = ["A1", "A2", "B1", "B2", "C1", "C2"];
const DETAILS: [&str; 3] = ["short", "normal", "detailed"];

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Deck {
    pub id: Uuid,
    /// None for a top deck.
    pub parent_id: Option<Uuid>,
    pub name: String,
}

/// A deck to make. Only a top deck takes languages: a subdeck uses those of
/// its top deck.
#[derive(Debug, Deserialize)]
pub struct NewDeck {
    pub name: String,
    pub parent_id: Option<Uuid>,
    pub learning: Option<String>,
    pub starting: Option<String>,
    /// Only for a top deck; without them it gets the defaults.
    pub settings: Option<Settings>,
}

/// The study and AI settings of one deck: the columns of `deck_settings`.
#[derive(Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Settings {
    pub new_per_day: i64,
    pub reviews_per_day: i64,
    pub retention_percent: i64,
    /// Minutes.
    pub learning_steps: Vec<i64>,
    /// Minutes.
    pub relearning_step: i64,
    pub max_interval_years: i64,
    pub level: String,
    pub focus: String,
    pub detail: String,
    pub ai_note: String,
}

impl Settings {
    /// Pulls numbers and texts into their ranges, and refuses what the app
    /// does not offer.
    fn checked(mut self) -> Result<Self> {
        if !LEVELS.contains(&self.level.as_str()) || !DETAILS.contains(&self.detail.as_str()) {
            return Err(Error::Invalid);
        }
        self.new_per_day = self.new_per_day.clamp(0, 9999);
        self.reviews_per_day = self.reviews_per_day.clamp(0, 9999);
        self.retention_percent = self.retention_percent.clamp(70, 99);
        self.learning_steps.truncate(MAX_LEARNING_STEPS);
        if self.learning_steps.is_empty() {
            self.learning_steps.push(1);
        }
        for step in &mut self.learning_steps {
            *step = (*step).clamp(1, MINUTES_PER_DAY);
        }
        self.relearning_step = self.relearning_step.clamp(1, MINUTES_PER_DAY);
        self.max_interval_years = self.max_interval_years.clamp(1, 100);
        shorten(&mut self.focus, MAX_FOCUS_CHARS);
        shorten(&mut self.ai_note, MAX_NOTE_CHARS);
        Ok(self)
    }
}

fn shorten(text: &mut String, max: usize) {
    if let Some((end, _)) = text.char_indices().nth(max) {
        text.truncate(end);
    }
}

/// The name as it is stored: without surrounding spaces.
fn checked_name(name: &str) -> Result<&str> {
    let name = name.trim();
    if name.is_empty() {
        Err(Error::EmptyFields)
    } else if name.chars().count() > MAX_NAME_CHARS {
        Err(Error::Invalid)
    } else {
        Ok(name)
    }
}

/// The only unique names on decks are those of siblings.
fn name_error(error: sqlx::Error) -> Error {
    match error {
        sqlx::Error::Database(ref cause) if cause.is_unique_violation() => Error::DeckNameTaken,
        error => error.into(),
    }
}

/// Makes and deletes of one user's decks and notes wait for each other until
/// the end of the transaction. Otherwise a subdeck or note made during a delete
/// would survive it.
pub(super) async fn lock_tree(db: &mut PgConnection, user_id: Uuid) -> Result<()> {
    sqlx::query("select from users where id = $1 for no key update")
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(())
}

/// All of the user's decks, by name.
pub async fn list(pool: &PgPool, user_id: Uuid) -> Result<Vec<Deck>> {
    let decks = sqlx::query_as(
        "select id, parent_id, name from decks
         where user_id = $1 and deleted_at is null
         order by lower(name), name",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(decks)
}

pub(super) async fn find(db: impl PgExecutor<'_>, user_id: Uuid, id: Uuid) -> Result<Deck> {
    sqlx::query_as(
        "select id, parent_id, name from decks
         where id = $2 and user_id = $1 and deleted_at is null",
    )
    .bind(user_id)
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or(Error::NotFound)
}

/// The deck, if it is the user's.
pub async fn owned(pool: &PgPool, user_id: Uuid, id: Uuid) -> Result<Deck> {
    find(pool, user_id, id).await
}

pub async fn create(pool: &PgPool, user_id: Uuid, deck: NewDeck) -> Result<Uuid> {
    let name = checked_name(&deck.name)?;
    let languages = match deck.parent_id {
        Some(_) => None,
        None => {
            let given = |code: &Option<String>| code.clone().filter(|code| !code.is_empty());
            let both = given(&deck.learning).zip(given(&deck.starting));
            Some(both.ok_or(Error::EmptyFields)?)
        }
    };

    let settings = match deck.parent_id {
        Some(_) => None,
        None => deck.settings.map(Settings::checked).transpose()?,
    };

    let mut tx = pool.begin().await?;
    lock_tree(&mut tx, user_id).await?;
    if let Some(parent_id) = deck.parent_id {
        find(&mut *tx, user_id, parent_id).await?;
    }
    let id: Uuid = sqlx::query_scalar(
        "insert into decks (user_id, parent_id, name) values ($1, $2, $3) returning id",
    )
    .bind(user_id)
    .bind(deck.parent_id)
    .bind(name)
    .fetch_one(&mut *tx)
    .await
    .map_err(name_error)?;

    if let Some(parent_id) = deck.parent_id {
        // A copy: later changes to the parent do not follow.
        sqlx::query(
            "insert into deck_settings (deck_id, new_per_day, reviews_per_day, retention_percent,
                 learning_steps, relearning_step, max_interval_years, level, focus, detail,
                 ai_note)
             select $1, new_per_day, reviews_per_day, retention_percent, learning_steps,
                 relearning_step, max_interval_years, level, focus, detail, ai_note
             from deck_settings where deck_id = $2",
        )
        .bind(id)
        .bind(parent_id)
        .execute(&mut *tx)
        .await?;
    } else if let Some(settings) = settings {
        sqlx::query(
            "insert into deck_settings (deck_id, new_per_day, reviews_per_day, retention_percent,
                 learning_steps, relearning_step, max_interval_years, level, focus, detail,
                 ai_note)
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(id)
        .bind(settings.new_per_day)
        .bind(settings.reviews_per_day)
        .bind(settings.retention_percent)
        .bind(settings.learning_steps)
        .bind(settings.relearning_step)
        .bind(settings.max_interval_years)
        .bind(settings.level)
        .bind(settings.focus)
        .bind(settings.detail)
        .bind(settings.ai_note)
        .execute(&mut *tx)
        .await?;
    } else {
        sqlx::query("insert into deck_settings (deck_id) values ($1)")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    if let Some((learning, starting)) = languages {
        sqlx::query(
            "insert into deck_languages (deck_id, learning_code, starting_code)
             values ($1, $2, $3)",
        )
        .bind(id)
        .bind(learning)
        .bind(starting)
        .execute(&mut *tx)
        .await
        .map_err(|error| match error {
            // The app offers only the languages it got from the server.
            sqlx::Error::Database(ref cause) if cause.is_foreign_key_violation() => Error::Invalid,
            error => error.into(),
        })?;
    }
    tx.commit().await?;
    Ok(id)
}

pub async fn rename(pool: &PgPool, user_id: Uuid, id: Uuid, name: &str) -> Result<()> {
    let name = checked_name(name)?;
    let renamed = sqlx::query(
        "update decks set name = $3 where id = $2 and user_id = $1 and deleted_at is null",
    )
    .bind(user_id)
    .bind(id)
    .bind(name)
    .execute(pool)
    .await
    .map_err(name_error)?;
    if renamed.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// Marks the deck and everything inside it as deleted. Reviews and AI costs
/// are kept.
pub async fn delete(pool: &PgPool, user_id: Uuid, id: Uuid) -> Result<()> {
    let mut tx = pool.begin().await?;
    lock_tree(&mut tx, user_id).await?;
    let ids = tree(&mut *tx, user_id, id).await?;
    // `tree` holds only the user's decks.
    for statement in [
        "update cards set deleted_at = now() where deleted_at is null
         and note_id in (select id from notes where deck_id = any($1))",
        "update notes set deleted_at = now() where deleted_at is null and deck_id = any($1)",
        "update decks set deleted_at = now() where id = any($1)",
    ] {
        sqlx::query(statement).bind(&ids).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn tree(db: impl PgExecutor<'_>, user_id: Uuid, id: Uuid) -> Result<Vec<Uuid>> {
    let ids: Vec<Uuid> = sqlx::query_scalar(
        "with recursive tree (id, depth) as (
             select id, 0 from decks
             where id = $2 and user_id = $1 and deleted_at is null
             union all
             select d.id, tree.depth + 1 from decks d join tree on d.parent_id = tree.id
             where d.user_id = $1 and d.deleted_at is null
         )
         select id from tree order by depth, id",
    )
    .bind(user_id)
    .bind(id)
    .fetch_all(db)
    .await?;
    if ids.is_empty() {
        return Err(Error::NotFound);
    }
    Ok(ids)
}

/// The deck and every deck inside it, the deck itself first.
pub async fn subtree(pool: &PgPool, user_id: Uuid, id: Uuid) -> Result<Vec<Uuid>> {
    tree(pool, user_id, id).await
}

/// The language being learned and the starting language: those of the top
/// deck the deck is in.
pub async fn languages_of(
    pool: &PgPool,
    user_id: Uuid,
    deck_id: Uuid,
) -> Result<(Language, Language)> {
    let found: Option<(String, String, String, String)> = sqlx::query_as(
        "with recursive up (id, parent_id) as (
             select id, parent_id from decks
             where id = $2 and user_id = $1 and deleted_at is null
             union all
             select d.id, d.parent_id from decks d join up on d.id = up.parent_id
             where d.user_id = $1
         )
         select l.code, l.english_name, s.code, s.english_name
         from up
         join deck_languages dl on dl.deck_id = up.id
         join languages l on l.code = dl.learning_code
         join languages s on s.code = dl.starting_code
         where up.parent_id is null",
    )
    .bind(user_id)
    .bind(deck_id)
    .fetch_optional(pool)
    .await?;
    let (code, english_name, starting_code, starting_name) = found.ok_or(Error::NotFound)?;
    let learning = Language { code, english_name };
    let starting = Language {
        code: starting_code,
        english_name: starting_name,
    };
    Ok((learning, starting))
}

pub async fn settings(pool: &PgPool, user_id: Uuid, deck_id: Uuid) -> Result<Settings> {
    sqlx::query_as(
        "select s.new_per_day::bigint, s.reviews_per_day::bigint, s.retention_percent::bigint,
             s.learning_steps::bigint[], s.relearning_step::bigint, s.max_interval_years::bigint,
             s.level, s.focus, s.detail, s.ai_note
         from deck_settings s join decks d on d.id = s.deck_id
         where d.id = $2 and d.user_id = $1 and d.deleted_at is null",
    )
    .bind(user_id)
    .bind(deck_id)
    .fetch_optional(pool)
    .await?
    .ok_or(Error::NotFound)
}

pub async fn save_settings(
    pool: &PgPool,
    user_id: Uuid,
    deck_id: Uuid,
    settings: Settings,
) -> Result<()> {
    let settings = settings.checked()?;
    let saved = sqlx::query(
        "update deck_settings s set new_per_day = $3, reviews_per_day = $4,
             retention_percent = $5, learning_steps = $6, relearning_step = $7,
             max_interval_years = $8, level = $9, focus = $10, detail = $11, ai_note = $12
         from decks d
         where s.deck_id = d.id and d.id = $2 and d.user_id = $1 and d.deleted_at is null",
    )
    .bind(user_id)
    .bind(deck_id)
    .bind(settings.new_per_day)
    .bind(settings.reviews_per_day)
    .bind(settings.retention_percent)
    .bind(settings.learning_steps)
    .bind(settings.relearning_step)
    .bind(settings.max_interval_years)
    .bind(settings.level)
    .bind(settings.focus)
    .bind(settings.detail)
    .bind(settings.ai_note)
    .execute(pool)
    .await?;
    if saved.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}
