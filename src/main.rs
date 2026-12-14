use std::sync::Arc;

use anki::{AppState, build_router, config::Config, core};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A .env file is optional; real environment variables win over it.
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt::init();

    let config = Config::from_env();
    let pool = core::db::connect(&config.database_url).await?;
    let listener = tokio::net::TcpListener::bind(&config.bind).await?;
    tracing::info!("listening on {}", config.bind);

    let state = AppState {
        pool,
        config: Arc::new(config),
    };
    axum::serve(listener, build_router(state)).await?;
    Ok(())
}
