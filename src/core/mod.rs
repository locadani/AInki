//! Rules and database access. Nothing here knows about HTTP or Axum.

pub mod admin;
pub mod ai;
pub mod cards_ai;
pub mod credits;
pub mod db;
pub mod decks;
mod error;
pub mod export;
pub mod feedback;
pub mod languages;
pub mod limits;
pub mod links;
pub mod notes;
pub mod password;
pub mod prompts;
pub mod scheduler;
pub mod sessions;
pub mod study;
pub mod time;
mod token;
pub mod users;

pub use error::{Error, Result};
