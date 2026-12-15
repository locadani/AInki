//! The session cookie, and the extractors that require one.

use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, header, request::Parts},
};
use uuid::Uuid;

use super::error::ApiError;
use crate::{AppState, core, core::sessions};

const NAME: &str = "session";

/// The logged-in user. A handler that asks for this refuses everyone else.
#[derive(Debug, Clone, Copy)]
pub struct AuthUser {
    pub id: Uuid,
    pub is_admin: bool,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let token = token(&parts.headers).ok_or(core::Error::NotLoggedIn)?;
        let user = sessions::user(&state.pool, token)
            .await?
            .ok_or(core::Error::NotLoggedIn)?;
        Ok(AuthUser {
            id: user.id,
            is_admin: user.is_admin,
        })
    }
}

/// The logged-in admin. To anyone else who is logged in, the route is not there.
#[derive(Debug, Clone, Copy)]
pub struct AdminUser {
    pub id: Uuid,
}

impl FromRequestParts<AppState> for AdminUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let user = AuthUser::from_request_parts(parts, state).await?;
        if !user.is_admin {
            return Err(core::Error::NotFound.into());
        }
        Ok(AdminUser { id: user.id })
    }
}

/// The token the browser sent, if any.
pub(crate) fn token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == NAME)
        .map(|(_, token)| token)
}

/// A header that sets or clears the cookie.
pub(crate) type CookieHeader = (header::HeaderName, String);

/// The header that gives the browser a session token.
pub(crate) fn set_cookie(state: &AppState, token: &str) -> CookieHeader {
    let max_age = i64::from(sessions::LIFETIME_DAYS) * 24 * 60 * 60;
    cookie(token, max_age, state.config.cookie_secure)
}

/// The header that makes the browser forget it.
pub(crate) fn clear_cookie(state: &AppState) -> CookieHeader {
    cookie("", 0, state.config.cookie_secure)
}

fn cookie(token: &str, max_age: i64, secure: bool) -> CookieHeader {
    let secure = if secure { "; Secure" } else { "" };
    let value =
        format!("{NAME}={token}; Path=/; Max-Age={max_age}; HttpOnly; SameSite=Lax{secure}");
    (header::SET_COOKIE, value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cookie_is_secure_when_the_setting_says_so() {
        assert!(cookie("t", 1, true).1.ends_with("; Secure"));
        assert!(!cookie("t", 1, false).1.contains("Secure"));
    }
}
