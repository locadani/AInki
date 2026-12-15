//! Who is logged in. Sessions live in the database, so a restart logs nobody out.

use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use super::{Result, token};

/// A session ends this long after it was last used.
pub const LIFETIME_DAYS: i32 = 90;

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct CurrentUser {
    pub id: Uuid,
    pub is_admin: bool,
}

/// Starts a session and returns its token.
pub async fn create(pool: &PgPool, user_id: Uuid) -> Result<String> {
    let token = token::new();
    sqlx::query(
        "insert into sessions (token_hash, user_id, expires_at)
         values ($1, $2, now() + make_interval(days => $3))",
    )
    .bind(token::digest(&token))
    .bind(user_id)
    .bind(LIFETIME_DAYS)
    .execute(pool)
    .await?;
    Ok(token)
}

/// The user of a live session, who is not suspended. Using a session extends it
/// and records that the user was here.
pub async fn user(pool: &PgPool, token: &str) -> Result<Option<CurrentUser>> {
    let user = sqlx::query_as(
        "with used as (
             update sessions s set expires_at = now() + make_interval(days => $2)
             from users u
             where s.token_hash = $1 and s.expires_at > now()
                 and u.id = s.user_id and not u.suspended
             returning s.user_id
         )
         update users set last_seen_at = now() from used
         where users.id = used.user_id
         returning users.id, users.is_admin",
    )
    .bind(token::digest(token))
    .bind(LIFETIME_DAYS)
    .fetch_optional(pool)
    .await?;
    Ok(user)
}

pub async fn end(pool: &PgPool, token: &str) -> Result<()> {
    sqlx::query("delete from sessions where token_hash = $1")
        .bind(token::digest(token))
        .execute(pool)
        .await?;
    Ok(())
}

/// Ends every session of a user, apart from the one with the token `except`.
pub async fn end_all(db: impl PgExecutor<'_>, user_id: Uuid, except: Option<&str>) -> Result<()> {
    sqlx::query("delete from sessions where user_id = $1 and token_hash is distinct from $2")
        .bind(user_id)
        .bind(except.map(token::digest))
        .execute(db)
        .await?;
    Ok(())
}
