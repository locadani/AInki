//! Axum's `Json`, `Path`, `Query` and `Multipart`, refusing a request like everything else does:
//! with `{"error": code}` instead of technical text. Handlers use these.

use axum::{
    extract::{FromRequest, FromRequestParts, Request},
    http::{StatusCode, request::Parts},
};
use serde::de::DeserializeOwned;

use super::error::ApiError;
use crate::core::Error;

pub struct Json<T>(pub T);

impl<S, T> FromRequest<S> for Json<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, ApiError> {
        match axum::Json::<T>::from_request(request, state).await {
            Ok(axum::Json(value)) => Ok(Json(value)),
            Err(rejection) => Err(refusal(rejection.status(), rejection.body_text())),
        }
    }
}

pub struct Path<T>(pub T);

impl<S, T> FromRequestParts<S> for Path<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Send,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        match axum::extract::Path::<T>::from_request_parts(parts, state).await {
            Ok(axum::extract::Path(value)) => Ok(Path(value)),
            Err(rejection) => Err(refusal(rejection.status(), rejection.body_text())),
        }
    }
}

pub struct Query<T>(pub T);

impl<S, T> FromRequestParts<S> for Query<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        match axum::extract::Query::<T>::from_request_parts(parts, state).await {
            Ok(axum::extract::Query(value)) => Ok(Query(value)),
            Err(rejection) => Err(refusal(rejection.status(), rejection.body_text())),
        }
    }
}

/// A form with files, kept in memory. Read it with [`Form::next`].
pub struct Multipart(pub Form);

pub struct Form(axum::extract::Multipart);

/// One part of a [`Form`].
pub struct Field<'a>(axum::extract::multipart::Field<'a>);

impl<S: Send + Sync> FromRequest<S> for Multipart {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, ApiError> {
        match axum::extract::Multipart::from_request(request, state).await {
            Ok(form) => Ok(Multipart(Form(form))),
            Err(rejection) => Err(refusal(rejection.status(), rejection.body_text())),
        }
    }
}

impl Form {
    pub async fn next(&mut self) -> Result<Option<Field<'_>>, ApiError> {
        match self.0.next_field().await {
            Ok(field) => Ok(field.map(Field)),
            Err(error) => Err(refusal(error.status(), error.body_text())),
        }
    }
}

impl Field<'_> {
    pub fn name(&self) -> Option<&str> {
        self.0.name()
    }

    pub fn content_type(&self) -> Option<&str> {
        self.0.content_type()
    }

    /// All of it. Too much for the route's body limit is refused.
    pub async fn bytes(self) -> Result<Vec<u8>, ApiError> {
        match self.0.bytes().await {
            Ok(bytes) => Ok(bytes.into()),
            Err(error) => Err(refusal(error.status(), error.body_text())),
        }
    }
}

/// The app never sends such a request. A mistake on our side is still logged.
fn refusal(status: StatusCode, detail: String) -> ApiError {
    if status.is_server_error() {
        Error::Internal(detail).into()
    } else {
        Error::Invalid.into()
    }
}
