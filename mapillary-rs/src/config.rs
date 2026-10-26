//! `config.yaml` loading: all tokens/secrets in one git-ignored file.
//!
//! Precedence for the active client token:
//! `config.yaml: client_token` → `tokens.primary` → `MAPILLARY_TOKEN` env.
//! Any YAML string may embed `${ENV_VAR}`, expanded at load time, so you
//! can keep secrets in env vars and only structure in the file.

use crate::auth::ClientToken;
use crate::error::{Error, Result};
use std::collections::HashMap;

/// OAuth app block of `config.yaml`.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct OAuthSettings {
    /// App id (middle segment of a client token).
    #[serde(default)]
    pub client_id: String,
    /// Dashboard client secret (NOT the token's third segment).
    #[serde(default)]
    pub client_secret: String,
    /// Must match the app's callback URL.
    #[serde(default = "default_redirect")]
    pub redirect_uri: String,
    /// Subset of `read`, `write`, `upload`.
    #[serde(default = "default_scopes")]
    pub scopes: Vec<String>,
}

fn default_redirect() -> String {
    "http://localhost:8080/callback".into()
}

fn default_scopes() -> Vec<String> {
    vec!["read".into()]
}

/// Defaults block of `config.yaml`.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Defaults {
    /// west, south, east, north.
    #[serde(default = "default_bbox")]
    pub bbox: (f64, f64, f64, f64),
    /// Tile zoom for sweeps (data lives at 14).
    #[serde(default = "default_zoom")]
    pub zoom: u8,
    /// How many images example 04 fetches.
    #[serde(default = "default_max_images")]
    pub max_images: usize,
}

fn default_bbox() -> (f64, f64, f64, f64) {
    (24.70, 59.40, 24.85, 59.45)
}

fn default_zoom() -> u8 {
    14
}

fn default_max_images() -> usize {
    5
}

impl Default for Defaults {
    fn default() -> Self {
        Self {
            bbox: default_bbox(),
            zoom: default_zoom(),
            max_images: default_max_images(),
        }
    }
}

/// Root of `config.yaml`.
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct Config {
    /// Default client token.
    #[serde(default)]
    pub client_token: Option<String>,
    /// Named spare tokens.
    #[serde(default)]
    pub tokens: HashMap<String, String>,
    /// OAuth app settings.
    #[serde(default)]
    pub oauth: OAuthSettings,
    /// Sweep defaults.
    #[serde(default)]
    pub defaults: Defaults,
    /// Asset store root (relative to crate dir).
    #[serde(default = "default_assets")]
    pub assets_dir: String,
}

fn default_assets() -> String {
    "assets".into()
}

impl Config {
    /// Load + `${ENV}`-expand `path` (usually `"config.yaml"`).
    pub fn load(path: &std::path::Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)?;
        let expanded = expand_env(&raw)?;
        serde_yaml::from_str(&expanded).map_err(|e| Error::InvalidParam {
            param: "config",
            reason: format!("YAML parse error: {e}"),
        })
    }

    /// Load `config.yaml` next to the crate, or fall back to an
    /// env-only config when the file is absent.
    pub fn load_or_env() -> Self {
        Self::load(std::path::Path::new("config.yaml")).unwrap_or_default()
    }

    /// The token to use: file → `tokens.primary` → `MAPILLARY_TOKEN` env.
    pub fn active_client_token(&self) -> Result<ClientToken> {
        if let Some(t) = self
            .client_token
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            return ClientToken::new(t);
        }
        if let Some(t) = self.tokens.get("primary").filter(|s| !s.trim().is_empty()) {
            return ClientToken::new(t.clone());
        }
        ClientToken::from_env("MAPILLARY_TOKEN")
    }

    /// Look up a named spare (`api_key`, `spare`, `original`, …).
    pub fn named_token(&self, name: &str) -> Result<ClientToken> {
        self.tokens
            .get(name)
            .cloned()
            .filter(|s| !s.trim().is_empty())
            .map(ClientToken::new)
            .unwrap_or(Err(Error::InvalidParam {
                param: "tokens",
                reason: format!("no token named `{name}` in config.yaml"),
            }))
    }
}

/// Expand `${VAR}` / `$VAR` against the process environment.
/// Errors on undefined variables instead of silently emptying them.
fn expand_env(input: &str) -> Result<String> {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '$' {
            out.push(c);
            continue;
        }
        let braced = chars.peek() == Some(&'{');
        if braced {
            chars.next();
        }
        let mut name = String::new();
        while let Some(&ch) = chars.peek() {
            if ch.is_alphanumeric() || ch == '_' {
                name.push(ch);
                chars.next();
            } else {
                break;
            }
        }
        if braced && chars.next() != Some('}') {
            return Err(Error::InvalidParam {
                param: "config",
                reason: "unterminated ${…} in config.yaml".into(),
            });
        }
        if name.is_empty() {
            out.push('$');
            continue;
        }
        let value = std::env::var(&name).map_err(|_| Error::InvalidParam {
            param: "config",
            reason: format!("config.yaml references undefined env var {name}"),
        })?;
        out.push_str(&value);
    }
    Ok(out)
}
