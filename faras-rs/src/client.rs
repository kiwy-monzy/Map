//! HTTP client for the Faras API (`https://tma.faras.com`).
//!
//! Faras is the Tanzanian ride-hailing app (Boda / Bajaj / Faras / Faras XL).
//! The app talks to a small JSON REST API; this client covers every endpoint
//! that was captured on 2026-10-16 plus the image CDN on
//! `https://images.faras.com`.
//!
//! Authentication is a **token + user id pair** that comes out of
//! `/userslogin`; every authenticated call sends both in the JSON body (there
//! is no `Authorization` header and no cookie).
//!
//! The client rate-limits itself (default 250 ms between requests) and
//! retries 5xx / transport failures with a small backoff.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

use crate::error::{Error, Result};
use crate::model::*;

/// The API root.
pub const DEFAULT_BASE: &str = "https://tma.faras.com";

/// The image CDN root (service images, map pins, profile pictures).
pub const DEFAULT_IMAGE_BASE: &str = "https://images.faras.com";

const UA: &str = "faras-rs/0.1 (Tanzania ride-hailing API client)";
const DEFAULT_MIN_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Debug)]
pub struct FarasClient {
    agent: ureq::Agent,
    base: String,
    image_base: String,
    token: Option<String>,
    user_id: Option<String>,
    min_interval: Duration,
    last_request: Mutex<Option<Instant>>,
}

impl FarasClient {
    /// An anonymous client. Call [`FarasClient::login`] or
    /// [`FarasClient::set_session`] before using the authenticated endpoints.
    pub fn new() -> Self {
        Self::with_base(DEFAULT_BASE)
    }

