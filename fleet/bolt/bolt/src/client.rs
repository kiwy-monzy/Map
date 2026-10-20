//! Low-level HTTP calls to Bolt’s user API. Stateless — pass [`Session`] in/out.

use base64::Engine;
use reqwest::header::{
    HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, CACHE_CONTROL, CONNECTION, CONTENT_TYPE,
};

use crate::map_view::BoltMapView;
use crate::types::{Session, SessionStatus};
use crate::{BoltError, Result};

const BASE_URL: &str = "https://user.live.boltsvc.net";
const USER_AGENT: &str = "Bolt/13113543 CFNetwork/1568.300.101 Darwin/24.2.0";
const ACCEPT_LANGUAGE: &str = "en-GB,en;q=0.9";
const HOST: &str = "user.live.boltsvc.net";
const NODE_HOST: &str = "node.bolt.eu";

const VERSION: &str = "CI.169.1";
const LANGUAGE: &str = "en-GB";
const BRAND: &str = "bolt";
const DEVICE_TYPE: &str = "iphone";
const DEVICE_OS_VERSION: &str = "iOS13.2";
const DEVICE_NAME: &str = "iPhone16,1";
const GPS_ACCURACY_M: &str = "5.0";

/// Maps user-facing channel to Bolt JSON `type` and `method` fields.
pub fn channel_type_and_method(channel: &str) -> (&'static str, &'static str) {
    match channel.trim().to_ascii_lowercase().as_str() {
        "sms" => ("sms", "sms"),
        "whatsapp" => ("whatsapp", "whatsapp"),
        "phone" | "voice" => ("phone", "voice"),
        _ => ("phone", "voice"),
    }
}

