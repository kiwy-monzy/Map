//! Session handling: credentials from the environment and the on-disk session
//! file.
//!
//! A Faras session is nothing but a **token** and a **user id**. The token is
//! returned by `/userslogin` and is sent in the JSON body of every
//! authenticated call; there is no cookie and no `Authorization` header.
//!
//! Environment variables:
//!
//! | variable | meaning |
//! |---|---|
//! | `FARAS_TOKEN` | session token from `/userslogin` |
//! | `FARAS_USER_ID` | the user id that belongs to the token |
//! | `FARAS_PHONE` | local phone number, e.g. `700000000` |
//! | `FARAS_COUNTRY_PHONE_CODE` | dialling code, default `+255` |
//! | `FARAS_DEVICE_ID` | install id the app sends with every login |
//! | `FARAS_DEVICE_TOKEN` | FCM push token |
//! | `FARAS_APP_VERSION` | app version, default `2.1.15` |
//! | `FARAS_LANGUAGE_CODE` | language, default `en` |
//! | `FARAS_DEVICE_TYPE` | `ios` or `android`, default `ios` |
//! | `FARAS_DEVICE_TIMEZONE` | default `Africa/Dar_es_Salaam` |
//!
//! The session file (`~/.faras-rs/session.json` by default) is written by
//! `faras login` and read back by the other subcommands.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::{LoginRequest, APP_VERSION};

/// The default country dialling code (Tanzania).
pub const DEFAULT_COUNTRY_PHONE_CODE: &str = "+255";

/// The default time zone the app sends from Tanzania.
pub const DEFAULT_DEVICE_TIMEZONE: &str = "Africa/Dar_es_Salaam";

/// Everything the client needs to talk to Faras as a logged-in rider.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Session {
    /// Session token (the `token` field of `/userslogin`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// The user id that belongs to the token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    /// Local phone number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    /// Dialling code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_phone_code: Option<String>,
    /// Install id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_id: Option<String>,
    /// FCM push token.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_token: Option<String>,
    /// App version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_version: Option<String>,
}

impl Session {
    /// Read the session from the environment.
    ///
    /// Missing variables simply stay empty — the session is only complete
    /// once a token *and* a user id are present.
    pub fn from_env() -> Self {
        Self {
            token: env("FARAS_TOKEN"),
            user_id: env("FARAS_USER_ID"),
            phone: env("FARAS_PHONE"),
            country_phone_code: env("FARAS_COUNTRY_PHONE_CODE"),
            device_id: env("FARAS_DEVICE_ID"),
            device_token: env("FARAS_DEVICE_TOKEN"),
            app_version: env("FARAS_APP_VERSION"),
        }
    }

    /// `true` when the session carries a token and a user id.
    pub fn is_complete(&self) -> bool {
        self.token.is_some() && self.user_id.is_some()
    }

    /// The dialling code, with the Tanzanian default.
    pub fn country_phone_code(&self) -> &str {
        self.country_phone_code
            .as_deref()
            .unwrap_or(DEFAULT_COUNTRY_PHONE_CODE)
    }

    /// The app version, with the captured default.
    pub fn app_version(&self) -> &str {
        self.app_version.as_deref().unwrap_or(APP_VERSION)
    }

    /// The login request the app would send for this session.
    ///
    /// `otp` is passed in the `number` field, exactly like the app does.
    pub fn login_request(&self, otp: &str) -> LoginRequest {
        let mut req = LoginRequest::manual(
            self.phone.clone().unwrap_or_default(),
            self.country_phone_code(),
        )
        .with_otp(otp);
        req.app_version = self.app_version().to_string();
        if let Some(id) = &self.device_id {
            req = req.with_device_id(id.clone());
        }
        if let Some(token) = &self.device_token {
            req = req.with_device_token(token.clone());
        }
        req
    }

    /// Store the credentials of a successful login.
    pub fn apply_login(&mut self, login: &crate::model::LoginResponse) {
        if let Some(t) = &login.token {
            self.token = Some(t.clone());
        }
        if let Some(u) = &login.user_id {
            self.user_id = Some(u.clone());
        }
        if let Some(p) = &login.phone {
            self.phone = Some(p.clone());
        }
        if let Some(c) = &login.country_phone_code {
            self.country_phone_code = Some(c.clone());
        }
    }

    /// Write the session to a JSON file (owner-readable only on Unix).
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(path, text)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perm = std::fs::metadata(path)?.permissions();
            perm.set_mode(0o600);
            std::fs::set_permissions(path, perm)?;
        }
        Ok(())
    }

    /// Read a session from a JSON file.
    pub fn load(path: &Path) -> std::io::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        serde_json::from_str(&text)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }
}

/// The default location of the session file.
pub fn default_session_path() -> PathBuf {
    if let Ok(dir) = std::env::var("FARAS_HOME") {
        return PathBuf::from(dir).join("session.json");
    }
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".faras-rs").join("session.json")
}

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_tanzanian() {
        let s = Session::default();
        assert_eq!(s.country_phone_code(), "+255");
        assert_eq!(s.app_version(), "2.1.15");
        assert!(!s.is_complete());
    }

    #[test]
    fn login_request_uses_the_session_values() {
        let s = Session {
            phone: Some("700000000".into()),
            country_phone_code: Some("+255".into()),
            device_id: Some("device-1".into()),
            app_version: Some("2.1.15".into()),
            ..Session::default()
        };
        let req = s.login_request("1234");
        assert_eq!(req.phone, "700000000");
        assert_eq!(req.country_phone_code, "+255");
        assert_eq!(req.number, "1234");
        assert_eq!(req.device_id, "device-1");
        assert_eq!(req.login_by, "manual");
    }

    #[test]
    fn session_round_trips_through_a_file() {
        let dir = std::env::temp_dir().join("faras-rs-test-session");
        let path = dir.join("session.json");
        let s = Session {
            token: Some("t".into()),
            user_id: Some("u".into()),
            phone: Some("700000000".into()),
            ..Session::default()
        };
        s.save(&path).unwrap();
        let back = Session::load(&path).unwrap();
        assert_eq!(back.token.as_deref(), Some("t"));
        assert_eq!(back.user_id.as_deref(), Some("u"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
