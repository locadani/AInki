//! Invitations and password resets: single-use links the admin sends by hand.

use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, PgPool};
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

/// What someone accepting an invitation chooses, and what their phone says.
#[derive(Deserialize)]
pub struct NewAccount {
    pub username: String,
    pub password: String,
    pub app_language: String,
    pub time_zone: String,
}

/// Makes a link and returns its token. A reset link names its user.
pub async fn create(
    pool: &PgPool,
    kind: LinkKind,
    user_id: Option<Uuid>,
    expires_in_days: i64,
) -> Result<String> {
    let days = i32::try_from(expires_in_days).map_err(|_| Error::Invalid)?;
    let token = token::new();
    sqlx::query(
        "insert into links (token_hash, kind, user_id, expires_at)
         values ($1, $2, $3, now() + make_interval(days => $4))",
    )
    .bind(token::digest(&token))
    .bind(kind.as_str())
    .bind(user_id)
    .bind(days)
    .execute(pool)
    .await?;
    Ok(token)
}

/// What a link is for, if it still works.
pub async fn kind_of(pool: &PgPool, token: &str) -> Result<LinkKind> {
    let kind: Option<String> = sqlx::query_scalar(
        "select kind from links
         where token_hash = $1 and used_at is null and expires_at > now()",
    )
    .bind(token::digest(token))
    .fetch_optional(pool)
    .await?;
    match kind.as_deref() {
        Some("invite") => Ok(LinkKind::Invite),
        Some("reset") => Ok(LinkKind::Reset),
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

/// Creates the account and returns its id.
pub async fn accept_invite(pool: &PgPool, token: &str, account: NewAccount) -> Result<Uuid> {
    let username = users::checked_username(&account.username)?;
    password::check_new(&account.password)?;
    let app_language = users::checked_app_language(&account.app_language)?;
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
    tx.commit().await?;
    Ok(id)
}

/// Sets the password of the link's user and logs them out everywhere.
pub async fn use_reset(pool: &PgPool, token: &str, new_password: &str) -> Result<()> {
    password::check_new(new_password)?;
    let hash = password::hash_in_background(new_password.to_string()).await?;

    let mut tx = pool.begin().await?;
    let user_id = claim(&mut tx, LinkKind::Reset, token)
        .await?
        .ok_or(Error::DeadLink)?;
    // Sessions before the user, as in `users::change_password`.
    sessions::end_all(&mut *tx, user_id, None).await?;
    users::set_password_hash(&mut *tx, user_id, &hash).await?;
    tx.commit().await?;
    Ok(())
}