/// Shared unauthenticated client (start verification).
pub fn create_client() -> Result<reqwest::Client> {
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("*/*"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    headers.insert(CONNECTION, HeaderValue::from_static("keep-alive"));
    headers.insert(reqwest::header::HOST, HeaderValue::from_static(HOST));
    headers.insert(
        reqwest::header::USER_AGENT,
        HeaderValue::from_static(USER_AGENT),
    );
    headers.insert(
        reqwest::header::ACCEPT_LANGUAGE,
        HeaderValue::from_static(ACCEPT_LANGUAGE),
    );

    reqwest::Client::builder()
        .default_headers(headers)
        .build()
        .map_err(Into::into)
}

fn create_auth_client(auth_username: &str, device_uuid: &str) -> Result<reqwest::Client> {
    create_auth_client_for_host(auth_username, device_uuid, HOST)
}

fn create_auth_client_for_host(
    auth_username: &str,
    device_uuid: &str,
    host: &'static str,
) -> Result<reqwest::Client> {
    let token =
        base64::engine::general_purpose::STANDARD.encode(format!("{auth_username}:{device_uuid}"));

    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("*/*"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    headers.insert(CONNECTION, HeaderValue::from_static("keep-alive"));
    headers.insert(reqwest::header::HOST, HeaderValue::from_static(host));
    headers.insert(
        reqwest::header::USER_AGENT,
        HeaderValue::from_static(USER_AGENT),
    );
    headers.insert(
        reqwest::header::ACCEPT_LANGUAGE,
        HeaderValue::from_static(ACCEPT_LANGUAGE),
    );
    let auth_value = format!("Basic {token}");
    headers.insert(
        AUTHORIZATION,
        HeaderValue::from_str(&auth_value)
            .map_err(|e| BoltError::ApiError(format!("Invalid auth header: {e}")))?,
    );

    reqwest::Client::builder()
        .default_headers(headers)
        .build()
        .map_err(Into::into)
}

fn session_stamp(session: &Session) -> String {
    format!(
        "{}u{}",
        user_id(session),
        chrono::Utc::now().timestamp_millis()
    )
}

fn user_id(session: &Session) -> &str {
    session
        .auth_username
        .strip_prefix("uid_")
        .unwrap_or(session.auth_username.as_str())
}

fn common_query(
    session: &Session,
    lat: f64,
    lng: f64,
    country_iso2: &str,
) -> Vec<(&'static str, String)> {
    vec![
        ("device_os_version", DEVICE_OS_VERSION.to_string()),
        ("deviceType", DEVICE_TYPE.to_string()),
        ("device_name", DEVICE_NAME.to_string()),
        ("deviceId", session.device_id.clone()),
        ("brand", BRAND.to_string()),
        ("version", VERSION.to_string()),
        ("language", LANGUAGE.to_string()),
        ("country", country_iso2.to_ascii_lowercase()),
        ("lat", lat.to_string()),
        ("lng", lng.to_string()),
        ("gps_lat", lat.to_string()),
        ("gps_lng", lng.to_string()),
        ("gps_accuracy_m", GPS_ACCURACY_M.to_string()),
        ("gps_age", "1.0".to_string()),
        ("user_id", user_id(session).to_string()),
        ("distinct_id", format!("client-{}", user_id(session))),
        ("session_id", session_stamp(session)),
        ("rh_session_id", session_stamp(session)),
    ]
}

fn api_url(host: &str, path: &str, query: &[(&str, String)]) -> Result<reqwest::Url> {
    let mut url = reqwest::Url::parse(&format!("https://{host}{path}"))
        .map_err(|e| BoltError::ApiError(format!("Invalid Bolt URL: {e}")))?;
    {
        let mut pairs = url.query_pairs_mut();
        for (k, v) in query {
            pairs.append_pair(k, v);
        }
    }
    Ok(url)
}

#[derive(serde::Serialize)]
struct StartVerificationBody {
    #[serde(rename = "type")]
    r#type: String,
    timezone: String,
    last_known_state: LastKnownState,
    password: String,
    phone_number: String,
    method: String,
}

#[derive(serde::Serialize)]
struct LastKnownState {
    location: Location,
    opened_product: OpenedProduct,
}

#[derive(serde::Serialize)]
struct Location {
    lng: f64,
    lat: f64,
}

#[derive(serde::Serialize)]
struct OpenedProduct {
    product: String,
}

/// Request OTP. `device_uuid` must match the id stored by the app (e.g. libqaul credentials).
/// `channel` is one of `sms`, `phone` (voice call), or `whatsapp`.
pub async fn start_verification(
    client: &reqwest::Client,
    phone: &str,
    device_uuid: &str,
    lat: f64,
    lng: f64,
    country_iso2: &str,
    timezone: &str,
    channel: &str,
) -> Result<Session> {
    let country = country_iso2.to_ascii_lowercase();

    let url = format!(
        "{}/profile/verification/start/v2?version={}&language={}&brand={}&deviceType={}&session_id={}&deviceId={}&lng={}&device_os_version={}&gps_lng={}&device_name={}&country={}&gps_lat={}&distinct_id=$device:{}&gps_accuracy_m={}&lat={}&gps_age=1.0",
        BASE_URL,
        VERSION,
        LANGUAGE,
        BRAND,
        DEVICE_TYPE,
        device_uuid,
        device_uuid,
        lng,
        DEVICE_OS_VERSION,
        lng,
        DEVICE_NAME,
        country,
        lat,
        device_uuid,
        GPS_ACCURACY_M,
        lat
    );

    let (api_type, api_method) = channel_type_and_method(channel);
    let body = StartVerificationBody {
        r#type: api_type.to_string(),
        timezone: timezone.to_string(),
        last_known_state: LastKnownState {
            location: Location { lng, lat },
            opened_product: OpenedProduct {
                product: "taxi".to_string(),
            },
        },
        password: device_uuid.to_string(),
        phone_number: phone.to_string(),
        method: api_method.to_string(),
    };

    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));

    let response = client
        .post(&url)
        .headers(headers)
        .json(&body)
        .send()
        .await?;

    if !response.status().is_success() {
        let status = response.status();
        let body_text = response.text().await.unwrap_or_default();
        return Err(BoltError::ApiError(format!(
            "Login failed with status: {} - {}",
            status, body_text
        )));
    }

    Ok(Session {
        session_id: device_uuid.to_string(),
        device_id: device_uuid.to_string(),
        auth_username: String::new(),
        phone: phone.to_string(),
        created_at: chrono::Utc::now(),
        status: SessionStatus::Pending,
        verification_channel: api_type.to_string(),
    })
}

