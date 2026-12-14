// Each test binary uses only some of these helpers.
#![allow(dead_code)]

use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::Duration};

use anki::{
    AppState, build_router,
    config::AiProvider,
    config::Config,
    core::{
        ai::{AiService, Prices},
        links, users,
    },
};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
    response::Response,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

/// The password of every account these helpers make.
pub const PASSWORD: &str = "password123";

/// A logged-in ordinary user.
pub async fn user(pool: &PgPool, username: &str) -> (Client, Uuid) {
    let token = links::create(pool, links::LinkKind::Invite, None, 1)
        .await
        .unwrap();
    let account = links::NewAccount {
        username: username.to_string(),
        password: PASSWORD.to_string(),
        app_language: "en".to_string(),
        time_zone: "UTC".to_string(),
    };
    let id = links::accept_invite(pool, &token, account).await.unwrap();
    (logged_in(pool, username).await, id)
}

/// A logged-in admin, named `admin`.
pub async fn admin(pool: &PgPool) -> (Client, Uuid) {
    let id = users::create_admin(pool, "admin", PASSWORD).await.unwrap();
    (logged_in(pool, "admin").await, id)
}

/// A new browser that has just logged in.
pub async fn logged_in(pool: &PgPool, username: &str) -> Client {
    let mut client = Client::new(pool.clone());
    let (status, body) = client.log_in(username, PASSWORD).await;
    assert_eq!(status, 200, "{body}");
    client
}

/// Waits until this many of the database's backends wait for a lock.
pub async fn blocked(pool: &PgPool, count: i64) {
    for _ in 0..500 {
        let waiting: i64 = sqlx::query_scalar(
            "select count(*) from pg_stat_activity
             where datname = current_database() and wait_event_type = 'Lock'",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        if waiting >= count {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("nothing is waiting for a lock");
}

fn router(pool: PgPool) -> Router {
    router_serving(pool, PathBuf::from("app/build"))
}

fn router_serving(pool: PgPool, app_dir: PathBuf) -> Router {
    build_router(state(pool, app_dir))
}

/// What the handlers of a server whose web app is in `app_dir` can reach.
pub fn state(pool: PgPool, app_dir: PathBuf) -> AppState {
    let config = Config {
        database_url: String::new(),
        bind: String::new(),
        cookie_secure: false,
        app_dir,
        ai_provider: AiProvider::OpenAi,
        prices_file: PathBuf::from("config/prices.toml"),
        openai: Default::default(),
    };
    // No AI, unless a test hands the client one.
    let prices = Prices::load(&config.prices_file).unwrap();
    let ai = AiService::new(pool.clone(), None, None, prices).unwrap();
    AppState {
        pool,
        config: Arc::new(config),
        ai,
    }
}

/// Calls the app without a network socket and keeps cookies, like a browser.
pub struct Client {
    router: Router,
    cookies: BTreeMap<String, String>,
}

impl Client {
    pub fn new(pool: PgPool) -> Self {
        Client {
            router: router(pool),
            cookies: BTreeMap::new(),
        }
    }

    /// A browser at a server whose web app is in `app_dir`.
    pub fn serving(pool: PgPool, app_dir: PathBuf) -> Self {
        Client {
            router: router_serving(pool, app_dir),
            cookies: BTreeMap::new(),
        }
    }

    /// A browser at a server whose AI is `ai`.
    pub fn using(pool: PgPool, ai: AiService) -> Self {
        let mut state = state(pool, PathBuf::from("app/build"));
        state.ai = ai;
        Client {
            router: build_router(state),
            cookies: BTreeMap::new(),
        }
    }

    /// Restarts the server; the browser keeps its cookies.
    pub fn restart(&mut self, pool: PgPool) {
        self.router = router(pool);
    }

    pub fn cookie(&self, name: &str) -> Option<&str> {
        self.cookies.get(name).map(String::as_str)
    }

    pub async fn log_in(&mut self, username: &str, password: &str) -> (StatusCode, Value) {
        let body = json!({"username": username, "password": password, "time_zone": "UTC"});
        self.post("/api/login", body).await
    }

    pub async fn get(&mut self, path: &str) -> (StatusCode, Value) {
        self.send(Method::GET, path, None).await
    }

    pub async fn post(&mut self, path: &str, json: Value) -> (StatusCode, Value) {
        self.send(Method::POST, path, Some(json)).await
    }

    pub async fn put(&mut self, path: &str, json: Value) -> (StatusCode, Value) {
        self.send(Method::PUT, path, Some(json)).await
    }

    pub async fn patch(&mut self, path: &str, json: Value) -> (StatusCode, Value) {
        self.send(Method::PATCH, path, Some(json)).await
    }

    pub async fn delete(&mut self, path: &str, json: Value) -> (StatusCode, Value) {
        self.send(Method::DELETE, path, Some(json)).await
    }

    async fn send(
        &mut self,
        method: Method,
        path: &str,
        json: Option<Value>,
    ) -> (StatusCode, Value) {
        let body = json.map(|json| json.to_string());
        let content_type = body.is_some().then_some("application/json");
        let response = self
            .send_raw(method, path, content_type, body.unwrap_or_default())
            .await;
        answer(response).await
    }

    /// Sends a recording of the type `mime`, as the app does.
    pub async fn post_audio(&mut self, path: &str, mime: &str, audio: &str) -> (StatusCode, Value) {
        const BOUNDARY: &str = "recording-boundary";
        let content_type = format!("multipart/form-data; boundary={BOUNDARY}");
        let body = format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"audio\"; \
             filename=\"recording\"\r\nContent-Type: {mime}\r\n\r\n{audio}\r\n\
             --{BOUNDARY}--\r\n"
        );
        let response = self
            .send_raw(Method::POST, path, Some(&content_type), body)
            .await;
        answer(response).await
    }

    /// For requests a well-behaved app would not send, and to read headers.
    pub async fn send_raw(
        &mut self,
        method: Method,
        path: &str,
        content_type: Option<&str>,
        body: String,
    ) -> Response {
        let mut request = Request::builder().method(method).uri(path);
        if !self.cookies.is_empty() {
            let pairs: Vec<String> = self
                .cookies
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect();
            request = request.header(header::COOKIE, pairs.join("; "));
        }
        if let Some(content_type) = content_type {
            request = request.header(header::CONTENT_TYPE, content_type);
        }

        let response = self
            .router
            .clone()
            .oneshot(request.body(Body::from(body)).unwrap())
            .await
            .unwrap();

        for cookie in response.headers().get_all(header::SET_COOKIE) {
            let mut parts = cookie.to_str().unwrap().split(';');
            let (name, value) = parts.next().unwrap().split_once('=').unwrap();
            let expired = parts.any(|part| part.trim().eq_ignore_ascii_case("Max-Age=0"));
            if value.is_empty() || expired {
                self.cookies.remove(name);
            } else {
                self.cookies.insert(name.to_string(), value.to_string());
            }
        }
        response
    }
}

/// The status and the JSON of a response.
async fn answer(response: Response) -> (StatusCode, Value) {
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("response body is not JSON")
    };
    (status, value)
}
