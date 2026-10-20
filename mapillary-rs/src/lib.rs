//! `mapillary-rs`: Rust client for the Mapillary API v4 — vendored into
//! ArchCraft (patched: ureq transport via [`http`] instead of reqwest).
//!
//! Two roots, same as the official docs:
//! - Graph metadata:  `https://graph.mapillary.com` (token via `Authorization: OAuth <token>` header)
//! - Vector tiles:    `https://tiles.mapillary.com` (token via `?access_token=` query param)

pub mod auth;
pub mod client;
pub mod config;
pub mod error;
pub mod http;
pub mod model;
pub mod terrain;
pub mod tiles;

pub use auth::{ClientToken, UserToken};
pub use client::{AssetDirs, MapillaryClient};
pub use config::Config;
pub use error::Error;
