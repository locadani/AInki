//! How much a user may spend on AI, and how much of it is used up. The limit of
//! a month is the user's own, else the default one; a day has a twentieth of it.
//! A month is a calendar month in UTC. A day begins at midnight where the user
//! is: the hour at which their study day starts has no say.

use chrono::{DateTime, Datelike, NaiveTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::{Error, Result, time::DayClock};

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
    /// The limit with nothing left, the month's if both: no call may start.
    #[serde(rename = "period")]
    pub reached: Option<Period>,
}

/// Where the user stands at `now`.
pub async fn status(pool: &PgPool, user_id: Uuid, now: DateTime<Utc>) -> Result<LimitStatus> {
    let (zone, monthly): (String, i64) = sqlx::query_as(
        "select u.time_zone,
             coalesce(u.monthly_limit_micros, s.default_monthly_limit_micros)
         from users u cross join app_settings s
         where u.id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or(Error::NotFound)?;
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
        "select coalesce(sum(cost_micros) filter (where at >= $2), 0)::bigint,
             coalesce(sum(cost_micros) filter (where at >= $3), 0)::bigint
         from ai_costs
         where user_id = $1 and at >= least($2, $3)",
    )
    .bind(user_id)
    .bind(today)
    .bind(month)
    .fetch_one(pool)
    .await?;

    let left_today = (monthly / DAYS_SHARE - used_today).max(0);
    let left_month = (monthly - used_month).max(0);
    let reached = if left_month == 0 {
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
        reached,
    })
}
