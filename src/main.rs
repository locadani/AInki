use std::sync::Arc;

use anki::{AppState, build_router, config::Config, core};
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
    let listener = tokio::net::TcpListener::bind(&config.bind).await?;
    tracing::info!("listening on {}", config.bind);

    let state = AppState {
        pool,
        config: Arc::new(config),
    };
    axum::serve(listener, build_router(state)).await?;
    Ok(())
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
