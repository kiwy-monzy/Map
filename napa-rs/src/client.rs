//! NAPA HTTP client (blocking, rate-limited).
//!
//! The whole Tanzanian address tree is reachable through the **public** API
//! (`/frontend_api/api/pub/…`) with just the site's public frontend key in
//! the `X-NAPA-API-KEY` header — no login is required, not even for the
//! ADDRESS CODE.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::error::{Error, Result};
use crate::model::{Address, NapaItem, Road};

/// The site's **public** frontend API key.
///
/// It is shipped inside the public Angular bundle of
/// `napa.mawasiliano.go.tz` (`API_PUB_KEY` in `main.<hash>.js`) and is used
/// by the anonymous public pages (find-postcode / find-address-code).
/// Override it with the `NAPA_API_KEY` environment variable.
pub const DEFAULT_API_KEY: &str =
    "zpORAHpl6YfJGlTROGF3Jlm9hLQ9FZPakO4wzrirQQq8LdeoMMEWLoaDIhXi8Ubz";

/// The public API root. `…/api/pub/…` needs only the API key, `…/api/…`
/// is the editor API and needs a logged-in session cookie.
pub const DEFAULT_BASE: &str = "https://napa.mawasiliano.go.tz/frontend_api/api";

const UA: &str = "napa-rs/0.2 (Tanzania postcode/address tool)";
const DEFAULT_MIN_INTERVAL: Duration = Duration::from_millis(200);

#[derive(Debug)]
pub struct NapaClient {
    agent: ureq::Agent,
    base: String,
    api_key: String,
    /// Raw cookie header value for the session-gated editor levels (optional).
    session_cookie: Option<String>,
    min_interval: Duration,
    last_request: Mutex<Option<Instant>>,
}

impl NapaClient {
    /// API key from `NAPA_API_KEY`, falling back to the site's public key.
    pub fn new() -> Self {
        let key = std::env::var("NAPA_API_KEY")
            .ok()
            .filter(|k| !k.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_API_KEY.to_string());
        Self::with_api_key(key)
    }

    pub fn with_api_key(key: impl Into<String>) -> Self {
        Self::with_base(DEFAULT_BASE, key)
    }

