//! Errors returned by the Faras client.

use thiserror::Error;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    /// Boxed so the enum stays small — `ureq::Error` is ~270 bytes and would
    /// otherwise be copied into every `Result` in the crate.
    #[error("http: {0}")]
    Http(#[source] Box<ureq::Error>),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    /// HTTP 401 — the session token is missing, expired or wrong.
    #[error("401 Unauthorized — the Faras session token is missing or expired (log in again)")]
    Unauthorized,
    #[error("403 Forbidden — Faras refused the request")]
    Forbidden,
    #[error("404 Not Found — unknown Faras endpoint")]
    NotFound,
    #[error("HTTP {0} — Faras rejected the request")]
    HttpStatus(u16),
    /// The endpoint needs a session, but the client has no token yet.
    #[error("not authenticated — set FARAS_TOKEN and FARAS_USER_ID, or run `faras login`")]
    NotAuthenticated,
    /// The API answered HTTP 200 but with `success: false`.
    ///
    /// `code` is Faras' own error code (`"453"` = "no active trip").
    #[error("Faras API error{code}{message}", code = fmt_code(.code), message = fmt_message(.message))]
    Api {
        code: Option<String>,
        message: Option<String>,
    },
    /// A required field was empty.
    #[error("missing required field: {0}")]
    MissingField(&'static str),
    #[error("{0}")]
    Other(String),
}

impl From<ureq::Error> for Error {
    fn from(e: ureq::Error) -> Self {
        Error::Http(Box::new(e))
    }
}

fn fmt_code(code: &Option<String>) -> String {
    match code {
        Some(c) if !c.is_empty() => format!(" [{c}]"),
        _ => String::new(),
    }
}

fn fmt_message(message: &Option<String>) -> String {
    match message {
        Some(m) if !m.is_empty() => format!(": {m}"),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_error_renders_code_and_message() {
        let e = Error::Api {
            code: Some("453".into()),
            message: None,
        };
        assert_eq!(e.to_string(), "Faras API error [453]");

        let e = Error::Api {
            code: None,
            message: Some("no active trip".into()),
        };
        assert_eq!(e.to_string(), "Faras API error: no active trip");
    }
}
