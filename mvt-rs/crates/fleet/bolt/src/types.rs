//! Value types shared by the Bolt HTTP client. **No persistence** — callers
//! (e.g. libqaul) store sessions in their own databases.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Bolt API session / device identity used across start → confirm → poll.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub session_id: String,
    pub device_id: String,
    pub auth_username: String,
    pub phone: String,
    pub created_at: DateTime<Utc>,
    pub status: SessionStatus,
    /// Bolt JSON `type` for start/confirm: `sms`, `phone`, or `whatsapp`.
    #[serde(default = "default_verification_channel")]
    pub verification_channel: String,
}

fn default_verification_channel() -> String {
    "phone".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum SessionStatus {
    Pending,
    Active,
    Expired,
}