/// Confirm OTP; `pending` is typically the return value of [`start_verification`].
pub async fn confirm_verification(
    client: &reqwest::Client,
    pending: &Session,
    otp: &str,
    lat: f64,
    lng: f64,
    country_iso2: &str,
    timezone: &str,
) -> Result<Session> {
    let country = country_iso2.to_ascii_lowercase();

    let url = format!(
        "{}/profile/verification/confirm/v3?lng={}&rh_session_id={}&country={}&distinct_id=device:{}&deviceId={}&device_os_version={}&deviceType={}&brand={}&language={}&session_id={}&version={}&gps_lat={}&device_name={}&gps_accuracy_m={}&gps_age=1.0&lat={}&gps_lng={}",
        BASE_URL,
        lng,
        pending.device_id,
        country,
        pending.device_id,
        pending.device_id,
        DEVICE_OS_VERSION,
        DEVICE_TYPE,
        BRAND,
        LANGUAGE,
        pending.session_id,
        VERSION,
        lat,
        DEVICE_NAME,
        GPS_ACCURACY_M,
        lat,
        lng
    );

    #[derive(serde::Serialize)]
    struct ConfirmBody {
        #[serde(rename = "type")]
        r#type: String,
        password: String,
        timezone: String,
        phone_number: String,
        code: String,
        last_known_state: LastKnownState,
    }

    let (api_type, _) = channel_type_and_method(pending.verification_channel.as_str());
    let body = ConfirmBody {
        r#type: api_type.to_string(),
        password: pending.device_id.clone(),
        timezone: timezone.to_string(),
        phone_number: pending.phone.clone(),
        code: otp.to_string(),
        last_known_state: LastKnownState {
            location: Location { lng, lat },
            opened_product: OpenedProduct {
                product: "taxi".to_string(),
            },
        },
    };

    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));

    let response = client
        .post(&url)
        .headers(headers)
        .json(&body)
        .send()
        .await?;

    #[derive(serde::Deserialize)]
    struct ConfirmResponse {
        code: i32,
        message: String,
        data: Option<ConfirmData>,
    }

    #[derive(serde::Deserialize)]
    struct ConfirmData {
        auth: Option<AuthData>,
    }

    #[derive(serde::Deserialize)]
    struct AuthData {
        auth_username: Option<String>,
    }

    let text = response.text().await?;
    let parsed: ConfirmResponse = serde_json::from_str(&text)
        .map_err(|e| BoltError::ApiError(format!("Failed to parse confirm response: {e}")))?;

    if parsed.code != 0 || parsed.message != "OK" {
        return Err(BoltError::ApiError(format!(
            "Verification failed: {}",
            parsed.message
        )));
    }

    let auth_username = parsed
        .data
        .and_then(|d| d.auth)
        .and_then(|a| a.auth_username)
        .ok_or_else(|| BoltError::ApiError("No auth_username in response".into()))?;

    Ok(Session {
        session_id: pending.session_id.clone(),
        device_id: pending.device_id.clone(),
        auth_username,
        phone: pending.phone.clone(),
        created_at: chrono::Utc::now(),
        status: SessionStatus::Active,
        verification_channel: pending.verification_channel.clone(),
    })
}

