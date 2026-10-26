//! Typed models for every Faras (faras.com) endpoint.
//!
//! The Faras mobile app talks to `https://tma.faras.com` with plain JSON.
//! Every response carries a `success` flag; the models below keep the fields
//! that matter and park everything else in an `extra` map, so nothing the
//! server sends is ever lost.
//!
//! Two quirks of the API are worth remembering:
//!
//! * numbers arrive either as JSON numbers **or** as strings (`"300"`,
//!   `"1.64"`) — [`de_f64`] accepts both;
//! * flags arrive either as booleans **or** as `0`/`1` integers — see
//!   [`Flag`].

use serde::de::Deserializer;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The app version the captured traffic was made with.
pub const APP_VERSION: &str = "2.1.15";

/// OTP channel used by `/verification` and `/check_user_otp`.
pub const OTP_TYPE_SMS: i64 = 1;

/// The `type` used by `/getsettingdetailuser` for the rider app.
pub const SETTINGS_TYPE_RIDER: &str = "2";

// ── shared building blocks ───────────────────────────────────────────────────

/// A `0`/`1` integer flag or a real boolean — the API mixes both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Flag {
    Bool(bool),
    Int(i64),
}

impl Flag {
    /// The flag as a plain boolean.
    pub fn as_bool(&self) -> bool {
        match self {
            Flag::Bool(b) => *b,
            Flag::Int(i) => *i != 0,
        }
    }
}

impl From<Flag> for bool {
    fn from(f: Flag) -> bool {
        f.as_bool()
    }
}

/// A `[lat, lon]` pair — the shape the API uses for every coordinate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeoPoint {
    pub lat: f64,
    pub lon: f64,
}

impl GeoPoint {
    pub fn new(lat: f64, lon: f64) -> Self {
        Self { lat, lon }
    }
}

impl From<[f64; 2]> for GeoPoint {
    fn from(v: [f64; 2]) -> Self {
        Self {
            lat: v[0],
            lon: v[1],
        }
    }
}

impl From<GeoPoint> for [f64; 2] {
    fn from(p: GeoPoint) -> Self {
        [p.lat, p.lon]
    }
}

impl Serialize for GeoPoint {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        [self.lat, self.lon].serialize(s)
    }
}

impl<'de> Deserialize<'de> for GeoPoint {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let arr = <[f64; 2]>::deserialize(d)?;
        Ok(GeoPoint::from(arr))
    }
}

/// Accepts a JSON number **or** a numeric string and yields `None` for
/// `null` / empty values.
pub fn de_f64<'de, D>(d: D) -> Result<Option<f64>, D::Error>
where
    D: Deserializer<'de>,
{
    let v = Value::deserialize(d)?;
    Ok(match v {
        Value::Null => None,
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            let s = s.trim();
            if s.is_empty() {
                None
            } else {
                s.parse::<f64>().ok()
            }
        }
        _ => None,
    })
}

/// Requests that carry the session token and the user id.
pub trait Authenticated {
    /// Stamp the session credentials onto the request.
    fn set_auth(&mut self, token: &str, user_id: &str);
}

// ── auth ─────────────────────────────────────────────────────────────────────

/// Body of `POST /userslogin`.
#[derive(Debug, Clone, Serialize)]
pub struct LoginRequest {
    /// Local phone number, e.g. `"700000000"`.
    pub phone: String,
    /// Dialling code, e.g. `"+255"`.
    pub country_phone_code: String,
    /// The app sends an empty password and passes the OTP in `number`.
    pub password: String,
    /// OTP (or password) typed by the user.
    pub number: String,
    pub device_id: String,
    /// FCM push token.
    pub device_token: String,
    /// `"ios"` or `"android"`.
    pub device_type: String,
    pub device_timezone: String,
    pub app_version: String,
    pub language_code: String,
    /// `"manual"`, `"facebook"`, …
    pub login_by: String,
    /// Social id, empty for a manual login.
    pub social_unique_id: String,
}

impl LoginRequest {
    /// A minimal manual login request; fill in the rest with the setters.
    pub fn manual(phone: impl Into<String>, country_phone_code: impl Into<String>) -> Self {
        Self {
            phone: phone.into(),
            country_phone_code: country_phone_code.into(),
            password: String::new(),
            number: String::new(),
            device_id: String::new(),
            device_token: String::new(),
            device_type: "ios".to_string(),
            device_timezone: "Africa/Dar_es_Salaam".to_string(),
            app_version: APP_VERSION.to_string(),
            language_code: "en".to_string(),
            login_by: "manual".to_string(),
            social_unique_id: String::new(),
        }
    }

    pub fn with_otp(mut self, otp: impl Into<String>) -> Self {
        self.number = otp.into();
        self
    }

    pub fn with_device_id(mut self, id: impl Into<String>) -> Self {
        self.device_id = id.into();
        self
    }

    pub fn with_device_token(mut self, token: impl Into<String>) -> Self {
        self.device_token = token.into();
        self
    }
}

/// Body of `POST /verification` — asks Faras to send an OTP.
#[derive(Debug, Clone, Serialize)]
pub struct VerificationRequest {
    pub phone: String,
    pub country_phone_code: String,
    /// Channel of the code (1 = SMS).
    #[serde(rename = "type")]
    pub otp_type: i64,
    /// 1 = deliver the code over WhatsApp instead of SMS.
    pub use_whatsapp: i64,
    pub sms_type: i64,
}

impl VerificationRequest {
    pub fn new(phone: impl Into<String>, country_phone_code: impl Into<String>) -> Self {
        Self {
            phone: phone.into(),
            country_phone_code: country_phone_code.into(),
            otp_type: OTP_TYPE_SMS,
            use_whatsapp: 0,
            sms_type: 0,
        }
    }

    pub fn via_whatsapp(mut self) -> Self {
        self.use_whatsapp = 1;
        self
    }
}

