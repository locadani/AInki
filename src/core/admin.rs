//! What the admin does: invites, users, limits, the prompt. Every function takes
//! the admin's id and checks it again: the web layer proves who is asking, and
//! this keeps a slip there from handing these powers to anyone else.

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde::Serialize;
use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use super::{
    Error, Result, credits, limits,
    links::{self, LinkKind},
    prompts, sessions, token,
};

const MAX_NOTE_CHARS: usize = 500;
const MIN_INVITE_DAYS: i64 = 1;
const MAX_INVITE_DAYS: i64 = 365;
/// A reset link works for a week.
const RESET_LINK_DAYS: i64 = 7;

/// To anyone else, these functions are not there.
pub(super) async fn check_admin(db: impl PgExecutor<'_>, admin_id: Uuid) -> Result<()> {
    let admin: Option<bool> =
        sqlx::query_scalar("select is_admin and not suspended from users where id = $1")
            .bind(admin_id)
            .fetch_optional(db)
            .await?;
    match admin {
        Some(true) => Ok(()),
        _ => Err(Error::NotFound),
    }
}

#[derive(Debug, Serialize)]
pub struct Invite {
    /// The id the list shows.
    pub id: String,
    pub token: String,
    pub expires_at: DateTime<Utc>,
}

/// A link for a new user called `name`, valid for `days` (1 to 365).
pub async fn invite(pool: &PgPool, admin_id: Uuid, name: &str, days: i64) -> Result<Invite> {
    check_admin(pool, admin_id).await?;
    if !(MIN_INVITE_DAYS..=MAX_INVITE_DAYS).contains(&days) {
        return Err(Error::Invalid);
    }
    let token = links::create_invite(pool, name, days).await?;
    let expires_at = sqlx::query_scalar("select expires_at from links where token_hash = $1")
        .bind(token::digest(&token))
        .fetch_one(pool)
        .await?;
    Ok(Invite {
        id: invite_id(&token),
        token,
        expires_at,
    })
}

