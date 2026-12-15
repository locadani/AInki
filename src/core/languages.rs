//! The languages a deck can use. Filled by a migration.

use serde::Serialize;
use sqlx::PgPool;

use super::Result;

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Language {
    pub code: String,
    /// The app names languages itself where the browser can; the AI gets this.
    pub english_name: String,
}

pub async fn list(pool: &PgPool) -> Result<Vec<Language>> {
    let languages =
        sqlx::query_as("select code, english_name from languages order by english_name")
            .fetch_all(pool)
            .await?;
    Ok(languages)
}
