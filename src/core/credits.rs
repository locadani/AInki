//! Credits the admin gives by hand: each top-up, and what the AI calls take from
//! it. Nothing keeps a balance: what is left of a top-up is its amount less
//! what was drawn from it.

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use serde::Serialize;
use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use super::{Error, Result, time::DayClock};

/// What became of a top-up. If more than one fits, the first of removed,
/// expired and used up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Active,
    Expired,
    UsedUp,
    Removed,
}

/// Money in micros of a dollar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Topup {
    pub id: Uuid,
    pub amount_micros: i64,
    pub left_micros: i64,
    pub added_at: DateTime<Utc>,
    /// The last day it can be used, where the user is; None: it never expires.
    pub last_day: Option<NaiveDate>,
    /// Why the admin gave it. Only the admin is told.
    pub note: String,
    pub state: State,
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    amount_micros: i64,
    drawn: i64,
    added_at: DateTime<Utc>,
    last_day: Option<NaiveDate>,
    note: String,
    removed: bool,
    time_zone: String,
}

/// Whether the last day is over where the user is.
pub(super) fn over(last_day: NaiveDate, zone: &str, now: DateTime<Utc>) -> bool {
    let clock = DayClock {
        // Only known zones are stored.
        zone: zone.parse().unwrap_or(Tz::UTC),
        start_hour: 0,
    };
    clock.day_of(now) > last_day
}

/// The user's top-ups as they are at `now`, the newest first.
pub async fn list(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    now: DateTime<Utc>,
) -> Result<Vec<Topup>> {
    let rows: Vec<Row> = sqlx::query_as(
        "select t.id, t.amount_micros,
             coalesce((select sum(d.micros) from credit_draws d where d.topup_id = t.id), 0)::bigint
                 as drawn,
             t.added_at, t.last_day, t.note, t.removed_at is not null as removed, u.time_zone
         from topups t join users u on u.id = t.user_id
         where t.user_id = $1
         order by t.added_at desc, t.id desc",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    let topup = |row: Row| {
        let left_micros = row.amount_micros - row.drawn;
        let expired = row
            .last_day
            .is_some_and(|day| over(day, &row.time_zone, now));
        let state = if row.removed {
            State::Removed
        } else if expired {
            State::Expired
        } else if left_micros <= 0 {
            State::UsedUp
        } else {
            State::Active
        };
        Topup {
            id: row.id,
            amount_micros: row.amount_micros,
            left_micros,
            added_at: row.added_at,
            last_day: row.last_day,
            note: row.note,
            state,
        }
    };
    Ok(rows.into_iter().map(topup).collect())
}

/// The top-ups that can be used at `now`, in the order they are used: the
/// soonest to expire first, those without a last day after them.
pub fn active(list: Vec<Topup>) -> Vec<Topup> {
    let mut active: Vec<Topup> = list
        .into_iter()
        .filter(|topup| topup.state == State::Active)
        .collect();
    active.sort_by_key(|t| (t.last_day.is_none(), t.last_day, t.added_at, t.id));
    active
}

/// Gives the user credits.
pub async fn add(
    pool: &PgPool,
    user_id: Uuid,
    micros: i64,
    last_day: Option<NaiveDate>,
    note: &str,
    now: DateTime<Utc>,
) -> Result<Uuid> {
    let id = sqlx::query_scalar(
        "insert into topups (user_id, amount_micros, added_at, last_day, note)
         values ($1, $2, $3, $4, $5) returning id",
    )
    .bind(user_id)
    .bind(micros)
    .bind(now)
    .bind(last_day)
    .bind(note)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Cancels what is left of a top-up. What was drawn stays recorded.
pub async fn remove(
    pool: &PgPool,
    user_id: Uuid,
    topup_id: Uuid,
    now: DateTime<Utc>,
) -> Result<()> {
    let done = sqlx::query(
        "update topups set removed_at = coalesce(removed_at, $3) where id = $2 and user_id = $1",
    )
    .bind(user_id)
    .bind(topup_id)
    .bind(now)
    .execute(pool)
    .await?;
    if done.rows_affected() == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

/// Takes `wanted`, or all there is, from the user's credits for one AI call,
/// and says how much that was.
pub(crate) async fn draw(
    tx: &mut PgConnection,
    user_id: Uuid,
    cost_id: Uuid,
    wanted: i64,
    now: DateTime<Utc>,
) -> Result<i64> {
    let mut taken = 0;
    for topup in active(list(&mut *tx, user_id, now).await?) {
        let micros = (wanted - taken).min(topup.left_micros);
        if micros <= 0 {
            break;
        }
        sqlx::query("insert into credit_draws (cost_id, topup_id, micros) values ($1, $2, $3)")
            .bind(cost_id)
            .bind(topup.id)
            .bind(micros)
            .execute(&mut *tx)
            .await?;
        taken += micros;
    }
    Ok(taken)
}

/// Returns up to `micros` of what a call drew, to the top-up it took from last
/// first.
pub(crate) async fn give_back(tx: &mut PgConnection, cost_id: Uuid, mut micros: i64) -> Result<()> {
    let drawn: Vec<(Uuid, i64)> = sqlx::query_as(
        "select d.topup_id, d.micros
         from credit_draws d join topups t on t.id = d.topup_id
         where d.cost_id = $1
         order by t.last_day desc nulls first, t.added_at desc, t.id desc",
    )
    .bind(cost_id)
    .fetch_all(&mut *tx)
    .await?;
    for (topup_id, taken) in drawn {
        if micros <= 0 {
            break;
        }
        let change = if micros >= taken {
            "delete from credit_draws where cost_id = $1 and topup_id = $2 and $3 > 0"
        } else {
            "update credit_draws set micros = micros - $3 where cost_id = $1 and topup_id = $2"
        };
        sqlx::query(change)
            .bind(cost_id)
            .bind(topup_id)
            .bind(micros.min(taken))
            .execute(&mut *tx)
            .await?;
        micros -= taken;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test]
    async fn the_soonest_to_expire_is_used_first(pool: PgPool) {
        let user: Uuid = sqlx::query_scalar(
            "insert into users (username, password_hash) values ('anna', 'x') returning id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let cost: Uuid = sqlx::query_scalar(
            "insert into ai_costs (user_id, kind, provider, model)
             values ($1, 'new_card', 'fake', 'fake') returning id",
        )
        .bind(user)
        .fetch_one(&pool)
        .await
        .unwrap();
        let now: DateTime<Utc> = "2026-12-19T12:00:00Z".parse().unwrap();
        for last_day in [None, Some("2027-02-01"), Some("2027-01-01")] {
            let last_day = last_day.map(|day| day.parse().unwrap());
            add(&pool, user, 1_000, last_day, "", now).await.unwrap();
        }
        // No date, later date, sooner date: by date, as they are used.
        let left = async || {
            let mut all = list(&pool, user, now).await.unwrap();
            all.sort_by_key(|t| (t.last_day.is_some(), std::cmp::Reverse(t.last_day)));
            all.iter().map(|t| t.left_micros).collect::<Vec<_>>()
        };
        let mut tx = pool.begin().await.unwrap();
        draw(&mut tx, user, cost, 1_500, now).await.unwrap();
        tx.commit().await.unwrap();
        assert_eq!(left().await, [1_000, 500, 0]);

        let mut tx = pool.begin().await.unwrap();
        give_back(&mut tx, cost, 700).await.unwrap();
        tx.commit().await.unwrap();
        assert_eq!(left().await, [1_000, 1_000, 200]);
    }
}
