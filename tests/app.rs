//! The server also hands out the built web app.

mod common;

use std::{fs, path::PathBuf};

use axum::{body::to_bytes, http::Method};
use serde_json::json;
use sqlx::PgPool;

const PAGE: &str = "<!doctype html><title>the app</title>";

/// A folder like the one the app is built into, removed again when dropped.
struct Build(PathBuf);

impl Build {
    /// `name` keeps the folders of tests that run side by side apart.
    fn new(name: &str) -> Build {
        let dir = std::env::temp_dir().join(format!("anki-{name}-{}", std::process::id()));
        fs::create_dir_all(dir.join("_app")).unwrap();
        fs::write(dir.join("index.html"), PAGE).unwrap();
        fs::write(dir.join("_app/start.js"), "start()").unwrap();
        Build(dir)
    }
}

impl Drop for Build {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

async fn get(client: &mut common::Client, path: &str) -> (u16, String) {
    let response = client
        .send_raw(Method::GET, path, None, String::new())
        .await;
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

#[sqlx::test]
async fn every_screen_of_the_app_gets_the_page(pool: PgPool) {
    let build = Build::new("screens");
    let mut client = common::Client::serving(pool, build.0.clone());
    for path in ["/", "/decks/abc", "/invite/some-token", "/apiary"] {
        assert_eq!(
            get(&mut client, path).await,
            (200, PAGE.to_string()),
            "{path}"
        );
    }
}

#[sqlx::test]
async fn the_files_of_the_app_are_served(pool: PgPool) {
    let build = Build::new("files");
    let mut client = common::Client::serving(pool, build.0.clone());
    assert_eq!(
        get(&mut client, "/_app/start.js").await,
        (200, "start()".to_string())
    );
}

#[sqlx::test]
async fn unknown_api_paths_are_not_the_app(pool: PgPool) {
    let build = Build::new("api");
    let mut client = common::Client::serving(pool, build.0.clone());
    for path in ["/api/nope", "/api/nope/deeper", "/api", "/api/"] {
        let (status, body) = client.get(path).await;
        assert_eq!(status, 404, "{path}");
        assert_eq!(body, json!({"error": "not_found"}), "{path}");
    }
}
