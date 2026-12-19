//! How much a user may spend on AI, and how much of it is used up. The limit of
//! a month is the user's own, else the default one; a day has a twentieth of it.
//! A month is a calendar month in UTC. A day begins at midnight where the user
//! is: the hour at which their study day starts has no say.
//!
//! What the allowance no longer covers is paid with credits, which have no
//! limit of their own. What credits paid does not count against the allowance.

use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::{Error, Result, credits, time::DayClock};

/// The daily limit is this part of the monthly one: 5%.
const DAYS_SHARE: i64 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Period {
    Day,
    Month,
}

/// Money in micros of a dollar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LimitStatus {
    pub used_today: i64,
    pub left_today: i64,
    pub used_month: i64,
    pub left_month: i64,
    /// What is left of the credits that can be used.
    pub credits: i64,
    /// The limit with nothing left, the month's if both, when there are no
    /// credits either: no call may start.
    #[serde(rename = "period")]
    pub reached: Option<Period>,
}

/// The user's time zone and the monthly limit in force for them.
async fn zone_and_monthly(pool: &PgPool, user_id: Uuid) -> Result<(String, i64)> {
    sqlx::query_as(
        "select u.time_zone,
             coalesce(u.monthly_limit_micros, s.default_monthly_limit_micros)
         from users u cross join app_settings s
         where u.id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or(Error::NotFound)
}

/// What one top-up that can be used still holds.
#[derive(Debug, Serialize)]
pub struct CreditLeft {
    pub left_micros: i64,
    pub last_day: Option<NaiveDate>,
}

/// What a user is told they have, in micros of a dollar.
#[derive(Debug, Serialize)]
pub struct Allowance {
    pub month_limit: i64,
    pub left_month: i64,
    pub day_limit: i64,
    pub left_today: i64,
    pub credits: i64,
    /// The top-ups that can be used, in the order they are used.
    pub topups: Vec<CreditLeft>,
}

pub async fn allowance(pool: &PgPool, user_id: Uuid, now: DateTime<Utc>) -> Result<Allowance> {
    let (_, month_limit) = zone_and_monthly(pool, user_id).await?;
    let status = status(pool, user_id, now).await?;
    let topups = credits::active(credits::list(pool, user_id, now).await?)
        .into_iter()
        .map(|topup| CreditLeft {
            left_micros: topup.left_micros,
            last_day: topup.last_day,
        })
        .collect();
    Ok(Allowance {
        month_limit,
        left_month: status.left_month,
        day_limit: month_limit / DAYS_SHARE,
        left_today: status.left_today,
        credits: status.credits,
        topups,
    })
}

/// Where the user stands at `now`.
pub async fn status(pool: &PgPool, user_id: Uuid, now: DateTime<Utc>) -> Result<LimitStatus> {
    let (zone, monthly) = zone_and_monthly(pool, user_id).await?;
    let clock = DayClock {
        // Only known zones are stored.
        zone: zone.parse().unwrap_or(chrono_tz::UTC),
        start_hour: 0,
    };
    let today = clock.start_of(clock.day_of(now));
    let month = now
        .date_naive()
        .with_day(1)
        .expect("every month has a 1st")
        .and_time(NaiveTime::MIN)
        .and_utc();

    // Around the 1st, today can begin in the month before this one.
    let (used_today, used_month): (i64, i64) = sqlx::query_as(
        "select coalesce(sum(c.cost_micros - d.micros) filter (where c.at >= $2), 0)::bigint,
             coalesce(sum(c.cost_micros - d.micros) filter (where c.at >= $3), 0)::bigint
         from ai_costs c
         cross join lateral (
             select coalesce(sum(micros), 0) as micros from credit_draws where cost_id = c.id
         ) d
         where c.user_id = $1 and c.at >= least($2, $3)",
    )
    .bind(user_id)
    .bind(today)
    .bind(month)
    .fetch_one(pool)
    .await?;

    let left_month = (monthly - used_month).max(0);
    let left_today = (monthly / DAYS_SHARE - used_today).clamp(0, left_month);
    let credits = credits::list(pool, user_id, now)
        .await?
        .iter()
        .filter(|topup| topup.state == credits::State::Active)
        .map(|topup| topup.left_micros)
        .sum();
    let reached = if credits > 0 {
        None
    } else if left_month == 0 {
        Some(Period::Month)
    } else if left_today == 0 {
        Some(Period::Day)
    } else {
        None
    };
    Ok(LimitStatus {
        used_today,
        left_today,
        used_month,
        left_month,
        credits,
        reached,
    })
}