/// Response of `POST /verification`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VerificationResponse {
    pub success: bool,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Body of `POST /check_user_otp`.
#[derive(Debug, Clone, Serialize)]
pub struct CheckOtpRequest {
    pub phone: String,
    pub country_phone_code: String,
    pub otp: String,
    /// Channel the code was delivered through (1 = SMS).
    #[serde(rename = "type")]
    pub otp_type: i64,
}

impl CheckOtpRequest {
    pub fn new(
        phone: impl Into<String>,
        country_phone_code: impl Into<String>,
        otp: impl Into<String>,
    ) -> Self {
        Self {
            phone: phone.into(),
            country_phone_code: country_phone_code.into(),
            otp: otp.into(),
            otp_type: OTP_TYPE_SMS,
        }
    }
}

/// Response of `POST /check_user_otp`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CheckOtpResponse {
    pub success: bool,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Response of `POST /userslogin`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LoginResponse {
    pub success: bool,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub user_id: Option<String>,
    #[serde(default)]
    pub token: Option<String>,
    #[serde(default)]
    pub first_name: Option<String>,
    #[serde(default)]
    pub middle_name: Option<String>,
    #[serde(default)]
    pub last_name: Option<String>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub country_phone_code: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default, rename = "is_email_verified")]
    pub is_email_verified: Option<bool>,
    /// Relative path of the profile picture, e.g. `user_profile/<id>.jpg.jpg`.
    #[serde(default)]
    pub picture: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub zipcode: Option<String>,
    #[serde(default)]
    pub login_by: Option<String>,
    #[serde(default)]
    pub social_unique_id: Option<String>,
    #[serde(default)]
    pub device_token: Option<String>,
    #[serde(default)]
    pub device_type: Option<String>,
    #[serde(default)]
    pub device_timezone: Option<String>,
    #[serde(default)]
    pub referral_code: Option<String>,
    #[serde(default)]
    pub is_approved: Option<Flag>,
    #[serde(default)]
    pub app_version: Option<String>,
    #[serde(default)]
    pub is_referral: Option<Flag>,
    #[serde(default)]
    pub is_document_uploaded: Option<Flag>,
    #[serde(default)]
    pub is_ebirr_user: Option<Flag>,
    #[serde(default)]
    pub country_detail: Option<CountryDetail>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl LoginResponse {
    /// The rider's full name, if the account has one.
    pub fn full_name(&self) -> Option<String> {
        let parts: Vec<&str> = [&self.first_name, &self.middle_name, &self.last_name]
            .into_iter()
            .flatten()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect();
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" "))
        }
    }
}

/// The country block that comes with a login / promotion response.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CountryDetail {
    #[serde(default, rename = "_id")]
    pub id: Option<String>,
    #[serde(default)]
    pub phone_number_length: Option<i64>,
    #[serde(default)]
    pub is_referral: Option<Flag>,
    #[serde(default)]
    pub countryname: Option<String>,
    #[serde(default)]
    pub flag_url: Option<String>,
    #[serde(default)]
    pub countryphonecode: Option<String>,
    #[serde(default, rename = "userSms")]
    pub user_sms: Option<Flag>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ── city configuration (`/typelist_selectedcountrycity`) ─────────────────────

/// Body of `POST /typelist_selectedcountrycity`.
#[derive(Debug, Clone, Serialize)]
pub struct CityConfigRequest {
    pub token: String,
    pub user_id: String,
    pub city: String,
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
    pub app_version: String,
}

impl CityConfigRequest {
    pub fn new(
        country: impl Into<String>,
        city: impl Into<String>,
        latitude: f64,
        longitude: f64,
    ) -> Self {
        Self {
            token: String::new(),
            user_id: String::new(),
            city: city.into(),
            country: country.into(),
            latitude,
            longitude,
            app_version: APP_VERSION.to_string(),
        }
    }
}

impl Authenticated for CityConfigRequest {
    fn set_auth(&mut self, token: &str, user_id: &str) {
        self.token = token.to_string();
        self.user_id = user_id.to_string();
    }
}

/// Response of `POST /typelist_selectedcountrycity` — the app's main
/// configuration blob: enabled services, city rules, service types, prices.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CityConfigResponse {
    pub success: bool,
    /// FarasMiles balance of the user.
    #[serde(default)]
    pub user_points: Option<String>,
    /// Which top-level services are enabled in the city.
    #[serde(default)]
    pub services: Vec<ServiceFlag>,
    #[serde(default)]
    pub completed_request: Option<i64>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub city_detail: Option<CityDetail>,
    #[serde(default)]
    pub discount_percentage: Option<f64>,
    #[serde(default)]
    pub maximum_discount_value: Option<f64>,
    #[serde(default)]
    pub payment_gateway: Vec<Value>,
    /// The service types available in the city, with their pricing rules.
    #[serde(default)]
    pub citytypes: Vec<CityType>,
    #[serde(default)]
    pub emergencytypes: Vec<Value>,
    #[serde(default)]
    pub server_time: Option<String>,
    #[serde(default)]
    pub is_promo_voucher_active: Option<bool>,
    #[serde(default)]
    pub countryname: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub is_qr_code_trip_service_aviailabe: Option<bool>,
    #[serde(default)]
    pub user_weekly_options: Vec<WeeklyOption>,
    #[serde(default)]
    pub user_weekly_goals: Option<bool>,
    #[serde(default)]
    pub weekly_goal_id: Option<String>,
    #[serde(default)]
    pub completed_trips: Option<i64>,
    #[serde(default)]
    pub promotion: Option<Promotion>,
    #[serde(default)]
    pub user_favourite_location: Option<bool>,
    #[serde(default)]
    pub enable_alternative_trip_rider: Option<bool>,
    #[serde(default)]
    pub autocomplete_map_from: Option<i64>,
    #[serde(default)]
    pub show_databundles: Option<bool>,
    #[serde(default)]
    pub show_driver_data_bundles: Option<bool>,
    #[serde(default, rename = "App_notification_data")]
    pub app_notification_data: Vec<Value>,
    #[serde(default)]
    pub enable_point_expiration: Option<bool>,
    #[serde(default)]
    pub zoom_level: Option<i64>,
    #[serde(default)]
    pub show_fares_breakdown: Option<bool>,
    #[serde(default)]
    pub is_faraspay_enabled: Option<bool>,
    #[serde(default)]
    pub use_mobility_service: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl CityConfigResponse {
    /// Look up a service type by its display name (`"Boda"`, `"Faras"`, …).
    pub fn service_type(&self, typename: &str) -> Option<&CityType> {
        self.citytypes
            .iter()
            .find(|t| t.typename.as_deref() == Some(typename))
    }

    /// `true` when the given top-level service is enabled in this city.
    pub fn service_enabled(&self, title: &str) -> bool {
        self.services
            .iter()
            .find(|s| s.title.eq_ignore_ascii_case(title))
            .map(|s| s.is_ready != 0)
            .unwrap_or(false)
    }
}

