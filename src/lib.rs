pub mod config;
pub mod core;
pub mod web;

use std::sync::Arc;

use axum::{Router, routing::any};
use sqlx::PgPool;
use tower_http::services::{ServeDir, ServeFile};

use crate::{config::Config, core::ai::AiService};

/// What every request handler can reach.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Arc<Config>,
    pub ai: AiService,
}

pub fn build_router(state: AppState) -> Router {
    // The web app routes in the browser, so a path that is no file of its build
    // gets its one page.
    let page = ServeFile::new(state.config.app_dir.join("index.html"));
    let app = ServeDir::new(&state.config.app_dir).fallback(page);

    Router::new()
        .nest("/api", web::router())
        // The nested router's fallback does not cover the trailing slash.
        .route("/api/", any(web::not_found))
        .fallback_service(app)
        .with_state(state)
}
