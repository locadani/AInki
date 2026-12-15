use sqlx::PgPool;

use super::Result;

/// Opens the connection pool and brings the database schema up to date.
pub async fn connect(url: &str) -> Result<PgPool> {
    let pool = PgPool::connect(url).await?;
    sqlx::migrate!()
        .run(&pool)
        .await
        .map_err(sqlx::Error::from)?;
    Ok(pool)
}
