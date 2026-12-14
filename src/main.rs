use std::sync::Arc;

use anki::{
    AppState, build_router,
    config::{AiProvider, Config},
    core::{
        self,
        ai::{AiService, Prices, fake::Fake},
    },
};
use sqlx::PgPool;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A .env file is optional; real environment variables win over it.
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt::init();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let new_admin = match args[..] {
        [] => None,
        ["create-admin", username] => Some(username),
        _ => {
            eprintln!("usage: anki [create-admin <username>]");
            std::process::exit(2);
        }
    };

    let config = Config::from_env();
    let pool = core::db::connect(&config.database_url).await?;
    if let Some(username) = new_admin {
        return create_admin(&pool, username).await;
    }
    let ai = ai_service(&config, pool.clone())?;
    let listener = tokio::net::TcpListener::bind(&config.bind).await?;
    tracing::info!("listening on {}", config.bind);

    let state = AppState {
        pool,
        config: Arc::new(config),
        ai,
    };
    axum::serve(listener, build_router(state)).await?;
    Ok(())
}

/// The AI as the settings ask for it. A price list that cannot be read, or that
/// lacks a model in use, stops the server here.
fn ai_service(config: &Config, pool: PgPool) -> core::Result<AiService> {
    let prices = Prices::load(&config.prices_file)?;
    match config.ai_provider {
        // No real provider yet: nothing is called, and nothing is paid.
        AiProvider::OpenAi => AiService::new(pool, None, None, prices),
        AiProvider::Fake => {
            let fake = Arc::new(Fake::new());
            AiService::new(pool, Some(fake.clone()), Some(fake), prices)
        }
    }
}

/// Makes an admin account, with the password read from standard input.
async fn create_admin(pool: &PgPool, username: &str) -> Result<(), Box<dyn std::error::Error>> {
    eprintln!("Password for {username}:");
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    // Only the line ending goes: spaces can be part of a password.
    let password = line.trim_end_matches(['\r', '\n']);

    if let Err(error) = core::users::create_admin(pool, username, password).await {
        eprintln!("Not created: {error}");
        std::process::exit(1);
    }
    eprintln!("Admin {username} created.");
    Ok(())
}