/// One entry of the `services` array (`Taxi`, `Food`, `Bus`, …).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ServiceFlag {
    #[serde(rename = "Title")]
    pub title: String,
    #[serde(rename = "isReady")]
    pub is_ready: i64,
}

/// The city configuration block.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CityDetail {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub countryid: Option<String>,
    #[serde(default)]
    pub countryname: Option<String>,
    #[serde(default)]
    pub cityname: Option<String>,
    #[serde(default)]
    pub full_cityname: Option<String>,
    #[serde(default)]
    pub citycode: Option<String>,
    #[serde(default)]
    pub zipcode: Option<String>,
    #[serde(default)]
    pub hqcallcenter: Option<String>,
    #[serde(default)]
    pub unit: Option<f64>,
    #[serde(default)]
    pub city_currency: Option<String>,
    #[serde(default)]
    pub city_exchange_rate: Option<f64>,
    #[serde(default, rename = "cityRadius")]
    pub city_radius: Option<f64>,
    #[serde(default, rename = "cityLatLong")]
    pub city_lat_long: Option<GeoPoint>,
    #[serde(default)]
    pub timezone: Option<String>,
    #[serde(default)]
    pub is_payment_mode_cash: Option<Flag>,
    #[serde(default)]
    pub is_payment_mode_card: Option<Flag>,
    #[serde(default)]
    pub is_business: Option<Flag>,
    #[serde(default)]
    pub is_food: Option<Flag>,
    #[serde(default)]
    pub is_bus: Option<Flag>,
    #[serde(default)]
    pub is_service: Option<Flag>,
    #[serde(default)]
    pub is_delivery: Option<Flag>,
    #[serde(default)]
    pub is_reward: Option<Flag>,
    #[serde(default)]
    pub is_mart: Option<Flag>,
    #[serde(default)]
    pub skip_destination: Option<i64>,
    #[serde(default)]
    pub visited_areas: Vec<VisitedArea>,
    #[serde(default)]
    pub city_tolls: Vec<CityToll>,
    #[serde(default)]
    pub payment_gateway: Vec<Value>,
    #[serde(default)]
    pub is_commission: Option<Flag>,
    #[serde(default)]
    pub warning_value: Option<f64>,
    #[serde(default)]
    pub closing_value: Option<f64>,
    #[serde(default)]
    pub cancel_punishment_enable: Option<Flag>,
    #[serde(default)]
    pub punishment_cancels: Option<f64>,
    #[serde(default)]
    pub user_cancel_punishment_enable: Option<Flag>,
    #[serde(default)]
    pub user_cancel_punishment_hours: Option<f64>,
    #[serde(default)]
    pub user_punishment_cancels: Option<f64>,
    #[serde(default)]
    pub have_discount: Option<i64>,
    #[serde(default)]
    pub discount_type: Option<i64>,
    #[serde(default)]
    pub discount_percentage: Option<f64>,
    #[serde(default)]
    pub maximum_discount_value: Option<f64>,
    #[serde(default)]
    pub calculate_traffic_time: Option<i64>,
    #[serde(default)]
    pub is_partial_payment: Option<bool>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A place the city has seen trips to.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VisitedArea {
    #[serde(default, deserialize_with = "de_f64")]
    pub latitude: Option<f64>,
    #[serde(default, deserialize_with = "de_f64")]
    pub longitude: Option<f64>,
    #[serde(default)]
    pub destination_address: Option<String>,
    #[serde(default)]
    pub featured_destination_address: Option<String>,
}

/// A toll gate and the fee that applies per service type.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CityToll {
    #[serde(default, deserialize_with = "de_f64")]
    pub latitude: Option<f64>,
    #[serde(default, deserialize_with = "de_f64")]
    pub longitude: Option<f64>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "de_f64")]
    pub toll_amount: Option<f64>,
    /// e.g. `"Faras/Faras XL"`.
    #[serde(default)]
    pub service_name: Option<String>,
    /// Global service-type ids this toll applies to.
    #[serde(default)]
    pub service_type: Vec<String>,
}