fn expand_viewport_if_needed(v: BoltMapView) -> BoltMapView {
    let v = v.normalized();
    let min_span = 0.005_f64;
    let mut sw_lat = v.sw_lat;
    let mut ne_lat = v.ne_lat;
    let mut sw_lng = v.sw_lng;
    let mut ne_lng = v.ne_lng;

    if (ne_lat - sw_lat).abs() < min_span {
        let mid = (sw_lat + ne_lat) * 0.5;
        sw_lat = mid - min_span;
        ne_lat = mid + min_span;
    }
    if (ne_lng - sw_lng).abs() < min_span {
        let mid = (sw_lng + ne_lng) * 0.5;
        sw_lng = mid - min_span;
        ne_lng = mid + min_span;
    }

    BoltMapView {
        center_lat: v.center_lat,
        center_lng: v.center_lng,
        sw_lat,
        sw_lng,
        ne_lat,
        ne_lng,
    }
}

/// Poll taxi vehicles for an **active** session and map viewport.
pub async fn fetch_vehicles(
    session: &Session,
    view: &BoltMapView,
) -> Result<Vec<crate::vehicle::Vehicle>> {
    let auth_client = create_auth_client(&session.auth_username, &session.device_id)?;
    let v = expand_viewport_if_needed(*view);
    let lat = v.center_lat;
    let lng = v.center_lng;

    let url = format!(
        "{}/mobility/search/poll?version={}&rh_session_id={}&language={}&gps_lat={}&device_name={}&distinct_id=client-001&device_os_version={}&gps_accuracy_m={}&deviceId={}&deviceType={}&gps_lng={}&brand={}&lat={}&user_id={}&session_id={}&gps_age=0.1&lng={}",
        BASE_URL,
        VERSION,
        session.session_id,
        LANGUAGE,
        lat,
        DEVICE_NAME,
        DEVICE_OS_VERSION,
        GPS_ACCURACY_M,
        session.device_id,
        DEVICE_TYPE,
        lng,
        BRAND,
        lat,
        session.auth_username,
        session.session_id,
        lng
    );

    let body = serde_json::json!({
        "order_handle": {},
        "stage": "category_selection",
        "pickup_stop": { "lat": lat, "lng": lng },
        "viewport": {
            "south_west": { "lat": v.sw_lat, "lng": v.sw_lng },
            "north_east": { "lat": v.ne_lat, "lng": v.ne_lng }
        },
        "destination_stops": [{ "lat": lat + 0.005, "lng": lng + 0.005 }],
        "payment_method": { "type": "default", "id": "cash" }
    });

    let response = auth_client.post(&url).json(&body).send().await?;

    let vehicle_response: crate::vehicle::VehicleResponse = response.json().await?;

    let vehicles = vehicle_response
        .data
        .and_then(|d| d.vehicles)
        .and_then(|v| v.taxi)
        .map(|taxi_map| {
            taxi_map
                .into_iter()
                .flat_map(|(category, vs)| {
                    // The map key is the category group ("boda", "premium", …);
                    // carry it onto each vehicle as a type fallback.
                    vs.into_iter().map(move |v| {
                        let mut veh = crate::vehicle::Vehicle::from(v);
                        veh.category = category.clone();
                        veh
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(vehicles)
}

pub async fn search_locations(
    session: &Session,
    search_string: &str,
    lat: f64,
    lng: f64,
    country_iso2: &str,
) -> Result<serde_json::Value> {
    let auth_client = create_auth_client(&session.auth_username, &session.device_id)?;
    let mut query = common_query(session, lat, lng, country_iso2);
    query.push(("search_string", search_string.to_string()));
    query.push(("external_search", "false".to_string()));
    let url = api_url(HOST, "/rides/search/getDropoffSuggestions", &query)?;
    let response = auth_client.get(url).send().await?;
    Ok(response.json().await?)
}

pub async fn address_details(
    session: &Session,
    place_id: &str,
    source: &str,
    lat: f64,
    lng: f64,
    country_iso2: &str,
) -> Result<serde_json::Value> {
    let auth_client =
        create_auth_client_for_host(&session.auth_username, &session.device_id, NODE_HOST)?;
    let mut query = common_query(session, lat, lng, country_iso2);
    query.push(("place_id", place_id.to_string()));
    query.push(("source", source.to_string()));
    let url = api_url(
        NODE_HOST,
        "/user/user/findExternalSourceAddressDetails",
        &query,
    )?;
    let response = auth_client.get(url).send().await?;
    Ok(response.json().await?)
}

pub async fn ride_options(
    session: &Session,
    pickup: serde_json::Value,
    destination: serde_json::Value,
    country_iso2: &str,
    timezone: &str,
) -> Result<serde_json::Value> {
    let lat = pickup["lat"].as_f64().unwrap_or(0.0);
    let lng = pickup["lng"].as_f64().unwrap_or(0.0);
    let auth_client = create_auth_client(&session.auth_username, &session.device_id)?;
    let query = common_query(session, lat, lng, country_iso2);
    let url = api_url(HOST, "/rides/search/getRideOptions", &query)?;
    let body = serde_json::json!({
        "pickup_stop": {
            "is_confirmed": false,
            "lat": lat,
            "lng": lng,
            "full_address": pickup.get("fullAddress").or_else(|| pickup.get("full_address")).cloned().unwrap_or(serde_json::Value::Null),
            "place_id": pickup.get("placeId").or_else(|| pickup.get("place_id")).cloned().unwrap_or(serde_json::Value::Null),
            "address": pickup.get("address").cloned().unwrap_or(serde_json::Value::Null)
        },
        "payment_method": { "id": "cash", "type": "default" },
        "campaign_code": {},
        "destination_stops": [{
            "lat": destination["lat"].as_f64().unwrap_or(lat),
            "lng": destination["lng"].as_f64().unwrap_or(lng),
            "full_address": destination.get("fullAddress").or_else(|| destination.get("full_address")).cloned().unwrap_or(serde_json::Value::Null),
            "place_id": destination.get("placeId").or_else(|| destination.get("place_id")).cloned().unwrap_or(serde_json::Value::Null),
            "address": destination.get("address").cloned().unwrap_or(serde_json::Value::Null)
        }],
        "timezone": timezone
    });
    let response = auth_client.post(url).json(&body).send().await?;
    Ok(response.json().await?)
}

pub async fn pickup_data(
    session: &Session,
    pickup: serde_json::Value,
    destination: serde_json::Value,
    category_id: Option<String>,
    country_iso2: &str,
    timezone: &str,
) -> Result<serde_json::Value> {
    let lat = pickup["lat"].as_f64().unwrap_or(0.0);
    let lng = pickup["lng"].as_f64().unwrap_or(0.0);
    let auth_client =
        create_auth_client_for_host(&session.auth_username, &session.device_id, NODE_HOST)?;
    let query = common_query(session, lat, lng, country_iso2);
    let url = api_url(NODE_HOST, "/gateway/v1/getPickupData", &query)?;
    let body = serde_json::json!({
        "pickup_stop": {
            "lat": lat,
            "lng": lng,
            "full_address": pickup.get("fullAddress").or_else(|| pickup.get("full_address")).cloned().unwrap_or(serde_json::Value::Null),
            "place_id": pickup.get("placeId").or_else(|| pickup.get("place_id")).cloned().unwrap_or(serde_json::Value::Null),
            "address": pickup.get("address").cloned().unwrap_or(serde_json::Value::Null),
            "is_precise": true
        },
        "destination_stops": [{
            "lat": destination["lat"].as_f64().unwrap_or(lat),
            "lng": destination["lng"].as_f64().unwrap_or(lng),
            "full_address": destination.get("fullAddress").or_else(|| destination.get("full_address")).cloned().unwrap_or(serde_json::Value::Null),
            "place_id": destination.get("placeId").or_else(|| destination.get("place_id")).cloned().unwrap_or(serde_json::Value::Null),
            "address": destination.get("address").cloned().unwrap_or(serde_json::Value::Null)
        }],
        "reason": "confirm_pickup_pin_init",
        "timezone": timezone,
        "is_final": true,
        "is_scheduled_ride": false,
        "payment_method": { "id": "cash", "type": "default" },
        "category_id": category_id
    });
    let response = auth_client.post(url).json(&body).send().await?;
    Ok(response.json().await?)
}
