//! Minimal blocking-HTTP shim over `ureq` that mirrors the small slice of
//! the `reqwest::blocking` API mapillary-rs uses — so the crate runs on
//! the same light stack as mapkit (no tokio/hyper/TLS tower).

use std::io::Read;
use std::time::Duration;

/// Status code mirror (`reqwest::StatusCode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusCode(u16);

impl StatusCode {
    pub fn as_u16(self) -> u16 {
        self.0
    }
    pub fn is_success(self) -> bool {
        (200..300).contains(&self.0)
    }
}

impl std::fmt::Display for StatusCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Transport/decoding error mirror (`reqwest::Error`).
#[derive(Debug)]
pub struct Error {
    pub kind: &'static str,
    pub status: Option<u16>,
    pub url: Option<String>,
    pub detail: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.status {
            Some(s) => write!(f, "{}: HTTP {} {}", self.kind, s, self.detail),
            None => write!(f, "{}: {}", self.kind, self.detail),
        }
    }
}

impl std::error::Error for Error {}

/// Owned response body (`reqwest::blocking::Response` equivalent — the body
/// is buffered so `.text()`/`.bytes()`/`.json()` can be called freely).
pub struct Response {
    pub status: StatusCode,
    pub url: String,
    pub body: Vec<u8>,
}

impl Response {
    pub fn status(&self) -> StatusCode {
        self.status
    }
    pub fn text(&self) -> Result<String, Error> {
        String::from_utf8(self.body.clone()).map_err(|e| Error {
            kind: "decode",
            status: None,
            url: Some(self.url.clone()),
            detail: e.to_string(),
        })
    }
    pub fn bytes(&self) -> Result<Vec<u8>, Error> {
        Ok(self.body.clone())
    }
    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T, Error> {
        serde_json::from_slice(&self.body).map_err(|e| Error {
            kind: "json",
            status: None,
            url: Some(self.url.clone()),
            detail: e.to_string(),
        })
    }
}

/// Request builder mirror.
pub struct RequestBuilder {
    agent: ureq::Agent,
    method: &'static str,
    url: String,
    headers: Vec<(String, String)>,
    query: Vec<(String, String)>,
    json_body: Option<serde_json::Value>,
    timeout: Option<Duration>,
}

impl RequestBuilder {
    pub fn header(mut self, k: &str, v: impl Into<String>) -> Self {
        self.headers.push((k.to_string(), v.into()));
        self
    }
    /// Accepts `&[(&str, &str)]` like reqwest's `.query()`.
    pub fn query(mut self, params: &[(&str, &str)]) -> Self {
        for (k, v) in params {
            self.query.push(((*k).to_string(), (*v).to_string()));
        }
        self
    }
    pub fn json(mut self, value: &serde_json::Value) -> Self {
        self.json_body = Some(value.clone());
        self.headers
            .push(("Content-Type".into(), "application/json".into()));
        self
    }
    fn url_with_query(&self) -> String {
        if self.query.is_empty() {
            return self.url.clone();
        }
        let q: Vec<String> = self
            .query
            .iter()
            .map(|(k, v)| format!("{}={}", k, urlencoding_escape(v)))
            .collect();
        let sep = if self.url.contains('?') { '&' } else { '?' };
        format!("{}{}{}", self.url, sep, q.join("&"))
    }
    pub fn send(self) -> Result<Response, Error> {
        let url = self.url_with_query();
        let mut req = match self.method {
            "POST" => self.agent.post(&url),
            _ => self.agent.get(&url),
        };
        if let Some(t) = self.timeout {
            req = req.timeout(t);
        }
        for (k, v) in &self.headers {
            req = req.set(k, v);
        }
        let result = match &self.json_body {
            Some(v) => req.send_json(v.clone()),
            None => req.call(),
        };
        match result {
            Ok(resp) => {
                let status = StatusCode(resp.status());
                let body = read_body(resp);
                Ok(Response { status, url, body })
            }
            Err(ureq::Error::Status(code, resp)) => {
                let status = StatusCode(code);
                let body = read_body(resp);
                Ok(Response { status, url, body })
            }
            Err(e) => Err(Error {
                kind: "transport",
                status: None,
                url: Some(url),
                detail: e.to_string(),
            }),
        }
    }
}

fn read_body(resp: ureq::Response) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut reader = resp.into_reader();
    let _ = reader.read_to_end(&mut buf);
    buf
}

fn urlencoding_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Blocking client mirror (`reqwest::blocking::Client`).
#[derive(Clone, Debug)]
pub struct Client {
    agent: ureq::Agent,
    timeout: Option<Duration>,
}

/// Builder mirror.
pub struct ClientBuilder {
    timeout: Option<Duration>,
    user_agent: String,
}

impl Default for ClientBuilder {
    fn default() -> Self {
        Self {
            timeout: None,
            user_agent: "archcraft-map/0.1".into(),
        }
    }
}

impl ClientBuilder {
    pub fn timeout(mut self, t: Duration) -> Self {
        self.timeout = Some(t);
        self
    }
    pub fn user_agent(mut self, ua: &str) -> Self {
        self.user_agent = ua.to_string();
        self
    }
    pub fn build(self) -> Result<Client, Error> {
        let agent: ureq::Agent = ureq::AgentBuilder::new()
            .user_agent(&self.user_agent)
            .timeout_connect(std::time::Duration::from_secs(20))
            .build();
        Ok(Client {
            agent,
            timeout: self.timeout,
        })
    }
}

impl Client {
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }
    pub fn get(&self, url: impl Into<String>) -> RequestBuilder {
        RequestBuilder {
            agent: self.agent.clone(),
            method: "GET",
            url: url.into(),
            headers: vec![],
            query: vec![],
            json_body: None,
            timeout: self.timeout,
        }
    }
    pub fn post(&self, url: impl Into<String>) -> RequestBuilder {
        RequestBuilder {
            agent: self.agent.clone(),
            method: "POST",
            url: url.into(),
            headers: vec![],
            query: vec![],
            json_body: None,
            timeout: self.timeout,
        }
    }
}