    /// Full control over the API root (e.g. the test instance
    /// `https://testnapa.mawasiliano.go.tz/napa-api-v2/public/api`).
    pub fn with_base(base: impl Into<String>, api_key: impl Into<String>) -> Self {
        Self {
            agent: ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(30))
                .build(),
            base: base.into().trim_end_matches('/').to_string(),
            api_key: api_key.into(),
            session_cookie: std::env::var("NAPA_SESSION").ok(),
            min_interval: DEFAULT_MIN_INTERVAL,
            last_request: Mutex::new(None),
        }
    }

    /// Set the session cookie (name=value, as copied from the browser) to
    /// unlock the editor API (location_roads / address_by_road).
    pub fn with_session_cookie(mut self, cookie: impl Into<String>) -> Self {
        self.session_cookie = Some(cookie.into());
        self
    }

    pub fn has_session(&self) -> bool {
        self.session_cookie.is_some()
    }

    /// Minimum delay between two requests. `Duration::ZERO` disables the
    /// throttle (only sensible for short bursts).
    pub fn set_min_interval(&mut self, d: Duration) -> &mut Self {
        self.min_interval = d;
        self
    }

    pub fn min_interval(&self) -> Duration {
        self.min_interval
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    fn polite_wait(&self) {
        if self.min_interval.is_zero() {
            return;
        }
        let mut last = self.last_request.lock().unwrap();
        if let Some(t) = *last {
            let elapsed = t.elapsed();
            if elapsed < self.min_interval {
                std::thread::sleep(self.min_interval - elapsed);
            }
        }
        *last = Some(Instant::now());
    }

    // ── transport ────────────────────────────────────────────────────────────

    fn get_pub(&self, path: &str) -> Result<Value> {
        with_retry(|| {
            self.polite_wait();
            let url = format!("{}/pub/{}", self.base, path);
            let resp = self
                .agent
                .get(&url)
                .set("User-Agent", UA)
                .set("Accept", "application/json, text/plain, */*")
                .set("X-NAPA-API-KEY", &self.api_key)
                .call()
                .map_err(http_error)?;
            read_json(resp)
        })
    }

    fn post_pub(&self, path: &str, body: Value) -> Result<Value> {
        with_retry(|| {
            self.polite_wait();
            let url = format!("{}/pub/{}", self.base, path);
            let resp = self
                .agent
                .post(&url)
                .set("User-Agent", UA)
                .set("Accept", "application/json, text/plain, */*")
                .set("Content-Type", "application/json")
                .set("X-NAPA-API-KEY", &self.api_key)
                .send_json(body.clone())
                .map_err(http_error)?;
            read_json(resp)
        })
    }

    fn get_auth(&self, path: &str) -> Result<Value> {
        self.polite_wait();
        let cookie = self.session_cookie.as_ref().ok_or(Error::SessionRequired)?;
        let url = format!("{}/{}", self.base, path);
        let resp = self
            .agent
            .get(&url)
            .set("User-Agent", UA)
            .set("Accept", "application/json, text/plain, */*")
            .set("X-NAPA-API-KEY", &self.api_key)
            .set("Cookie", cookie)
            .call()
            .map_err(http_error)?;
        read_json(resp)
    }

    fn post_auth(&self, path: &str, body: Value) -> Result<Value> {
        self.polite_wait();
        let cookie = self.session_cookie.as_ref().ok_or(Error::SessionRequired)?;
        let url = format!("{}/{}", self.base, path);
        let resp = self
            .agent
            .post(&url)
            .set("User-Agent", UA)
            .set("Accept", "application/json, text/plain, */*")
            .set("Content-Type", "application/json")
            .set("X-NAPA-API-KEY", &self.api_key)
            .set("Cookie", cookie)
            .send_json(body)
            .map_err(http_error)?;
        read_json(resp)
    }

    // ── public tree ─────────────────────────────────────────────────────────

    /// All regions (Mkoa) — Tanzania has 31.
    /// Region objects already carry the region postcode (`"11"` for Dar).
    pub fn regions(&self) -> Result<Vec<NapaItem>> {
        Ok(parse_items(self.get_pub("regions")?))
    }

    /// Districts (Wilaya) of a region.
    pub fn districts(&self, region_id: i64) -> Result<Vec<NapaItem>> {
        Ok(parse_items(self.get_pub(&format!("districts/{region_id}"))?))
    }

    /// Wards (Kata) of a district — councils flattened, exactly what the
    /// public find-postcode page uses. The ward carries the 5-digit postcode.
    pub fn wards(&self, district_id: i64) -> Result<Vec<NapaItem>> {
        Ok(parse_items(self.get_pub(&format!("skip_councils/{district_id}"))?))
    }

    /// Mtaa / Kijiji / Shehia (level `Street`) of a ward.
    pub fn streets(&self, ward_id: i64) -> Result<Vec<NapaItem>> {
        Ok(parse_items(self.get_pub(&format!("wards/{ward_id}"))?))
    }

    /// Councils (level `Council`) of a region.
    ///
    /// Councils sit between district and ward in NAPA's model but are not
    /// reachable through the simple `districts/`+`skip_councils/` path.
    pub fn councils(&self, region_id: i64) -> Result<Vec<Road>> {
        self.drill(region_id, 1)
    }

    /// Roads (Barabara) of a mtaa — the level below a street.
    ///
    /// Public: `POST /pub/drill_locations {"location_id": street_id, "skip": 0}`.
    pub fn roads(&self, street_id: i64) -> Result<Vec<Road>> {
        self.drill(street_id, 0)
    }

    /// All roads (Barabara) of a ward, across all of its mtaa.
    pub fn roads_of_ward(&self, ward_id: i64) -> Result<Vec<Road>> {
        self.drill(ward_id, 1)
    }

    /// Houses (Anwani) of a road, each carrying its **ADDRESS CODE**.
    ///
    /// Public: `GET /pub/skip_addresses/{road_id}`.
    pub fn addresses(&self, road_id: i64) -> Result<Vec<Address>> {
        Ok(parse_addresses(
            self.get_pub(&format!("skip_addresses/{road_id}"))?,
        ))
    }

    /// Generic child lookup used by the drill endpoint.
    ///
    /// `skip = 0` returns the direct children, `skip = 1` the grandchildren
    /// (aggregated over the whole subtree).
    fn drill(&self, location_id: i64, skip: i64) -> Result<Vec<Road>> {
        let v = self.post_pub(
            "drill_locations",
            json!({ "location_id": location_id, "skip": skip }),
        )?;
        Ok(parse_roads(v))
    }

    // ── editor API (needs a session) ───────────────────────────────────────

    /// Roads of a street via the **editor** API — session required.
    ///
    /// Prefer [`NapaClient::roads`], which is public.
    pub fn roads_via_editor(&self, street_id: i64) -> Result<Vec<Value>> {
        let v = self.get_auth(&format!("location_roads/{street_id}"))?;
        Ok(value_data(v))
    }

    /// Addresses of a road via the **editor** API — session required.
    ///
    /// Prefer [`NapaClient::addresses`], which is public.
    pub fn addresses_by_road(&self, road_id: i64) -> Result<Vec<Value>> {
        let v = self.post_auth("address_by_road", json!({ "road_id": road_id }))?;
        Ok(value_data(v))
    }
}

impl Default for NapaClient {
    fn default() -> Self {
        Self::new()
    }
}

// ── parsing ─────────────────────────────────────────────────────────────────

