//! **bolt** — Bolt Taxi HTTP API client library.
//!
//! This crate is **stateless**: no session database. Persist credentials and
//! sessions in your app (e.g. libqaul per-user `user.db` trees).
//!
//! ## Modules
//! - [`client`] — `start_verification`, `confirm_verification`, `fetch_vehicles`
//! - [`types`] — [`Session`] / [`SessionStatus`] for request/response data
//! - [`map_view`] — viewport for polls
//! - [`vehicle`] — taxi markers
//! - [`country_infer`] — coarse ISO-3166-1 alpha-2 from lat/lng
//! - [`icons`] — embedded taxi icon PNGs (base64)

use thiserror::Error;

pub mod categories;
pub mod client;
pub mod country_infer;
pub mod icons;
pub mod map_view;
pub mod types;
pub mod vehicle;

pub use categories::{parse_categories, RideCategory};

pub use map_view::BoltMapView;
pub use types::{Session, SessionStatus};

#[derive(Error, Debug)]
pub enum BoltError {
    #[error("HTTP error: {0}")]
    HttpError(#[from] reqwest::Error),
    #[error("JSON error: {0}")]
    JsonError(#[from] serde_json::Error),
    #[error("Bolt API: {0}")]
    ApiError(String),
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, BoltError>;