    /// A client that talks to another host (a staging server, a proxy, …).
    pub fn with_base(base: impl Into<String>) -> Self {
        Self {
            agent: ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(30))
                .build(),
            base: base.into().trim_end_matches('/').to_string(),
            image_base: DEFAULT_IMAGE_BASE.to_string(),
            token: None,
            user_id: None,
            min_interval: DEFAULT_MIN_INTERVAL,
            last_request: Mutex::new(None),
        }
    }

    /// Replace the image CDN root.
    pub fn with_image_base(mut self, base: impl Into<String>) -> Self {
        self.image_base = base.into().trim_end_matches('/').to_string();
        self
    }

    /// Attach an existing session (token + user id).
    pub fn with_session(mut self, token: impl Into<String>, user_id: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self.user_id = Some(user_id.into());
        self
    }

    /// Attach an existing session in place.
    pub fn set_session(&mut self, token: impl Into<String>, user_id: impl Into<String>) {
        self.token = Some(token.into());
        self.user_id = Some(user_id.into());
    }

    /// `true` when the client carries a session.
    pub fn is_authenticated(&self) -> bool {
        self.token.is_some() && self.user_id.is_some()
    }

    /// The current session token, if any.
    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    /// The current user id, if any.
    pub fn user_id(&self) -> Option<&str> {
        self.user_id.as_deref()
    }

    /// Minimum delay between two requests. `Duration::ZERO` disables it.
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

    pub fn image_base(&self) -> &str {
        &self.image_base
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

    fn auth(&self) -> Result<(&str, &str)> {
        match (&self.token, &self.user_id) {
            (Some(t), Some(u)) => Ok((t.as_str(), u.as_str())),
            _ => Err(Error::NotAuthenticated),
        }
    }

    // ── transport ────────────────────────────────────────────────────────────

    fn send(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value> {
        with_retry(|| {
            self.polite_wait();
            let url = format!("{}{}", self.base, path);
            let req = match method {
                "GET" => self.agent.get(&url),
                _ => self.agent.post(&url),
            }
            .set("User-Agent", UA)
            .set("Accept", "application/json")
            .set("Accept-Language", "en");
            let resp = match &body {
                Some(b) => req
                    .set("Content-Type", "application/json")
                    .send_json(b.clone()),
                None => req.call(),
            }
            .map_err(http_error)?;
            read_json(resp)
        })
    }

    /// `POST` a JSON body and decode the answer.
    ///
    /// `soft_fail` keeps a `success: false` payload as a normal result — the
    /// OTP and trip-status endpoints use that.
    fn post<T: DeserializeOwned>(&self, path: &str, body: Value, soft_fail: bool) -> Result<T> {
        let v = self.send("POST", path, Some(body))?;
        if !soft_fail {
            check_success(&v)?;
        }
        Ok(serde_json::from_value(v)?)
    }

    /// `GET` an endpoint and decode the answer.
    fn get<T: DeserializeOwned>(&self, path: &str, soft_fail: bool) -> Result<T> {
        let v = self.send("GET", path, None)?;
        if !soft_fail {
            check_success(&v)?;
        }
        Ok(serde_json::from_value(v)?)
    }

    /// `POST` a body that carries the session credentials.
    fn post_authed<T: DeserializeOwned, B: Serialize + Authenticated>(
        &self,
        path: &str,
        mut body: B,
        soft_fail: bool,
    ) -> Result<T> {
        let (token, user_id) = self.auth()?;
        body.set_auth(token, user_id);
        self.post(path, serde_json::to_value(body)?, soft_fail)
    }

    // ── auth ─────────────────────────────────────────────────────────────────

    /// Ask Faras to send an OTP to `phone`.
    pub fn request_verification(&self, req: &VerificationRequest) -> Result<VerificationResponse> {
        self.post("/verification", serde_json::to_value(req)?, true)
    }

    /// Check an OTP that was sent to `phone`.
    pub fn check_otp(&self, req: &CheckOtpRequest) -> Result<CheckOtpResponse> {
        self.post("/check_user_otp", serde_json::to_value(req)?, true)
    }

    /// Log in and remember the returned session.
    ///
    /// The app passes the OTP in `number` and leaves `password` empty for a
    /// manual login; [`FarasClient::login_with_otp`] does exactly that.
    pub fn login(&mut self, req: &LoginRequest) -> Result<LoginResponse> {
        let resp: LoginResponse = self.post("/userslogin", serde_json::to_value(req)?, false)?;
        if let (Some(token), Some(user_id)) = (resp.token.clone(), resp.user_id.clone()) {
            self.set_session(token, user_id);
        }
        Ok(resp)
    }

    /// The full manual-login flow: send the OTP, check it, then log in.
    ///
    /// `otp` is the code the user received; it is passed to `/userslogin` in
    /// the `number` field, exactly like the app does.
    pub fn login_with_otp(
        &mut self,
        phone: &str,
        country_phone_code: &str,
        otp: &str,
        device: &LoginRequest,
    ) -> Result<LoginResponse> {
        let check = self.check_otp(&CheckOtpRequest::new(phone, country_phone_code, otp))?;
        if !check.success {
            return Err(Error::Api {
                code: check.message.clone(),
                message: Some("the OTP was rejected".into()),
            });
        }
        let req = device.clone().with_otp(otp);
        self.login(&req)
    }

    // ── city configuration ───────────────────────────────────────────────────

    /// The city configuration: enabled services, service types, price rules.
    pub fn city_config(&self, req: &CityConfigRequest) -> Result<CityConfigResponse> {
        self.post_authed("/typelist_selectedcountrycity", req.clone(), false)
    }

    /// Quote a trip for every service type of the city.
    pub fn trip_fares(&self, req: &TripFareRequest) -> Result<TripFareResponse> {
        self.post_authed("/calculate_trip_fares", req.clone(), false)
    }

    /// Drivers around a point.
    pub fn nearby_providers(
        &self,
        req: &NearbyProvidersRequest,
    ) -> Result<NearbyProvidersResponse> {
        self.post_authed("/get_nearby_providers", req.clone(), false)
    }

    /// Payment options and the wallet balance.
    pub fn payment_methods(&self) -> Result<PaymentMethodResponse> {
        self.post_authed("/get_payment_method", PaymentMethodRequest::new(), false)
    }

    /// The places the user searched for recently.
    pub fn recent_locations(
        &self,
        req: &RecentLocationsRequest,
    ) -> Result<RecentLocationsResponse> {
        self.post_authed("/get_recent_locations", req.clone(), false)
    }

    /// The status of the trip the user is currently on.
    ///
    /// "No active trip" is a normal answer (Faras error code `453`), so it is
    /// returned as a value instead of an error.
    pub fn trip_status(&self) -> Result<TripStatusResponse> {
        self.post_authed("/usergettripstatus", TripStatusRequest::new(), true)
    }

    /// The user's trip history.
    pub fn user_history(&self) -> Result<UserHistoryResponse> {
        self.post_authed("/userhistory", UserHistoryRequest::new(), false)
    }

    /// The user's promotions, referral bonus and miles balance.
    pub fn user_promotions(&self, req: &UserPromotionRequest) -> Result<UserPromotionResponse> {
        self.post_authed("/getuserpromotions", req.clone(), false)
    }

    /// The server-side feature flags of the app.
    pub fn app_settings(&self, req: &AppSettingsRequest) -> Result<AppSettingsResponse> {
        self.post_authed("/getsettingdetailuser", req.clone(), false)
    }

    /// The delivery types offered in a city.
    pub fn delivery_types(&self, req: &DeliveryTypesRequest) -> Result<DeliveryTypesResponse> {
        self.post("/get_delivery_types", serde_json::to_value(req)?, false)
    }

    /// The GIF ads shown on the home screen.
    ///
    /// This is the only endpoint of the app that is a **GET** — posting to it
    /// answers HTTP 404/500.
    pub fn gif_ads(&self) -> Result<GifAdsResponse> {
        self.get("/get_all_gif_ads", true)
    }

    /// Escape hatch: `POST` an arbitrary endpoint and get the raw JSON back.
    pub fn post_raw(&self, path: &str, body: Value) -> Result<Value> {
        self.send("POST", path, Some(body))
    }

    // ── image CDN ────────────────────────────────────────────────────────────

    /// Absolute URL of an image path returned by the API.
    ///
    /// The API returns paths such as `service_type_images/<id>.png`; they live
    /// under `<image base>/ride/`.
    pub fn image_url(&self, relative: &str) -> String {
        let rel = relative.trim_start_matches('/');
        format!("{}/ride/{}", self.image_base, rel)
    }

    /// Absolute URL of the service image of a quote.
    pub fn service_image_url(&self, price: &ServicePrice) -> Option<String> {
        price.type_image_url.as_deref().map(|r| self.image_url(r))
    }

    /// Absolute URL of the map pin image of a quote.
    pub fn map_pin_image_url(&self, price: &ServicePrice) -> Option<String> {
        price
            .map_pin_image_url
            .as_deref()
            .map(|r| self.image_url(r))
    }

    /// Absolute URL of the map pin image of a nearby driver.
    pub fn provider_pin_url(&self, provider: &Provider) -> Option<String> {
        provider
            .map_pin_image_url
            .as_deref()
            .map(|r| self.image_url(r))
    }

    /// Absolute URL of the profile picture of a user.
    pub fn profile_image_url(&self, user: &LoginResponse) -> Option<String> {
        user.picture.as_deref().map(|r| self.image_url(r))
    }
}

impl Default for FarasClient {
    fn default() -> Self {
        Self::new()
    }
}

// ── helpers ──────────────────────────────────────────────────────────────────

/// Read the body as text and then parse it.
///
/// Going through `into_string` keeps transport failures on the transport
/// side of the error enum instead of reporting them as JSON errors.
fn read_json(resp: ureq::Response) -> Result<Value> {
    let body = resp
        .into_string()
        .map_err(|e| Error::Http(Box::new(ureq::Error::from(e))))?;
    if body.trim().is_empty() {
        return Ok(Value::Null);
    }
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

/// Server-side errors (5xx) and transport hiccups are worth another try.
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

/// Fail when the API answered `success: false`.
fn check_success(v: &Value) -> Result<()> {
    let success = v.get("success").and_then(Value::as_bool).unwrap_or(true);
    if success {
        return Ok(());
    }
    Err(Error::Api {
        code: v
            .get("error_code")
            .map(code_to_string)
            .or_else(|| v.get("code").map(code_to_string)),
        message: v
            .get("message")
            .or_else(|| v.get("error_description"))
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

/// Faras sends error codes as strings, but `code` is sometimes a number.
fn code_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn base_url_is_normalised() {
        let c = FarasClient::with_base("https://example.test/api/");
        assert_eq!(c.base(), "https://example.test/api");
    }

    #[test]
    fn client_starts_anonymous() {
        let c = FarasClient::new();
        assert!(!c.is_authenticated());
        assert_eq!(c.base(), DEFAULT_BASE);
        assert_eq!(c.token(), None);
    }

    #[test]
    fn authenticated_endpoints_need_a_session() {
        let c = FarasClient::new();
        let err = c.payment_methods().unwrap_err();
        assert!(matches!(err, Error::NotAuthenticated));
    }

    #[test]
    fn image_urls_are_built_from_the_cdn_root() {
        let c = FarasClient::new();
        assert_eq!(
            c.image_url("service_type_images/62a85ae7b5f9787e8b55c974do2X.png"),
            "https://images.faras.com/ride/service_type_images/62a85ae7b5f9787e8b55c974do2X.png"
        );
        assert_eq!(
            c.image_url("/user_profile/abc.jpg.jpg"),
            "https://images.faras.com/ride/user_profile/abc.jpg.jpg"
        );
    }

    #[test]
    fn success_false_becomes_an_api_error() {
        let err = check_success(&json!({"success": false, "error_code": "453"})).unwrap_err();
        match err {
            Error::Api { code, .. } => assert_eq!(code.as_deref(), Some("453")),
            other => panic!("unexpected error: {other}"),
        }
        assert!(check_success(&json!({"success": true})).is_ok());
        // a payload without the flag is not an error
        assert!(check_success(&json!({"foo": 1})).is_ok());
    }

    #[test]
    fn only_server_errors_and_transport_failures_are_retryable() {
        assert!(is_retryable(&Error::HttpStatus(500)));
        assert!(!is_retryable(&Error::HttpStatus(404)));
        assert!(!is_retryable(&Error::Unauthorized));
        assert!(!is_retryable(&Error::NotAuthenticated));
    }
}
