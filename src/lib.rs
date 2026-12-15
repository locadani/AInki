pub mod config;
pub mod core;
pub mod web;

use std::sync::Arc;

use axum::{
    Router,
    extract::Request,
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::Response,
    routing::any,
};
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

    // A file of the build that is not there is an error, never the page.
    let built = ServeDir::new(state.config.app_dir.join("_app"));

    Router::new()
        .nest("/api", web::router())
        // The nested router's fallback does not cover the trailing slash.
        .route("/api/", any(web::not_found))
        .nest_service("/_app", built)
        .fallback_service(app)
        .layer(middleware::from_fn(static_caching))
        .with_state(state)
}

/// The built files carry their content in their names, so they are kept for a
/// year. Everything else that is served, the page above all, is checked again.
async fn static_caching(request: Request, next: Next) -> Response {
    let immutable = request.uri().path().starts_with("/_app/immutable/");
    let is_api = request.uri().path() == "/api" || request.uri().path().starts_with("/api/");
    let mut response = next.run(request).await;
    if !is_api && response.status() == StatusCode::OK {
        let rule = if immutable {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        };
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static(rule));
    }
    response
}
