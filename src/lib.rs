pub mod config;
pub mod core;
pub mod web;

use std::sync::Arc;

use axum::{Router, routing::any};
use sqlx::PgPool;

use crate::config::Config;

/// What every request handler can reach.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<Config>,
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .nest("/api", web::router())
        // The nested router's fallback does not cover the trailing slash.
        .route("/api/", any(web::not_found))
        .with_state(state)
}
