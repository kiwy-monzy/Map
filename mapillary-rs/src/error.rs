//! Errors for every fallible operation in the crate.

use thiserror::Error;

/// Crate-wide error type.
#[derive(Debug, Error)]
pub enum Error {
    /// HTTP transport failure.
    #[error("http error: {0}")]
    Http(#[from] crate::http::Error),

    /// API answered with a non-2xx status.
    #[error("mapillary api {status}: {body}")]
    Api {
        /// HTTP status code.
        status: crate::http::StatusCode,
        /// Raw response body (usually a JSON `MLYApiException` payload).
        body: String,
    },

    /// Caller passed something invalid (empty token, bad bbox, …).
    #[error("invalid parameter `{param}`: {reason}")]
    InvalidParam {
        /// Parameter name.
        param: &'static str,
        /// Why it was rejected.
        reason: String,
    },

    /// MVT tile bytes could not be decoded.
    #[error("tile decode error: {0}")]
    TileDecode(String),

    /// Filesystem failure while reading/writing the `assets/` tree.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON (de)serialization failure.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    /// Image rasterization / PNG encoding failure.
    #[error("image error: {0}")]
    Image(String),
}

/// Convenience alias.
pub type Result<T> = std::result::Result<T, Error>;
