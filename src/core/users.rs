//! Accounts and their settings.

use serde::{Deserialize, Serialize};
use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use super::{Error, Result, links, password, sessions};

const MAX_USERNAME_CHARS: usize = 40;
const APP_LANGUAGES: [&str; 4] = ["en", "it", "de", "tr"];

/// What a user sees of their own account.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub is_admin: bool,
    pub app_language: String,
    pub day_start_hour: i16,
    pub time_zone: String,
}

/// Settings to change; what is left out stays as it is.
#[derive(Debug, Deserialize)]
pub struct Changes {
    pub app_language: Option<String>,
    pub day_start_hour: Option<i64>,
    pub time_zone: Option<String>,
}

/// An account about to be made, its input already checked.
pub(super) struct NewUser<'a> {
    pub username: &'a str,
    pub password_hash: &'a str,
    pub is_admin: bool,
    pub app_language: &'a str,
    pub time_zone: &'a str,
}

/// The username as it is stored: without surrounding spaces.
pub(super) fn checked_username(username: &str) -> Result<&str> {
    let username = username.trim();
    if username.is_empty() {
        Err(Error::EmptyFields)
    } else if is_email(username) {
        Err(Error::UsernameIsEmail)
    } else if username.chars().count() > MAX_USERNAME_CHARS {
        Err(Error::Invalid)
    } else {
        Ok(username)
    }
}

/// Shaped like `someone@example.com`: something, "@", and a domain with a dot.
fn is_email(text: &str) -> bool {
    text.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && domain
                .rsplit_once('.')
                .is_some_and(|(name, ending)| !name.is_empty() && !ending.is_empty())
    })
}

pub(super) fn checked_app_language(code: &str) -> Result<&str> {
    if APP_LANGUAGES.contains(&code) {
        Ok(code)
    } else {
        Err(Error::Invalid)
    }
}

/// The phone says which time zone it is in; a name we do not know means UTC.
fn known_time_zone(name: &str) -> &str {
    if name.parse::<chrono_tz::Tz>().is_ok() {
        name
    } else {
        "UTC"
    }
}

pub(super) async fn insert(db: impl PgExecutor<'_>, user: NewUser<'_>) -> Result<Uuid> {
    sqlx::query_scalar(
        "insert into users (username, password_hash, is_admin, app_language, time_zone)
         values ($1, $2, $3, $4, $5) returning id",
    )
    .bind(user.username)
    .bind(user.password_hash)
    .bind(user.is_admin)
    .bind(user.app_language)
    .bind(known_time_zone(user.time_zone))
    .fetch_one(db)
    .await
    .map_err(|error| match error {
        sqlx::Error::Database(ref cause) if cause.is_unique_violation() => Error::UsernameTaken,
        error => error.into(),
    })
}

/// The first admin is made with a command on the server.
pub async fn create_admin(pool: &PgPool, username: &str, password: &str) -> Result<Uuid> {
    let username = checked_username(username)?;
    password::check_new(password)?;
    let password_hash = password::hash_in_background(password.to_string()).await?;
    let user = NewUser {
        username,
        password_hash: &password_hash,
        is_admin: true,
        app_language: "en",
        time_zone: "UTC",
    };
    insert(pool, user).await
}

/// Checks a username and password, and notes where the phone now is.
pub async fn log_in(
    pool: &PgPool,
    username: &str,
    password: &str,
    time_zone: &str,
) -> Result<Uuid> {
    let username = username.trim();
    if username.is_empty() || password.is_empty() {
        return Err(Error::EmptyFields);
    }
    let found: Option<(Uuid, String, bool)> = sqlx::query_as(
        "select id, password_hash, suspended from users where lower(username) = lower($1)",
    )
    .bind(username)
    .fetch_optional(pool)
    .await?;

    let hash = found.as_ref().map(|(_, hash, _)| hash.clone());
    let right = password::verify_in_background(password.to_string(), hash).await?;
    let Some((id, _, suspended)) = found.filter(|_| right) else {
        return Err(Error::WrongLogin);
    };
    // Only who knows the password learns that the account is suspended.
    if suspended {
        return Err(Error::Suspended);
    }

    sqlx::query("update users set time_zone = $2 where id = $1")
        .bind(id)
        .bind(known_time_zone(time_zone))
        .execute(pool)
        .await?;
    Ok(id)
}

pub async fn get(pool: &PgPool, user_id: Uuid) -> Result<User> {
    sqlx::query_as(
        "select id, username, is_admin, app_language, day_start_hour, time_zone
         from users where id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or(Error::NotFound)
}

pub async fn update(pool: &PgPool, user_id: Uuid, changes: Changes) -> Result<()> {
    let app_language = changes
        .app_language
        .as_deref()
        .map(checked_app_language)
        .transpose()?;
    let day_start_hour = changes.day_start_hour.map(|hour| hour.clamp(0, 23) as i16);
    let time_zone = changes.time_zone.as_deref().map(known_time_zone);

    sqlx::query(
        "update users set
             app_language = coalesce($2, app_language),
             day_start_hour = coalesce($3, day_start_hour),
             time_zone = coalesce($4, time_zone)
         where id = $1",
    )
    .bind(user_id)
    .bind(app_language)
    .bind(day_start_hour)
    .bind(time_zone)
    .execute(pool)
    .await?;
    Ok(())
}

/// Sets a new password and ends every session but the one asking.
pub async fn change_password(
    pool: &PgPool,
    user_id: Uuid,
    current: &str,
    new: &str,
    session_token: &str,
) -> Result<()> {
    if current.is_empty() || new.is_empty() {
        return Err(Error::EmptyFields);
    }
    let stored: Option<String> =
        sqlx::query_scalar("select password_hash from users where id = $1")
            .bind(user_id)
            .fetch_optional(pool)
            .await?;
    if !password::verify_in_background(current.to_string(), stored).await? {
        return Err(Error::WrongCurrentPassword);
    }
    password::check_new(new)?;
    let hash = password::hash_in_background(new.to_string()).await?;

    let mut tx = pool.begin().await?;
    links::drop_resets(&mut *tx, user_id).await?;
    // Sessions before the user: a running request locks them in that order, and
    // the other order would deadlock with it.
    sessions::end_all(&mut *tx, user_id, Some(session_token)).await?;
    set_password_hash(&mut *tx, user_id, &hash).await?;
    tx.commit().await?;
    Ok(())
}

pub(super) async fn set_password_hash(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    hash: &str,
) -> Result<()> {
    sqlx::query("update users set password_hash = $2 where id = $1")
        .bind(user_id)
        .bind(hash)
        .execute(db)
        .await?;
    Ok(())
}