/// Read the body as text and then parse it.
///
/// `Response::into_json` reports a stalled body as a *JSON* error, which
/// would not be retried. Going through `into_string` keeps transport
/// failures on the transport side of the error enum.
fn read_json(resp: ureq::Response) -> Result<Value> {
    let body = resp
        .into_string()
        .map_err(|e| Error::Http(Box::new(ureq::Error::from(e))))?;
    Ok(serde_json::from_str(&body)?)
}

/// Turn a 401 into an actionable message instead of a bare status code.
fn http_error(e: ureq::Error) -> Error {
    match e {
        ureq::Error::Status(401, _) => Error::Unauthorized,
        ureq::Error::Status(403, _) => Error::Forbidden,
        ureq::Error::Status(404, _) => Error::NotFound,
        ureq::Error::Status(code, _) => Error::HttpStatus(code),
        other => Error::Http(Box::new(other)),
    }
}

/// Server-side errors (5xx) and transport hiccups are worth another try —
/// NAPA returns a lot of 500s under load.
fn is_retryable(e: &Error) -> bool {
    match e {
        Error::HttpStatus(code) => *code >= 500,
        Error::Http(inner) => matches!(**inner, ureq::Error::Transport(_)),
        _ => false,
    }
}

/// Run `f` with a small backoff on transient failures.
fn with_retry<T>(mut f: impl FnMut() -> Result<T>) -> Result<T> {
    const MAX_ATTEMPTS: u32 = 3;
    let mut attempt = 0u32;
    loop {
        match f() {
            Ok(v) => return Ok(v),
            Err(e) => {
                attempt += 1;
                if attempt >= MAX_ATTEMPTS || !is_retryable(&e) {
                    return Err(e);
                }
                std::thread::sleep(Duration::from_millis(250 * attempt as u64));
            }
        }
    }
}

/// `{"data":[…]}` → items (or `[]`).
fn parse_items(v: Value) -> Vec<NapaItem> {
    match v.get("data") {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|it| serde_json::from_value::<NapaItem>(it.clone()).ok())
            .collect(),
        _ => Vec::new(),
    }
}

fn parse_roads(v: Value) -> Vec<Road> {
    match v.get("data") {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|it| serde_json::from_value::<Road>(it.clone()).ok())
            .collect(),
        _ => Vec::new(),
    }
}

fn parse_addresses(v: Value) -> Vec<Address> {
    match v.get("data") {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|it| serde_json::from_value::<Address>(it.clone()).ok())
            .collect(),
        _ => Vec::new(),
    }
}

fn value_data(v: Value) -> Vec<Value> {
    match v.get("data") {
        Some(Value::Array(a)) => a.clone(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_items_reads_data_array() {
        let v = json!({"data": [{"id": 1, "name": "ARUSHA", "postcode": "23"}]});
        let items = parse_items(v);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "ARUSHA");
        assert_eq!(items[0].postcode_str().as_deref(), Some("23"));
    }

    #[test]
    fn parse_items_tolerates_missing_or_broken_entries() {
        assert!(parse_items(json!({})).is_empty());
        assert!(parse_items(json!({"data": null})).is_empty());
        // missing `name` → the entry is skipped, the rest survives
        let v = json!({"data": [{"id": 1}, {"id": 2, "name": "OK"}]});
        let items = parse_items(v);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "OK");
    }

    #[test]
    fn parse_roads_and_addresses() {
        let v = json!({"data": [{"id": 510263, "name": "ALLYEN ST.", "code": null}]});
        let roads = parse_roads(v);
        assert_eq!(roads.len(), 1);
        assert_eq!(roads[0].name, "ALLYEN ST.");

        let v = json!({"data": [{"id": 1, "number": "1", "code": "12102-01-030-0001",
                                "trimedCode": "12102010300001", "postcode": 12102}]});
        let addrs = parse_addresses(v);
        assert_eq!(addrs.len(), 1);
        assert_eq!(addrs[0].address_code(), Some("12102-01-030-0001"));
    }

    #[test]
    fn default_client_has_a_key_and_does_not_panic() {
        // `NapaClient::new()` must never panic, even without NAPA_API_KEY.
        let c = NapaClient::new();
        assert!(!c.api_key.is_empty());
        assert_eq!(c.base(), DEFAULT_BASE);
    }

    #[test]
    fn base_url_is_normalised() {
        let c = NapaClient::with_base("https://example.test/api/", "k");
        assert_eq!(c.base(), "https://example.test/api");
    }

    #[test]
    fn only_server_errors_and_transport_failures_are_retryable() {
        assert!(is_retryable(&Error::HttpStatus(500)));
        assert!(is_retryable(&Error::HttpStatus(503)));
        assert!(!is_retryable(&Error::HttpStatus(404)));
        assert!(!is_retryable(&Error::Unauthorized));
        assert!(!is_retryable(&Error::SessionRequired));
    }
}
