//! Authentication: client tokens and the OAuth2 user-token flow.
//!
//! Mapillary knows two token kinds (see API docs, "Authentication"):
//!
//! | kind | looks like | how to send | good for |
//! |------|-----------|-------------|----------|
//! | client token | `MLY\|app_id\|secret` | `?access_token=` on tiles (**preferred** there), or `Authorization: OAuth` header on Graph | tiles, public reads |
//! | user token | opaque bearer | `Authorization: OAuth` header (**never** in query strings) | `/me`, uploads, private org data |
//!
//! User tokens expire — see [`refresh_user_token`] and the `03_oauth` example.

use crate::error::{Error, Result};

/// Newtype for a dashboard client token (`MLY|…`).
#[derive(Debug, Clone)]
pub struct ClientToken(String);

/// Newtype for an OAuth2 user token (opaque bearer).
#[derive(Debug, Clone)]
pub struct UserToken(String);

impl ClientToken {
    /// Build from anything string-like. Rejects empties so a missing
    /// env var fails fast instead of producing cryptic 400s.
    pub fn new(token: impl Into<String>) -> Result<Self> {
        let token = token.into();
        if token.trim().is_empty() {
            return Err(Error::InvalidParam {
                param: "client_token",
                reason: "token is empty (set MAPILLARY_TOKEN?)".into(),
            });
        }
        Ok(Self(token))
    }

    /// Read from an environment variable (e.g. `MAPILLARY_TOKEN`).
    pub fn from_env(var: &str) -> Result<Self> {
        let raw = std::env::var(var).map_err(|_| Error::InvalidParam {
            param: "env",
            reason: format!("environment variable {var} is not set"),
        })?;
        Self::new(raw)
    }

    /// Expose the raw token (needed to build tile URLs).
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl UserToken {
    /// Build from anything string-like. Rejects empties.
    pub fn new(token: impl Into<String>) -> Result<Self> {
        let token = token.into();
        if token.trim().is_empty() {
            return Err(Error::InvalidParam {
                param: "user_token",
                reason: "token is empty".into(),
            });
        }
        Ok(Self(token))
    }

    /// Expose the raw bearer value.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

/// Successful response of the `POST /token` exchange / refresh calls.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct TokenResponse {
    /// The new user access token.
    pub access_token: String,
    /// Lifetime in seconds from issuance.
    pub expires_in: u64,
    /// Always `"bearer"`.
    pub token_type: String,
}

/// Build the URL the user must open to authorize your app.
///
/// Mirrors `GET https://www.mapillary.com/connect`.
/// Scopes: any subset of `read`, `write`, `upload`.
pub fn authorize_url(
    client_id: &str,
    redirect_uri: &str,
    scopes: &[&str],
    state: Option<&str>,
) -> String {
    let mut url = format!(
        "https://www.mapillary.com/connect?client_id={client_id}&redirect_uri={redirect_uri}&response_type=code&scope={}",
        scopes.join("+")
    );
    if let Some(state) = state {
        url.push_str(&format!("&state={state}"));
    }
    url
}

fn token_endpoint() -> String {
    format!("{}/token", crate::client::GRAPH_API)
}

/// Exchange an authorization `code` for a [`UserToken`].
///
/// Auth on this call is the **client secret** in the header:
/// `Authorization: OAuth <client_secret>`.
pub fn exchange_code(
    http: &crate::http::Client,
    client_id: &str,
    client_secret: &str,
    code: &str,
    redirect_uri: Option<&str>,
) -> Result<TokenResponse> {
    let mut body = serde_json::json!({
        "grant_type": "authorization_code",
        "code": code,
        "client_id": client_id,
    });
    if let Some(uri) = redirect_uri {
        body["redirect_uri"] = serde_json::Value::String(uri.to_string());
    }
    let resp = http
        .post(token_endpoint())
        .header("Authorization", format!("OAuth {client_secret}"))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()?;
    crate::client::check_response(resp)?
        .json::<TokenResponse>()
        .map_err(Error::Http)
}

/// Refresh an expiring user token: the *current* user token goes in as
/// `refresh_token` with `grant_type == "refresh_token"`.
pub fn refresh_user_token(
    http: &crate::http::Client,
    client_id: &str,
    client_secret: &str,
    current: &UserToken,
) -> Result<TokenResponse> {
    let body = serde_json::json!({
        "grant_type": "refresh_token",
        "refresh_token": current.expose(),
        "client_id": client_id,
    });
    let resp = http
        .post(token_endpoint())
        .header("Authorization", format!("OAuth {client_secret}"))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()?;
    crate::client::check_response(resp)?
        .json::<TokenResponse>()
        .map_err(Error::Http)
}
