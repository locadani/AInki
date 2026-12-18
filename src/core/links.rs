//! Invitations and password resets: single-use links the admin sends by hand.

use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use super::{Error, Result, password, sessions, token, users};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkKind {
    Invite,
    Reset,
}

impl LinkKind {
    fn as_str(self) -> &'static str {
        match self {
            LinkKind::Invite => "invite",
            LinkKind::Reset => "reset",
        }
    }
}

const MAX_NAME_CHARS: usize = 40;

/// What someone accepting an invitation chooses, and what their phone says.
#[derive(Deserialize)]
pub struct NewAccount {
    pub username: String,
    pub password: String,
    pub app_language: String,
    pub time_zone: String,
}

/// Makes a link and returns its token. A reset link names an existing user; an
/// invitation names nobody.
pub async fn create(
    pool: &PgPool,
    kind: LinkKind,
    user_id: Option<Uuid>,
    expires_in_days: i64,
) -> Result<String> {
    let days = i32::try_from(expires_in_days).map_err(|_| Error::Invalid)?;
    match (kind, user_id) {
        (LinkKind::Invite, None) => {}
        (LinkKind::Reset, Some(user_id)) => {
            let exists: bool =
                sqlx::query_scalar("select exists (select 1 from users where id = $1)")
                    .bind(user_id)
                    .fetch_one(pool)
                    .await?;
            if !exists {
                return Err(Error::NotFound);
            }
        }
        _ => return Err(Error::Invalid),
    }
    insert(pool, kind, user_id, None, days).await
}

/// Letters, digits, spaces and punctuation: no emojis or other symbols. The
/// invitation screen checks the same.
fn fits_a_name(c: char) -> bool {
    c.is_alphanumeric()
        || c.is_whitespace()
        || c.is_ascii_punctuation()
        || c == '’'
        // Accents typed as marks of their own.
        || ('\u{300}'..='\u{36f}').contains(&c)
}

/// An invitation for the person called `name` (1 to 40 characters, no emojis).
pub async fn create_invite(pool: &PgPool, name: &str, expires_in_days: i64) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS || !name.chars().all(fits_a_name) {
        return Err(Error::Invalid);
    }
    let days = i32::try_from(expires_in_days).map_err(|_| Error::Invalid)?;
    insert(pool, LinkKind::Invite, None, Some(name), days).await
}

async fn insert(
    pool: &PgPool,
    kind: LinkKind,
    user_id: Option<Uuid>,
    name: Option<&str>,
    days: i32,
) -> Result<String> {
    let token = token::new();
    sqlx::query(
        "insert into links (token_hash, kind, user_id, name, expires_at)
         values ($1, $2, $3, $4, now() + make_interval(days => $5))",
    )
    .bind(token::digest(&token))
    .bind(kind.as_str())
    .bind(user_id)
    .bind(name)
    .bind(days)
    .execute(pool)
    .await?;
    Ok(token)
}

/// A new password makes the reset links not yet used worthless.
pub(super) async fn drop_resets(db: impl PgExecutor<'_>, user_id: Uuid) -> Result<()> {
    sqlx::query(
        "update links set used_at = now()
         where user_id = $1 and kind = 'reset' and used_at is null",
    )
    .bind(user_id)
    .execute(db)
    .await?;
    Ok(())
}

/// What a link is for, and whom an invitation names, if it still works.
pub async fn live_link(pool: &PgPool, token: &str) -> Result<(LinkKind, Option<String>)> {
    let found: Option<(String, Option<String>)> = sqlx::query_as(
        "select kind, name from links
         where token_hash = $1 and used_at is null and expires_at > now()",
    )
    .bind(token::digest(token))
    .fetch_optional(pool)
    .await?;
    match found {
        Some((kind, name)) if kind == "invite" => Ok((LinkKind::Invite, name)),
        Some((kind, name)) if kind == "reset" => Ok((LinkKind::Reset, name)),
        _ => Err(Error::DeadLink),
    }
}

/// Marks a working link as used and returns whom it is for. Inside a
/// transaction, so that a failure afterwards leaves the link unused.
async fn claim(db: &mut PgConnection, kind: LinkKind, token: &str) -> Result<Option<Uuid>> {
    sqlx::query_scalar(
        "update links set used_at = now()
         where token_hash = $1 and kind = $2 and used_at is null and expires_at > now()
         returning user_id",
    )
    .bind(token::digest(token))
    .bind(kind.as_str())
    .fetch_optional(db)
    .await?
    .ok_or(Error::DeadLink)
}

/// Fails with a dead link before anything costly is done for it. `claim`
/// still decides, atomically.
async fn check_alive(pool: &PgPool, kind: LinkKind, token: &str) -> Result<()> {
    let alive: bool = sqlx::query_scalar(
        "select exists (select 1 from links
         where token_hash = $1 and kind = $2 and used_at is null and expires_at > now())",
    )
    .bind(token::digest(token))
    .bind(kind.as_str())
    .fetch_one(pool)
    .await?;
    if alive { Ok(()) } else { Err(Error::DeadLink) }
}

/// Creates the account and returns its id.
pub async fn accept_invite(pool: &PgPool, token: &str, account: NewAccount) -> Result<Uuid> {
    let username = users::checked_username(&account.username)?;
    password::check_new(&account.password)?;
    let app_language = users::checked_app_language(&account.app_language)?;
    check_alive(pool, LinkKind::Invite, token).await?;
    let password_hash = password::hash_in_background(account.password.clone()).await?;

    let mut tx = pool.begin().await?;
    claim(&mut tx, LinkKind::Invite, token).await?;
    let user = users::NewUser {
        username,
        password_hash: &password_hash,
        is_admin: false,
        app_language,
        time_zone: &account.time_zone,
    };
    let id = users::insert(&mut *tx, user).await?;
    sqlx::query("update links set accepted_by = $2 where token_hash = $1")
        .bind(token::digest(token))
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(id)
}

/// Sets the password of the link's user and logs them out everywhere.
pub async fn use_reset(pool: &PgPool, token: &str, new_password: &str) -> Result<()> {
    password::check_new(new_password)?;
    check_alive(pool, LinkKind::Reset, token).await?;
    let hash = password::hash_in_background(new_password.to_string()).await?;

    let mut tx = pool.begin().await?;
    let user_id = claim(&mut tx, LinkKind::Reset, token)
        .await?
        .ok_or(Error::DeadLink)?;
    drop_resets(&mut *tx, user_id).await?;
    // Sessions before the user, as in `users::change_password`.
    sessions::end_all(&mut *tx, user_id, None).await?;
    users::set_password_hash(&mut *tx, user_id, &hash).await?;
    tx.commit().await?;
    Ok(())
}
