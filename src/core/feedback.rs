//! What users write to the owner.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use super::{Error, Result};

const MAX_CHARS: usize = 5_000;

pub async fn send(pool: &PgPool, user_id: Uuid, message: &str) -> Result<()> {
    if message.chars().count() > MAX_CHARS {
        return Err(Error::Invalid);
    }
    let message = message.trim();
    if message.is_empty() {
        return Err(Error::EmptyFields);
    }
    sqlx::query("insert into feedback (user_id, message) values ($1, $2)")
        .bind(user_id)
        .bind(message)
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Message {
    pub id: Uuid,
    pub username: String,
    pub at: DateTime<Utc>,
    pub message: String,
}

/// Every message, the newest first.
pub async fn list(pool: &PgPool, admin_id: Uuid) -> Result<Vec<Message>> {
    super::admin::check_admin(pool, admin_id).await?;
    let messages = sqlx::query_as(
        "select f.id, u.username, f.at, f.message
         from feedback f join users u on u.id = f.user_id
         order by f.at desc, f.id",
    )
    .fetch_all(pool)
    .await?;
    Ok(messages)
}
