//! Rules and database access. Nothing here knows about HTTP or Axum.

pub mod db;
mod error;

pub use error::{Error, Result};