/// A service type offered in the city, together with its pricing rules.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CityType {
    /// Id of the *city* service type (used by the booking endpoints).
    #[serde(rename = "_id")]
    pub id: String,
    /// Id of the global service type.
    #[serde(default)]
    pub typeid: Option<String>,
    #[serde(default)]
    pub typename: Option<String>,
    #[serde(default)]
    pub countryid: Option<String>,
    #[serde(default)]
    pub countryname: Option<String>,
    #[serde(default)]
    pub cityid: Option<String>,
    #[serde(default)]
    pub cityname: Option<String>,
    #[serde(default)]
    pub base_price: Option<f64>,
    #[serde(default)]
    pub price_per_unit_distance: Option<f64>,
    #[serde(default)]
    pub price_for_total_time: Option<f64>,
    #[serde(default)]
    pub price_for_waiting_time: Option<f64>,
    #[serde(default)]
    pub waiting_time_start_after_minute: Option<f64>,
    #[serde(default)]
    pub min_fare: Option<f64>,
    #[serde(default)]
    pub special_min_fare: Option<f64>,
    #[serde(default)]
    pub tax: Option<f64>,
    #[serde(default)]
    pub max_space: Option<i64>,
    #[serde(default)]
    pub is_visible: Option<i64>,
    #[serde(default)]
    pub priority: Option<i64>,
    #[serde(default)]
    pub is_corporate: Option<i64>,
    #[serde(default)]
    pub is_buiesness: Option<i64>,
    #[serde(default)]
    pub is_fixed_fare: Option<i64>,
    #[serde(default)]
    pub fixed_fare_price: Option<f64>,
    #[serde(default)]
    pub surge_multiplier: Option<f64>,
    #[serde(default)]
    pub surge_start_hour: Option<i64>,
    #[serde(default)]
    pub surge_end_hour: Option<i64>,
    #[serde(default)]
    pub is_surge_hours: Option<i64>,
    #[serde(default)]
    pub zone_multiplier: Option<f64>,
    #[serde(default)]
    pub is_zone: Option<i64>,
    #[serde(default)]
    pub allow_discount: Option<i64>,
    #[serde(default)]
    pub discount_value: Option<f64>,
    #[serde(default)]
    pub maximum_discount_value: Option<f64>,
    #[serde(default)]
    pub minimum_value_for_discount: Option<f64>,
    #[serde(default)]
    pub cancellation_fee: Option<f64>,
    #[serde(default)]
    pub provider_profit: Option<f64>,
    #[serde(default)]
    pub is_trip_price_locked: Option<i64>,
    #[serde(default)]
    pub type_details: Option<TypeDetails>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The global part of a service type (name, images, vehicle class).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TypeDetails {
    #[serde(rename = "_id", default)]
    pub id: Option<String>,
    #[serde(default)]
    pub typename: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub type_image_url: Option<String>,
    #[serde(default)]
    pub map_pin_image_url: Option<String>,
    #[serde(default)]
    pub priority: Option<i64>,
    #[serde(default)]
    pub is_business: Option<i64>,
    #[serde(default)]
    pub is_public_service: Option<i64>,
    #[serde(default)]
    pub is_need_destination: Option<i64>,
    /// `"MOTORCYCLE"`, `"TRICYCLE"`, `"CAR"`, …
    #[serde(default)]
    pub vehicle_type_enum: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A weekly miles goal shown on the home screen.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WeeklyOption {
    #[serde(default)]
    pub target_id: Option<String>,
    #[serde(default)]
    pub target_name: Option<String>,
    #[serde(default)]
    pub main_target: Option<i64>,
    #[serde(default)]
    pub main_value: Option<i64>,
    #[serde(default)]
    pub plus_target: Option<i64>,
    #[serde(default)]
    pub plus_value: Option<i64>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub id: Option<String>,
}

/// The promotion / discount block.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Promotion {
    /// Percentage or amount, depending on `promotion_type`.
    #[serde(default)]
    pub current_promotion: Option<f64>,
    #[serde(default)]
    pub max_promotion: Option<f64>,
    #[serde(default)]
    pub promotion_trips: Option<i64>,
    #[serde(default)]
    pub promotion_type: Option<i64>,
    #[serde(default)]
    pub promotion_used_trips: Option<i64>,
    #[serde(default)]
    pub promotion_trips_left: Option<i64>,
    #[serde(default)]
    pub has_promo: Option<bool>,
    #[serde(default)]
    pub promo_info: Option<String>,
    #[serde(default)]
    pub promo_expire_date: Option<String>,
    #[serde(default)]
    pub color_code: Option<String>,
}

// ── fares (`/calculate_trip_fares`) ──────────────────────────────────────────

/// Body of `POST /calculate_trip_fares`.
#[derive(Debug, Clone, Serialize)]
pub struct TripFareRequest {
    pub token: String,
    pub user_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place_id: Option<String>,
    pub device_detail: String,
    pub city_id: String,
    pub index: i64,
    pub language_code: String,
    pub is_first_time_estimated: bool,
    pub is_corporate: i64,
    pub delta_distance: f64,
    pub move_threshold: f64,
    pub skip_destination: i64,
    pub pickup_latitude: f64,
    pub pickup_longitude: f64,
    pub app_version: String,
    pub destination_latitude: f64,
    pub destination_longitude: f64,
    pub source_address: String,
    pub destination_address: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop1_latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop1_longitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop2_latitude: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop2_longitude: Option<f64>,
    pub is_stops_updated: String,
    pub is_luggage: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub luggage_count: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_per_luggage: Option<f64>,
}

impl TripFareRequest {
    /// A request for a simple two-point trip.
    pub fn new(city_id: impl Into<String>, pickup: GeoPoint, destination: GeoPoint) -> Self {
        Self {
            token: String::new(),
            user_id: String::new(),
            place_id: None,
            device_detail: "Manufacturer: iphone, Model: iPhone12,1, IOS: 26.2".to_string(),
            city_id: city_id.into(),
            index: -1,
            language_code: "en".to_string(),
            is_first_time_estimated: true,
            is_corporate: 0,
            delta_distance: 0.0,
            move_threshold: 0.0,
            skip_destination: 0,
            pickup_latitude: pickup.lat,
            pickup_longitude: pickup.lon,
            app_version: APP_VERSION.to_string(),
            destination_latitude: destination.lat,
            destination_longitude: destination.lon,
            source_address: String::new(),
            destination_address: String::new(),
            stop1_latitude: None,
            stop1_longitude: None,
            stop2_latitude: None,
            stop2_longitude: None,
            is_stops_updated: "1".to_string(),
            is_luggage: false,
            luggage_count: None,
            price_per_luggage: None,
        }
    }