/// The hex of the token's digest.
fn invite_id(token: &str) -> String {
    token::digest(token)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Anything else would make the database's `decode` fail.
fn check_invite_id(id: &str) -> Result<()> {
    if id.len() != 64 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// One invitation in the admin's list. Its link is not here: only a digest of
/// it is kept.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct InviteRow {
    /// Names the invitation to act on.
    pub id: String,
    /// Whom it is for. Invitations made before names have none.
    pub name: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
    /// Who accepted it, while that account exists.
    pub accepted_by: Option<String>,
    /// "pending", "expired" or "accepted".
    pub status: String,
}

/// The invitations, the newest first; only those of one `status` if given.
pub async fn invites(
    pool: &PgPool,
    admin_id: Uuid,
    status: Option<&str>,
) -> Result<Vec<InviteRow>> {
    check_admin(pool, admin_id).await?;
    if status.is_some_and(|status| !["pending", "expired", "accepted"].contains(&status)) {
        return Err(Error::Invalid);
    }
    let rows = sqlx::query_as(
        "select * from (
             select encode(l.token_hash, 'hex') as id, l.name, l.created_at, l.expires_at, l.used_at,
                 u.username as accepted_by,
                 case when l.used_at is not null then 'accepted'
                      when l.expires_at <= now() then 'expired'
                      else 'pending' end as status
             from links l left join users u on u.id = l.accepted_by
             where l.kind = 'invite'
         ) i
         where $1::text is null or status = $1
         order by created_at desc, id",
    )
    .bind(status)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Adds `days` (1 to 365) to an invitation that has not been accepted: to its
/// expiry, or to now when it has already expired. Returns the new expiry.
pub async fn extend_invite(
    pool: &PgPool,
    admin_id: Uuid,
    id: &str,
    days: i64,
) -> Result<DateTime<Utc>> {
    check_admin(pool, admin_id).await?;
    if !(MIN_INVITE_DAYS..=MAX_INVITE_DAYS).contains(&days) {
        return Err(Error::Invalid);
    }
    check_invite_id(id)?;
    let days = i32::try_from(days).map_err(|_| Error::Invalid)?;
    sqlx::query_scalar(
        "update links set expires_at = greatest(expires_at, now()) + make_interval(days => $2)
         where token_hash = decode($1, 'hex') and kind = 'invite' and used_at is null
         returning expires_at",
    )
    .bind(id)
    .bind(days)
    .fetch_optional(pool)
    .await?
    .ok_or(Error::NotFound)
}

/// Gives a pending invitation a new link, with the same name and expiry. The
/// old link stops working: only its digest was kept, so it cannot be shown again.
pub async fn new_invite_link(pool: &PgPool, admin_id: Uuid, id: &str) -> Result<Invite> {
    check_admin(pool, admin_id).await?;
    check_invite_id(id)?;
    let token = token::new();
    let expires_at = sqlx::query_scalar(
        "update links set token_hash = $2
         where token_hash = decode($1, 'hex') and kind = 'invite' and used_at is null
             and expires_at > now()
         returning expires_at",
    )
    .bind(id)
    .bind(token::digest(&token))
    .fetch_optional(pool)
    .await?
    .ok_or(Error::NotFound)?;
    Ok(Invite {
        id: invite_id(&token),
        token,
        expires_at,
    })
}

/// Deletes an invitation that has not been accepted, so its link stops working.
pub async fn revoke_invite(pool: &PgPool, admin_id: Uuid, id: &str) -> Result<()> {
    check_admin(pool, admin_id).await?;
    check_invite_id(id)?;
    let done = sqlx::query(
        "delete from links
         where token_hash = decode($1, 'hex') and kind = 'invite' and used_at is null",
    )
    .bind(id)
    .execute(pool)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub username: String,
    pub suspended: bool,
    pub last_seen_at: Option<DateTime<Utc>>,
    /// Spent from the start of `from` to the end of `to`, both UTC dates.
    pub cost_micros: i64,
    /// The monthly limit in force: the user's own, else the default.
    pub limit_micros: i64,
}

/// Every user, the admin too, with what they spent from `from` to `to`, both
/// days included. Someone who spent nothing shows 0.
pub async fn users(
    pool: &PgPool,
    admin_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<UserRow>> {
    check_admin(pool, admin_id).await?;
    if to < from {
        return Err(Error::Invalid);
    }
    let start = from.and_time(NaiveTime::MIN).and_utc();
    let end = to
        .succ_opt()
        .ok_or(Error::Invalid)?
        .and_time(NaiveTime::MIN)
        .and_utc();
    let rows = sqlx::query_as(
        "select u.id, u.username, u.suspended, u.last_seen_at,
             coalesce(sum(c.cost_micros), 0)::bigint as cost_micros,
             coalesce(u.monthly_limit_micros, s.default_monthly_limit_micros) as limit_micros
         from users u
         cross join app_settings s
         left join ai_costs c on c.user_id = u.id and c.at >= $1 and c.at < $2
         group by u.id, s.default_monthly_limit_micros
         order by lower(u.username), u.id",
    )
    .bind(start)
    .bind(end)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

#[derive(Debug, Serialize)]
pub struct UserPage {
    pub username: String,
    pub suspended: bool,
    pub last_seen_at: Option<DateTime<Utc>>,
    pub own_limit_micros: Option<i64>,
    pub default_limit_micros: i64,
    /// Spent of the free allowance this month (UTC), in micros.
    pub month: i64,
    /// Spent of it today, in the user's own time zone, in micros.
    pub today: i64,
    /// What is left of the credits that can be used.
    pub credits: i64,
    /// Every top-up, the newest first.
    pub topups: Vec<credits::Topup>,
}

pub async fn user_page(
    pool: &PgPool,
    admin_id: Uuid,
    user_id: Uuid,
    now: DateTime<Utc>,
) -> Result<UserPage> {
    check_admin(pool, admin_id).await?;
    let (username, suspended, last_seen_at, own_limit_micros, default_limit_micros): (
        String,
        bool,
        Option<DateTime<Utc>>,
        Option<i64>,
        i64,
    ) = sqlx::query_as(
        "select u.username, u.suspended, u.last_seen_at, u.monthly_limit_micros,
             s.default_monthly_limit_micros
         from users u cross join app_settings s where u.id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or(Error::NotFound)?;
    let status = limits::status(pool, user_id, now).await?;
    Ok(UserPage {
        username,
        suspended,
        last_seen_at,
        own_limit_micros,
        default_limit_micros,
        month: status.used_month,
        today: status.used_today,
        credits: status.credits,
        topups: credits::list(pool, user_id, now).await?,
    })
}

/// Gives a user credits: an amount, the last day they can be used if they
/// expire, and a note on why.
pub async fn add_topup(
    pool: &PgPool,
    admin_id: Uuid,
    user_id: Uuid,
    micros: i64,
    last_day: Option<NaiveDate>,
    note: &str,
    now: DateTime<Utc>,
) -> Result<Uuid> {
    check_admin(pool, admin_id).await?;
    let note = note.trim();
    if micros <= 0 || note.chars().count() > MAX_NOTE_CHARS {
        return Err(Error::Invalid);
    }
    let zone: String = sqlx::query_scalar("select time_zone from users where id = $1")
        .bind(user_id)
        .fetch_optional(pool)
        .await?
        .ok_or(Error::NotFound)?;
    if last_day.is_some_and(|day| credits::over(day, &zone, now)) {
        return Err(Error::PastDay);
    }
    credits::add(pool, user_id, micros, last_day, note, now).await
}

/// Cancels what is left of one of the user's top-ups.
pub async fn remove_topup(
    pool: &PgPool,
    admin_id: Uuid,
    user_id: Uuid,
    topup_id: Uuid,
    now: DateTime<Utc>,
) -> Result<()> {
    check_admin(pool, admin_id).await?;
    credits::remove(pool, user_id, topup_id, now).await
}

/// A user's own monthly limit; None clears it, so the default applies.
pub async fn set_limit(
    pool: &PgPool,
    admin_id: Uuid,
    user_id: Uuid,
    micros: Option<i64>,
) -> Result<()> {
    check_admin(pool, admin_id).await?;
    if micros.is_some_and(|micros| micros < 0) {
        return Err(Error::Invalid);
    }
    let done = sqlx::query("update users set monthly_limit_micros = $2 where id = $1")
        .bind(user_id)
        .bind(micros)
        .execute(pool)
        .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

pub async fn default_limit(pool: &PgPool, admin_id: Uuid) -> Result<i64> {
    check_admin(pool, admin_id).await?;
    let micros = sqlx::query_scalar("select default_monthly_limit_micros from app_settings")
        .fetch_one(pool)
        .await?;
    Ok(micros)
}

pub async fn set_default_limit(pool: &PgPool, admin_id: Uuid, micros: i64) -> Result<()> {
    check_admin(pool, admin_id).await?;
    if micros < 0 {
        return Err(Error::Invalid);
    }
    sqlx::query("update app_settings set default_monthly_limit_micros = $1")
        .bind(micros)
        .execute(pool)
        .await?;
    Ok(())
}

/// Suspends or reactivates a user. Either way their sessions end: a suspended
/// user is logged out everywhere and cannot log in; their decks and costs
/// stay. The admin cannot suspend themselves.
pub async fn set_suspended(
    pool: &PgPool,
    admin_id: Uuid,
    user_id: Uuid,
    suspended: bool,
) -> Result<()> {
    check_admin(pool, admin_id).await?;
    if suspended && user_id == admin_id {
        return Err(Error::Invalid);
    }
    let mut tx = pool.begin().await?;
    // Sessions before the user, as everywhere: see `users::change_password`.
    // Reactivating ends them too, in case one outlived the suspension.
    sessions::end_all(&mut *tx, user_id, None).await?;
    let done = sqlx::query("update users set suspended = $2 where id = $1")
        .bind(user_id)
        .bind(suspended)
        .execute(&mut *tx)
        .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    tx.commit().await?;
    Ok(())
}

/// A link that lets the user choose a new password, valid for 7 days.
pub async fn reset_link(pool: &PgPool, admin_id: Uuid, user_id: Uuid) -> Result<String> {
    check_admin(pool, admin_id).await?;
    links::create(pool, LinkKind::Reset, Some(user_id), RESET_LINK_DAYS).await
}

/// The prompt in use.
pub async fn prompt(pool: &PgPool, admin_id: Uuid) -> Result<String> {
    check_admin(pool, admin_id).await?;
    prompts::current(pool).await
}

pub async fn upload_prompt(pool: &PgPool, admin_id: Uuid, file: &[u8]) -> Result<()> {
    check_admin(pool, admin_id).await?;
    prompts::upload(pool, file).await
}

/// What was written for the learning language `code`.
pub async fn language_instructions(pool: &PgPool, admin_id: Uuid, code: &str) -> Result<String> {
    check_admin(pool, admin_id).await?;
    prompts::instructions(pool, code).await
}

pub async fn all_language_instructions(
    pool: &PgPool,
    admin_id: Uuid,
) -> Result<Vec<prompts::Instructions>> {
    check_admin(pool, admin_id).await?;
    prompts::all_instructions(pool).await
}

pub async fn set_language_instructions(
    pool: &PgPool,
    admin_id: Uuid,
    code: &str,
    body: &str,
) -> Result<()> {
    check_admin(pool, admin_id).await?;
    prompts::set_instructions(pool, code, body).await
}
