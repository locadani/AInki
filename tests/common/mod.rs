// Each test binary uses only some of these helpers.
#![allow(dead_code)]

use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

use anki::{AppState, build_router, config::Config};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;

/// Calls the app without a network socket and keeps cookies, like a browser.
pub struct Client {
    router: Router,
    cookies: BTreeMap<String, String>,
}

impl Client {
    pub fn new(pool: PgPool) -> Self {
        let config = Config {
            database_url: String::new(),
            bind: String::new(),
            cookie_secure: false,
            app_dir: PathBuf::from("app/build"),
        };
        Client {
            router: build_router(AppState {
                pool,
                config: Arc::new(config),
            }),
            cookies: BTreeMap::new(),
        }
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
        let mut request = Request::builder().method(method).uri(path);
        if !self.cookies.is_empty() {
            let pairs: Vec<String> = self
                .cookies
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect();
            request = request.header(header::COOKIE, pairs.join("; "));
        }
        let body = match json {
            Some(json) => {
                request = request.header(header::CONTENT_TYPE, "application/json");
                Body::from(json.to_string())
            }
            None => Body::empty(),
        };

        let response = self
            .router
            .clone()
            .oneshot(request.body(body).unwrap())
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

        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).expect("response body is not JSON")
        };
        (status, value)
    }
}