    pub fn with_addresses(
        mut self,
        source: impl Into<String>,
        destination: impl Into<String>,
    ) -> Self {
        self.source_address = source.into();
        self.destination_address = destination.into();
        self
    }

    pub fn with_device_detail(mut self, detail: impl Into<String>) -> Self {
        self.device_detail = detail.into();
        self
    }

    /// Adds an intermediate stop (the app supports up to two).
    pub fn with_stop1(mut self, point: GeoPoint) -> Self {
        self.stop1_latitude = Some(point.lat);
        self.stop1_longitude = Some(point.lon);
        self
    }

    pub fn with_stop2(mut self, point: GeoPoint) -> Self {
        self.stop2_latitude = Some(point.lat);
        self.stop2_longitude = Some(point.lon);
        self
    }

    pub fn with_luggage(mut self, count: i64, price_per_luggage: f64) -> Self {
        self.is_luggage = count > 0;
        self.luggage_count = Some(count);
        self.price_per_luggage = Some(price_per_luggage);
        self
    }
}

impl Authenticated for TripFareRequest {
    fn set_auth(&mut self, token: &str, user_id: &str) {
        self.token = token.to_string();
        self.user_id = user_id.to_string();
    }
}

/// Response of `POST /calculate_trip_fares`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TripFareResponse {
    pub success: bool,
    #[serde(default)]
    pub payment_option_id: Option<Value>,
    #[serde(default)]
    pub is_wallet_payment_allowed: Option<bool>,
    #[serde(default)]
    pub refresh_milliseconds: Option<i64>,
    #[serde(default)]
    pub payment_option: Option<String>,
    #[serde(default)]
    pub require_corporate_reason: Option<bool>,
    #[serde(default)]
    pub show_tip_before_request: Option<bool>,
    #[serde(default)]
    pub tip_values: Vec<Value>,
    #[serde(default)]
    pub is_corporate_user: Option<i64>,
    #[serde(default)]
    pub zone_id: Option<Value>,
    /// One quote per service type.
    #[serde(default)]
    pub prices: Vec<ServicePrice>,
    /// The route the quote is based on.
    #[serde(default)]
    pub estimation_result: Option<EstimationResult>,
    #[serde(default)]
    pub minimum_trip_distance_allowed: Option<f64>,
    #[serde(default)]
    pub show_fares_breakdown: Option<bool>,
    #[serde(default)]
    pub user_confirm_order: Option<bool>,
    #[serde(default)]
    pub wallet: Option<f64>,
    #[serde(default)]
    pub luggage: Option<Luggage>,
    #[serde(default)]
    pub is_destination_favourite: Option<bool>,
    #[serde(default)]
    pub favourite_location_id: Option<Value>,
    /// Ids of the service types that were quoted.
    #[serde(default)]
    pub service_ids: Vec<String>,
    #[serde(default)]
    pub city_id: Option<String>,
    #[serde(default)]
    pub move_threshold: Option<f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl TripFareResponse {
    /// The quote for one service type, matched by display name.
    pub fn price_of(&self, typename: &str) -> Option<&ServicePrice> {
        self.prices
            .iter()
            .find(|p| p.typename.as_deref() == Some(typename))
    }

    /// The cheapest quote of the response.
    pub fn cheapest(&self) -> Option<&ServicePrice> {
        self.prices.iter().min_by(|a, b| {
            a.total
                .unwrap_or(f64::MAX)
                .partial_cmp(&b.total.unwrap_or(f64::MAX))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    }
}

/// One priced service type.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ServicePrice {
    /// Id of the city service type this quote belongs to.
    #[serde(rename = "_id")]
    pub id: String,
    #[serde(default)]
    pub typename: Option<String>,
    /// Relative path of the service image, e.g. `service_type_images/<id>.png`.
    #[serde(default)]
    pub type_image_url: Option<String>,
    /// Relative path of the map pin image.
    #[serde(default)]
    pub map_pin_image_url: Option<String>,
    #[serde(default)]
    pub is_corporate: Option<i64>,
    #[serde(default)]
    pub tax_fee: Option<f64>,
    #[serde(default)]
    pub base_price: Option<f64>,
    #[serde(default)]
    pub price_per_unit_distance: Option<f64>,
    #[serde(default)]
    pub price_for_total_time: Option<f64>,
    #[serde(default)]
    pub price_for_waiting_time: Option<f64>,
    #[serde(default)]
    pub min_fare: Option<f64>,
    #[serde(default)]
    pub max_space: Option<i64>,
    #[serde(default, rename = "luggagePrice")]
    pub luggage_price: Option<f64>,
    /// The price the rider is quoted.
    #[serde(default)]
    pub total: Option<f64>,
    /// The price before any discount.
    #[serde(default)]
    pub old_fare: Option<f64>,
    #[serde(default)]
    pub toll_amount: Option<f64>,
    #[serde(default)]
    pub city_currency: Option<String>,
    /// Distance unit the price rules use (1 = kilometre).
    #[serde(default)]
    pub unit: Option<f64>,
    /// Estimated trip duration in minutes.
    #[serde(default)]
    pub estimated_time: Option<String>,
    /// Estimated trip distance in kilometres.
    #[serde(default)]
    pub estimated_distance: Option<String>,
    #[serde(default)]
    pub zone_value: Option<f64>,
    #[serde(default)]
    pub is_min_fare_used: Option<i64>,
    #[serde(default)]
    pub zone_multiplier_value: Option<f64>,
    #[serde(default)]
    pub prime_multiplier: Option<f64>,
    /// Server-side signature of the quote (`<md5>:<sha512>`).
    #[serde(default)]
    pub hash_data: Option<String>,
    #[serde(default)]
    pub discounted_amount: Option<f64>,
    #[serde(default)]
    pub availability: Option<bool>,
    #[serde(default)]
    pub is_hourly_rental: Option<i64>,
    #[serde(default)]
    pub hourly_price: Option<f64>,
    #[serde(default)]
    pub minimum_hours: Option<f64>,
    #[serde(default)]
    pub maximum_hours: Option<f64>,
    #[serde(default)]
    pub grace_period: Option<f64>,
    #[serde(default)]
    pub grace_duration_min: Option<f64>,
    #[serde(default)]
    pub grace_fee_per_min: Option<f64>,
    #[serde(default)]
    pub extra_minimum_hours: Option<f64>,
    #[serde(default)]
    pub extra_maximum_hours: Option<f64>,
    #[serde(default)]
    pub notice_time: Option<f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The route behind a quote.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EstimationResult {
    /// Distance in kilometres.
    #[serde(default)]
    pub est_km: Option<String>,
    /// Duration in minutes.
    #[serde(default)]
    pub est_time: Option<String>,
    /// The polyline of the route.
    #[serde(default)]
    pub estimated_path: Vec<GeoPoint>,
    #[serde(default)]
    pub stop_count: Option<i64>,
    #[serde(default)]
    pub index: Option<i64>,
    /// The routing engine that produced the route (`"VALHALLA"`).
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub returned_meters: Option<f64>,
    #[serde(default)]
    pub returned_seconds: Option<f64>,
    #[serde(default)]
    pub has_extra_traffic: Option<bool>,
    #[serde(default)]
    pub geo1: Option<Value>,
    #[serde(default)]
    pub geo2: Option<Value>,
}

/// Luggage surcharge rules of the city.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Luggage {
    #[serde(default)]
    pub is_luggage_service_available: Option<bool>,
    #[serde(default)]
    pub price_per_luggage: Option<f64>,
}

// ── nearby drivers (`/get_nearby_providers`) ─────────────────────────────────

/// Body of `POST /get_nearby_providers`.
#[derive(Debug, Clone, Serialize)]
pub struct NearbyProvidersRequest {
    pub latitude: f64,
    pub longitude: f64,
    pub token: String,
    pub user_id: String,
    pub city_id: String,
    /// The app sends `1` for the new driver-distribution scheme.
    pub new_app: i64,
}

impl NearbyProvidersRequest {
    pub fn new(city_id: impl Into<String>, point: GeoPoint) -> Self {
        Self {
            latitude: point.lat,
            longitude: point.lon,
            token: String::new(),
            user_id: String::new(),
            city_id: city_id.into(),
            new_app: 1,
        }
    }
}

impl Authenticated for NearbyProvidersRequest {
    fn set_auth(&mut self, token: &str, user_id: &str) {
        self.token = token.to_string();
        self.user_id = user_id.to_string();
    }
}

/// Response of `POST /get_nearby_providers`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NearbyProvidersResponse {
    pub success: bool,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub providers: Vec<Provider>,
    #[serde(default)]
    pub prices: Vec<ServicePrice>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A driver (or rider) around the requested point.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Provider {
    #[serde(rename = "_id")]
    pub id: String,
    #[serde(default, rename = "providerLocation")]
    pub provider_location: Option<GeoPoint>,
    #[serde(default, rename = "providerPreviousLocation")]
    pub provider_previous_location: Option<GeoPoint>,
    #[serde(default)]
    pub service_type: Option<String>,
    #[serde(default)]
    pub typename: Option<String>,
    #[serde(default)]
    pub map_pin_image_url: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ── payments (`/get_payment_method`) ─────────────────────────────────────────

/// Body of `POST /get_payment_method`.
#[derive(Debug, Clone, Serialize)]
pub struct PaymentMethodRequest {
    pub token: String,
    pub user_id: String,
}

impl PaymentMethodRequest {
    pub fn new() -> Self {
        Self {
            token: String::new(),
            user_id: String::new(),
        }
    }
}

impl Default for PaymentMethodRequest {
    fn default() -> Self {
        Self::new()
    }
}

impl Authenticated for PaymentMethodRequest {
    fn set_auth(&mut self, token: &str, user_id: &str) {
        self.token = token.to_string();
        self.user_id = user_id.to_string();
    }
}

/// Response of `POST /get_payment_method`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PaymentMethodResponse {
    pub success: bool,
    #[serde(default)]
    pub active_promo_count: Option<i64>,
    #[serde(default)]
    pub current_payment_id: Option<String>,
    #[serde(default)]
    pub wallet_balance: Option<f64>,
    #[serde(default)]
    pub options: Vec<PaymentOption>,
    #[serde(default)]
    pub wallet_on_off: Option<bool>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One payment option (cash, wallet, card, …).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PaymentOption {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub balance: Option<f64>,
    #[serde(rename = "_id", default)]
    pub id: Option<String>,
}

// ── recent locations (`/get_recent_locations`) ───────────────────────────────

/// Body of `POST /get_recent_locations`.
#[derive(Debug, Clone, Serialize)]
pub struct RecentLocationsRequest {
    pub token: String,
    pub user_id: String,
    pub latitude: String,
    pub longitude: String,
}

impl RecentLocationsRequest {
    pub fn new(point: GeoPoint) -> Self {
        Self {
            token: String::new(),
            user_id: String::new(),
            latitude: point.lat.to_string(),
            longitude: point.lon.to_string(),
        }
    }
}

impl Authenticated for RecentLocationsRequest {
    fn set_auth(&mut self, token: &str, user_id: &str) {
        self.token = token.to_string();
        self.user_id = user_id.to_string();
    }
}

/// Response of `POST /get_recent_locations`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RecentLocationsResponse {
    pub success: bool,
    #[serde(default)]
    pub recent_locations: Vec<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ── trip status (`/usergettripstatus`) ──────────────────────────────────────

/// Body of `POST /usergettripstatus`.
#[derive(Debug, Clone, Serialize)]
pub struct TripStatusRequest {
    pub token: String,
    pub user_id: String,
}

impl TripStatusRequest {
    pub fn new() -> Self {
        Self {
            token: String::new(),
            user_id: String::new(),
        }
    }
}

impl Default for TripStatusRequest {
    fn default() -> Self {
        Self::new()
    }
}

impl Authenticated for TripStatusRequest {
    fn set_auth(&mut self, token: &str, user_id: &str) {
        self.token = token.to_string();
        self.user_id = user_id.to_string();
    }
}

/// Response of `POST /usergettripstatus`.
///
/// Faras answers with `success: false` and `error_code: "453"` when the user
/// has no active trip — that is a normal state, not a transport error.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TripStatusResponse {
    pub success: bool,
    #[serde(default)]
    pub error_code: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub trip: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl TripStatusResponse {
    /// Faras' "no active trip" error code.
    pub const ERR_NO_ACTIVE_TRIP: &'static str = "453";

    /// `true` when the rider simply has no trip in progress.
    pub fn no_active_trip(&self) -> bool {
        !self.success && self.error_code.as_deref() == Some(Self::ERR_NO_ACTIVE_TRIP)
    }
}

// ── history (`/userhistory`) ─────────────────────────────────────────────────

/// Body of `POST /userhistory`.
#[derive(Debug, Clone, Serialize)]
pub struct UserHistoryRequest {
    pub token: String,
    pub user_id: String,
}

impl UserHistoryRequest {
    pub fn new() -> Self {
        Self {
            token: String::new(),
            user_id: String::new(),
        }
    }
}

impl Default for UserHistoryRequest {
    fn default() -> Self {
        Self::new()
    }
}

impl Authenticated for UserHistoryRequest {
    fn set_auth(&mut self, token: &str, user_id: &str) {
        self.token = token.to_string();
        self.user_id = user_id.to_string();
    }
}

/// Response of `POST /userhistory`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UserHistoryResponse {
    pub success: bool,
    #[serde(default)]
    pub trips: Vec<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ── promotions (`/getuserpromotions`) ────────────────────────────────────────

/// Body of `POST /getuserpromotions`.
#[derive(Debug, Clone, Serialize)]
pub struct UserPromotionRequest {
    pub token: String,
    pub user_id: String,
    pub city: String,
    #[serde(rename = "subAdminCity")]
    pub sub_admin_city: String,
    pub latitude: String,
    pub longitude: String,
}

impl UserPromotionRequest {
    pub fn new(city: impl Into<String>, point: GeoPoint) -> Self {
        let city = city.into();
        Self {
            token: String::new(),
            user_id: String::new(),
            sub_admin_city: city.clone(),
            city,
            latitude: point.lat.to_string(),
            longitude: point.lon.to_string(),
        }
    }
}

impl Authenticated for UserPromotionRequest {
    fn set_auth(&mut self, token: &str, user_id: &str) {
        self.token = token.to_string();
        self.user_id = user_id.to_string();
    }
}

/// Response of `POST /getuserpromotions`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UserPromotionResponse {
    pub success: bool,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
    #[serde(default)]
    pub discount_percentage: Option<f64>,
    #[serde(default)]
    pub max_miles_per_trip: Option<i64>,
    #[serde(default)]
    pub point_value: Option<i64>,
    #[serde(default)]
    pub bonus_to_userreferral: Option<i64>,
    #[serde(default)]
    pub is_referral: Option<bool>,
    #[serde(default)]
    pub maximum_discount_value: Option<f64>,
    #[serde(default)]
    pub is_points: Option<bool>,
    #[serde(default)]
    pub promotion: Option<Promotion>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ── app settings (`/getsettingdetailuser`) ───────────────────────────────────

/// Body of `POST /getsettingdetailuser`.
#[derive(Debug, Clone, Serialize)]
pub struct AppSettingsRequest {
    pub app_version: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub token: String,
    /// `"2"` for the rider app, `"1"` for the driver app.
    #[serde(rename = "type")]
    pub user_type: String,
    pub user_id: String,
}

impl AppSettingsRequest {
    pub fn new() -> Self {
        Self {
            app_version: APP_VERSION.to_string(),
            latitude: None,
            longitude: None,
            token: String::new(),
            user_type: SETTINGS_TYPE_RIDER.to_string(),
            user_id: String::new(),
        }
    }
}

impl Default for AppSettingsRequest {
    fn default() -> Self {
        Self::new()
    }
}

impl Authenticated for AppSettingsRequest {
    fn set_auth(&mut self, token: &str, user_id: &str) {
        self.token = token.to_string();
        self.user_id = user_id.to_string();
    }
}

/// Response of `POST /getsettingdetailuser` — the server-side feature flags
/// of the app.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AppSettingsResponse {
    pub success: bool,
    #[serde(default)]
    pub user_sms: Option<bool>,
    #[serde(default)]
    pub contact_us_email: Option<String>,
    #[serde(default)]
    pub scheduled_request_pre_start_minute: Option<i64>,
    #[serde(default)]
    pub ios_user_app_version_code: Option<String>,
    #[serde(default)]
    pub ios_user_app_version_message: Option<String>,
    #[serde(default)]
    pub ios_user_app_force_update: Option<bool>,
    #[serde(default)]
    pub ios_user_app_google_key: Option<String>,
    #[serde(default)]
    pub user_miles_on_registration: Option<i64>,
    #[serde(default)]
    pub is_user_miles_on_registration: Option<bool>,
    #[serde(default)]
    pub max_miles_per_trip: Option<i64>,
    #[serde(default)]
    pub point_value: Option<i64>,
    #[serde(default)]
    pub is_points: Option<bool>,
    #[serde(default)]
    pub trips_to_unlock_miles: Option<i64>,
    #[serde(default)]
    pub trips_to_unlock_shake_miles: Option<i64>,
    #[serde(default)]
    pub maps_use_from: Option<i64>,
    #[serde(default)]
    pub mobile_card_from: Option<i64>,
    #[serde(default)]
    pub autocomplete_map_from: Option<i64>,
    #[serde(default)]
    pub stop_other_services: Option<bool>,
    #[serde(default)]
    pub hide_other_services: Option<bool>,
    #[serde(default)]
    pub is_emergency: Option<bool>,
    #[serde(default)]
    pub is_lottery: Option<bool>,
    #[serde(default)]
    pub referral_bonus_to_user: Option<i64>,
    #[serde(default)]
    pub autocomplete_switch_to_google: Option<bool>,
    #[serde(default)]
    pub location_save_allowed: Option<bool>,
    #[serde(default)]
    pub user_schedule_trip: Option<bool>,
    #[serde(default)]
    pub allow_cash_out: Option<bool>,
    #[serde(default)]
    pub user_bundle_conversion: Option<bool>,
    #[serde(default)]
    pub user_transfer_miles: Option<bool>,
    #[serde(default)]
    pub user_transfer_miles_to_driver: Option<bool>,
    #[serde(default)]
    pub user_promotion_by_rank: Option<bool>,
    #[serde(default)]
    pub use_in_app_call: Option<bool>,
    #[serde(default)]
    pub user_emergency_help: Option<bool>,
    #[serde(default)]
    pub app_menus: Vec<String>,
    #[serde(default)]
    pub in_app_call_duration: Option<i64>,
    #[serde(default)]
    pub in_app_update: Option<bool>,
    #[serde(default)]
    pub ebirr_options: Vec<Value>,
    #[serde(default)]
    pub promotion_trips: Option<i64>,
    #[serde(default)]
    pub promotion_type: Option<i64>,
    #[serde(default)]
    pub user_confirm_order: Option<bool>,
    #[serde(default)]
    pub save_transsion_events: Option<bool>,
    #[serde(default)]
    pub provider_timeout: Option<i64>,
    #[serde(default)]
    pub is_car_rating: Option<bool>,
    #[serde(default)]
    pub allow_user_pickup_changing: Option<bool>,
    #[serde(default)]
    pub user_use_navigation_mode: Option<bool>,
    #[serde(default)]
    pub user_favourite_location: Option<bool>,
    #[serde(default)]
    pub appsflyer_sdk_key: Option<String>,
    #[serde(default)]
    pub provider_location_grpc_update_time: Option<i64>,
    #[serde(default)]
    pub use_grpc: Option<bool>,
    #[serde(default)]
    pub is_seen_notice: Option<bool>,
    #[serde(default)]
    pub is_faraspay_enabled: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ── delivery types (`/get_delivery_types`) ───────────────────────────────────

/// Body of `POST /get_delivery_types`.
#[derive(Debug, Clone, Serialize)]
pub struct DeliveryTypesRequest {
    pub cityname: String,
}

impl DeliveryTypesRequest {
    pub fn new(cityname: impl Into<String>) -> Self {
        Self {
            cityname: cityname.into(),
        }
    }
}

/// Response of `POST /get_delivery_types`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DeliveryTypesResponse {
    pub success: bool,
    #[serde(default)]
    pub type_data: Vec<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ── gif ads (`/get_all_gif_ads`) ─────────────────────────────────────────────

/// Response of `GET /get_all_gif_ads`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GifAdsResponse {
    pub success: bool,
    #[serde(default)]
    pub gifs: Vec<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn flag_reads_bool_and_int() {
        let b: Flag = serde_json::from_value(json!(true)).unwrap();
        assert!(b.as_bool());
        let i: Flag = serde_json::from_value(json!(1)).unwrap();
        assert!(i.as_bool());
        let z: Flag = serde_json::from_value(json!(0)).unwrap();
        assert!(!z.as_bool());
    }

    #[test]
    fn geo_point_round_trips_as_array() {
        let p = GeoPoint::new(-6.778, 39.223);
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(text, "[-6.778,39.223]");
        let back: GeoPoint = serde_json::from_str(&text).unwrap();
        assert_eq!(back, p);
    }

    #[test]
    fn de_f64_accepts_numbers_and_strings() {
        #[derive(Deserialize)]
        struct W {
            #[serde(default, deserialize_with = "de_f64")]
            v: Option<f64>,
        }
        assert_eq!(
            serde_json::from_value::<W>(json!({"v": 1.5})).unwrap().v,
            Some(1.5)
        );
        assert_eq!(
            serde_json::from_value::<W>(json!({"v": "1.64"})).unwrap().v,
            Some(1.64)
        );
        assert_eq!(
            serde_json::from_value::<W>(json!({"v": null})).unwrap().v,
            None
        );
        assert_eq!(
            serde_json::from_value::<W>(json!({"v": ""})).unwrap().v,
            None
        );
        assert_eq!(serde_json::from_value::<W>(json!({})).unwrap().v, None);
    }

    #[test]
    fn login_response_builds_full_name() {
        let r: LoginResponse = serde_json::from_value(json!({
            "success": true, "first_name": "Aye", "middle_name": "", "last_name": "B"
        }))
        .unwrap();
        assert_eq!(r.full_name().as_deref(), Some("Aye B"));
    }

    #[test]
    fn trip_status_detects_no_active_trip() {
        let r: TripStatusResponse =
            serde_json::from_value(json!({"success": false, "error_code": "453"})).unwrap();
        assert!(r.no_active_trip());
    }
}
