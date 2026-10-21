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
    /// HTTP 401 — the API key was missing or wrong.
    #[error("401 Unauthorized — check NAPA_API_KEY (the public frontend key works)")]
    Unauthorized,
    #[error("403 Forbidden — the API key is valid but not allowed to do this")]
    Forbidden,
    #[error("404 Not Found — unknown NAPA id or endpoint")]
    NotFound,
    #[error("HTTP {0} — NAPA rejected the request")]
    HttpStatus(u16),
    /// The editor API (location_roads / address_by_road) needs a logged-in
    /// NAPA session cookie. The public API does not — prefer
    /// `NapaClient::roads` / `NapaClient::addresses`.
    #[error("this NAPA level needs a session cookie — set NAPA_SESSION (browser cookie of a logged-in napa.mawasiliano.go.tz session)")]
    SessionRequired,
    #[error("{0}")]
    Other(String),
}

impl From<ureq::Error> for Error {
    fn from(e: ureq::Error) -> Self {
        Error::Http(Box::new(e))
    }
}
