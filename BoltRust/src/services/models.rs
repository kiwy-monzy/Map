//! Full serde schema for every Bolt response body captured in the
//! Quantumult X export (`C:\Users\PC\Documents\MEGA\QUANT EXPORT\0boltsvc.net`).
//!
//! Bodies were captured with `Content-Encoding: br` + `Transfer-Encoding: chunked`;
//! the structs below match the *decoded* JSON.
//!
//! Convention used throughout:
//! * `Option<_>` + `#[serde(default)]` – the API drops fields freely between versions.
//! * `#[serde(flatten)] extra` – open ended objects (UI trees, experiment flags) are kept
//!   verbatim as a `Map` so nothing in a capture is silently lost.
//!
//! No function in this module performs network I/O – it is schema only.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;

use super::map::RoutesMap;

/// Uniform envelope: `{ "code": 0, "message": "OK", "data": … }`.
///
/// The explicit `bound` keeps `#[serde(default)]` from forcing a `T: Default`
/// requirement on the payload type – `Option<T>` already defaults to `None`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
pub struct ApiResponse<T> {
    pub code: i64,
    pub message: String,
    #[serde(default)]
    pub data: Option<T>,
}

impl<T> ApiResponse<T> {
    pub fn is_ok(&self) -> bool {
        self.code == 0 && self.message.eq_ignore_ascii_case("OK")
    }
}

pub type Envelope<T> = ApiResponse<T>;

// ===========================================================================
// Shared value objects
// ===========================================================================

/// Bolt image / asset reference: `{ "type": "image", "url": …, "url_variant": … }`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImageRef {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub url_variant: Option<HashMap<String, String>>,
    #[serde(default)]
    pub size: Option<ImageSize>,
    #[serde(default)]
    pub tinting_enabled: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImageSize {
    #[serde(default)]
    pub width: Option<i64>,
    #[serde(default)]
    pub height: Option<i64>,
}

/// A labelled money string, e.g. `{ "name": "Fare", "value": "9500 Tsh", "children": [...] }`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DetailItem {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub children: Vec<DetailItem>,
}

/// `{ "type": "default", "id": "cash" }`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PaymentMethod {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub title_html: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub icon_url: Option<String>,
}

/// `{ "city_id": 343, "order_id": 1667038038, "order_system": "taxi" }`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OrderHandle {
    #[serde(default)]
    pub order_system: Option<String>,
    #[serde(default)]
    pub city_id: Option<i64>,
    #[serde(default)]
    pub order_id: Option<i64>,
}

/// `{ "icon_url": … }` – Bolt returns this shape for category / ride-type icons.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IconUrl {
    #[serde(default)]
    pub icon_url: Option<String>,
}

/// `{ "lat": …, "lng": … }` (+ optional address metadata when present).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GeoStop {
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub id: Option<String>,
    #[serde(default)]
    pub lat: f64,
    #[serde(default)]
    pub lng: f64,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub full_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub place_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub is_confirmed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub visited: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub is_precise: Option<bool>,
}

/// Viewport used by `mobility/search/poll`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Viewport {
    pub south_west: GeoStop,
    pub north_east: GeoStop,
}

// ===========================================================================
// Verification flow  (start/v2, confirm/v3, appState/get/v1)
// ===========================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VerificationChannel {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub priority: Option<i64>,
    #[serde(default)]
    pub title_html: Option<String>,
    #[serde(default)]
    pub subtitle_html: Option<String>,
    #[serde(default)]
    pub countries: Vec<String>,
    #[serde(default)]
    pub force_show: Option<bool>,
    #[serde(default)]
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PhoneVerificationConfig {
    #[serde(default)]
    pub channels: Vec<VerificationChannel>,
    #[serde(default)]
    pub selected_channel_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Targeting {
    #[serde(default)]
    pub parameters: Map<String, Value>,
}

/// `data` of `/profile/verification/start/v2`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VerificationStartData {
    #[serde(default)]
    pub phone_verification_config: Option<PhoneVerificationConfig>,
    #[serde(default)]
    pub targeting: Option<Targeting>,
    #[serde(default)]
    pub login_state: Option<LoginState>,
    #[serde(default)]
    pub normalised_phone_number: Option<String>,
    #[serde(default)]
    pub nonce: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Rider identity block shared by appState and confirm/v3.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuthIdentity {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub phone: Option<String>,
    #[serde(default)]
    pub auth_username: Option<String>,
    #[serde(default)]
    pub auth_token: Option<String>,
    #[serde(default)]
    pub first_name: Option<String>,
    #[serde(default)]
    pub last_name: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub birthday: Option<String>,
    #[serde(default)]
    pub allow_sending_news: Option<i64>,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub home_city_id: Option<i64>,
    #[serde(default)]
    pub allowed_events: Map<String, Value>,
    #[serde(default)]
    pub rider_rating_formatted: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LoginState {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub auth: Option<AuthIdentity>,
    #[serde(default)]
    pub resend_confirmation_interval_ms: Option<i64>,
    #[serde(default)]
    pub verification_channel: Option<String>,
    #[serde(default)]
    pub initial_authentication_method: Option<String>,
}

/// `data` of `/profile/verification/confirm/v3`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VerificationConfirmData {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub auth: Option<AuthIdentity>,
    #[serde(default)]
    pub login_state: Option<LoginState>,
    #[serde(default)]
    pub contact_configurations: Vec<Value>,
    #[serde(default)]
    pub location_config: Option<LocationConfig>,
    #[serde(default)]
    pub home_screen_content: Option<HomeScreenContent>,
    #[serde(default)]
    pub targeting: Option<Targeting>,
    #[serde(default)]
    pub phone_verification_config: Option<PhoneVerificationConfig>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ===========================================================================
// appState/get/v1  (AUTH BOLT / REGISTER UUID)
// ===========================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppVersionInfo {
    #[serde(default)]
    pub app_version_state: Option<String>,
    #[serde(default)]
    pub user_configuration: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppInfo {
    #[serde(default)]
    pub version: Option<AppVersionInfo>,
    #[serde(default)]
    pub launch_mode: Option<HashMap<String, String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MqttConfig {
    pub url: String,
    #[serde(default)]
    pub keep_alive: Option<i64>,
    #[serde(default)]
    pub rider_mqtt_enabled: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Webview {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub headers: Map<String, Value>,
    #[serde(default)]
    pub include_auth_header: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RideHailingService {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub finished_ride_count: Option<i64>,
    #[serde(default)]
    pub mqtt: Option<MqttConfig>,
    #[serde(default)]
    pub cross_domain_navigation: Option<Map<String, Value>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AvailableServices {
    #[serde(default)]
    pub business_portal: Option<Map<String, Value>>,
    #[serde(default)]
    pub customer_support: Option<HashMap<String, Webview>>,
    #[serde(default)]
    pub ride_hailing: Option<RideHailingService>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LocationConfig {
    #[serde(default)]
    pub available_services: Option<AvailableServices>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl LocationConfig {
    /// MQTT broker URL for the live order channel, if configured.
    pub fn mqtt_url(&self) -> Option<&str> {
        self.available_services
            .as_ref()?
            .ride_hailing
            .as_ref()?
            .mqtt
            .as_ref()
            .map(|m| m.url.as_str())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScheduledRidesConfig {
    #[serde(default)]
    pub pickup_interval_min: Option<i64>,
    #[serde(default)]
    pub pickup_step_min: Option<i64>,
    #[serde(default)]
    pub terms_url: Option<String>,
    #[serde(default)]
    pub disclaimer_html: Option<String>,
    #[serde(default)]
    pub ride_info: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClientConfig {
    #[serde(default)]
    pub destination: Option<HashMap<String, i64>>,
    #[serde(default)]
    pub is_referral_campaign_available: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Home screen is a deep, versioned UI tree – captured verbatim.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HomeScreenContent {
    #[serde(default)]
    pub update_timestamp_ms: Option<i64>,
    #[serde(default)]
    pub location_refresh_distance_meters: Option<i64>,
    #[serde(default)]
    pub sections_content: Vec<Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AboutLink {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub icon: Option<ImageRef>,
}

/// `data` of `/mobility/appState/get/v1`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppStateData {
    #[serde(default)]
    pub app: Option<AppInfo>,
    #[serde(default)]
    pub login_state: Option<LoginState>,
    #[serde(default)]
    pub location_config: Option<LocationConfig>,
    #[serde(default)]
    pub config: Option<ClientConfig>,
    #[serde(default)]
    pub scheduled_rides: Option<ScheduledRidesConfig>,
    #[serde(default)]
    pub tz_name: Option<String>,
    #[serde(default)]
    pub location_refresh_distance_meters: Option<i64>,
    #[serde(default)]
    pub about_us: Vec<AboutLink>,
    #[serde(default)]
    pub home_screen_content: Option<HomeScreenContent>,
    #[serde(default)]
    pub contact_configurations: Vec<Value>,
    #[serde(default)]
    pub targeting: Option<Targeting>,
    #[serde(default)]
    pub phone_verification_config: Option<PhoneVerificationConfig>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl AppStateData {
    /// `auth_username` (`uid_<id>`) used for the `Authorization: Basic` header.
    pub fn auth_username(&self) -> Option<&str> {
        self.login_state
            .as_ref()?
            .auth
            .as_ref()?
            .auth_username
            .as_deref()
    }

    pub fn is_logged_in(&self) -> bool {
        self.login_state
            .as_ref()
            .and_then(|l| l.kind.as_deref())
            == Some("complete")
    }
}

// ===========================================================================
// Geocoding / suggestions
// ===========================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AddressComponents {
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub country_code: Option<String>,
    #[serde(default)]
    pub country_subdivision: Option<String>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub street_name: Option<String>,
    #[serde(default)]
    pub street_number: Option<String>,
}

/// `data` of `/rides/search/reverseGeocode`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReverseGeocodeData {
    #[serde(default)]
    pub place_id: Option<String>,
    #[serde(default)]
    pub address_lat: Option<f64>,
    #[serde(default)]
    pub address_lng: Option<f64>,
    #[serde(default)]
    pub country_code: Option<String>,
    #[serde(default)]
    pub country_name: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub geo_token: Option<String>,
    #[serde(default)]
    pub optimisation: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub full_address: Option<String>,
    #[serde(default)]
    pub address_extra: Option<String>,
    #[serde(default)]
    pub address_components: Option<AddressComponents>,
    #[serde(default)]
    pub address_details_level: Option<String>,
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `data` of `/rides/search/reverseGeocodeAndSnap`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReverseGeocodeAndSnapData {
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lng: Option<f64>,
    #[serde(default)]
    pub place_id: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub full_address: Option<String>,
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One autocomplete hit – identical for pickup and drop-off suggestions.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Suggestion {
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub analytics_type: Option<String>,
    #[serde(default)]
    pub address_name: Option<String>,
    #[serde(default)]
    pub address_extra: Option<String>,
    #[serde(default)]
    pub address_details_level: Option<String>,
    #[serde(default)]
    pub full_address: Option<String>,
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lng: Option<f64>,
    #[serde(default)]
    pub place_id: Option<String>,
    #[serde(default)]
    pub image_identifier: Option<String>,
    #[serde(default)]
    pub place_type: Option<String>,
    #[serde(default)]
    pub image: Option<ImageRef>,
}

/// `data` of `getPickupSuggestions` / `getDropoffSuggestions`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SuggestionsData {
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub provider_image_url: Option<String>,
    #[serde(default)]
    pub can_skip_destination: Option<bool>,
    #[serde(default)]
    pub show_external_search: Option<bool>,
    #[serde(default)]
    pub settings: Option<Map<String, Value>>,
    #[serde(default)]
    pub suggestions: Vec<Suggestion>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `data` of `node.bolt.eu/user/user/findExternalSourceAddressDetails`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExternalSourceAddressData {
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub place_id: Option<String>,
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lng: Option<f64>,
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ===========================================================================
// getPickupData (node.bolt.eu/gateway/v1/getPickupData)
// ===========================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TooltipInfo {
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub info_provider: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PickupSpot {
    #[serde(default)]
    pub rank: Option<i64>,
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lng: Option<f64>,
    #[serde(default)]
    pub snap_distance: Option<f64>,
    #[serde(default)]
    pub snap_distance_gps: Option<f64>,
    #[serde(default)]
    pub snap_distance_repeated: Option<f64>,
    #[serde(default)]
    pub auto_snap: Option<bool>,
    #[serde(default)]
    pub smart_pickup_type: Option<String>,
    #[serde(default)]
    pub place_id: Option<String>,
    #[serde(default)]
    pub tooltip_info: Option<TooltipInfo>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PrefetchOrderData {
    #[serde(default)]
    pub price_lock_hash: Option<String>,
    #[serde(default)]
    pub search_token: Option<String>,
    #[serde(default)]
    pub server_url: Option<String>,
    #[serde(default)]
    pub show_surge_confirmation: Option<bool>,
    #[serde(default)]
    pub search_category_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UiPin {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub subtitle: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PrefetchUiData {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub title_html: Option<String>,
    #[serde(default)]
    pub description_html: Option<String>,
    #[serde(default)]
    pub price_html: Option<String>,
    #[serde(default)]
    pub is_valid_point: Option<bool>,
    #[serde(default)]
    pub pin: Option<UiPin>,
    #[serde(default)]
    pub action_button: Option<HashMap<String, String>>,
}

/// `data` of `/gateway/v1/getPickupData`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PickupDataData {
    #[serde(default)]
    pub address: Option<ReverseGeocodeData>,
    #[serde(default)]
    pub areas: Vec<Value>,
    #[serde(default)]
    pub locations: Vec<PickupSpot>,
    #[serde(default)]
    pub settings: Option<HashMap<String, i64>>,
    #[serde(default)]
    pub order_data: Option<PrefetchOrderData>,
    #[serde(default)]
    pub ui_data: Option<PrefetchUiData>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ===========================================================================
// getRideOptions  – categories, prices and the polyline route
// ===========================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CategoryAction {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub can_create_order: Option<bool>,
    #[serde(default)]
    pub show_surge_confirmation: Option<bool>,
    #[serde(default)]
    pub confirmation_ui: Option<Map<String, Value>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CategoryDetails {
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub disclaimer: Option<String>,
    #[serde(default)]
    pub disclaimer_html: Option<String>,
    #[serde(default)]
    pub items: Vec<DetailItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CategoryPrice {
    #[serde(default)]
    pub first_line_html: Option<String>,
    #[serde(default)]
    pub second_line_html: Option<String>,
    #[serde(default)]
    pub lock_hash: Option<String>,
    #[serde(default)]
    pub promo_str: Option<String>,
    #[serde(default)]
    pub promo_applied_str: Option<String>,
    #[serde(default)]
    pub actual_str: Option<String>,
    #[serde(default)]
    pub campaign_code: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EtaInfo {
    #[serde(default)]
    pub pickup_eta_str: Option<String>,
    #[serde(default)]
    pub destination_eta_html: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SecondaryInfo {
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub severity: Option<String>,
    #[serde(default)]
    pub visibility: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TitleAction {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub deep_link: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Badge {
    #[serde(default)]
    pub text_html: Option<String>,
    #[serde(default)]
    pub background_color: Option<String>,
}

/// One selectable category (Boda, Bolt, XL, Bajaji, Bolt Send …).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RideCategory {
    #[serde(default)]
    pub action: Option<CategoryAction>,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub title_html: Option<String>,
    #[serde(default)]
    pub details: Option<CategoryDetails>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub route_id: Option<String>,
    #[serde(default)]
    pub eta_info: Option<EtaInfo>,
    #[serde(default)]
    pub price: Option<CategoryPrice>,
    #[serde(default)]
    pub secondary_info: Vec<SecondaryInfo>,
    #[serde(default)]
    pub is_available: Option<bool>,
    #[serde(default)]
    pub badge: Option<Badge>,
    #[serde(default)]
    pub not_available_message: Option<Map<String, Value>>,
    #[serde(default)]
    pub sticky_banner: Option<Map<String, Value>>,
    #[serde(default)]
    pub primary_button: Option<TitleAction>,
    #[serde(default)]
    pub confirmation_ui: Option<Map<String, Value>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScheduledRidesTerms {
    #[serde(default)]
    pub pickup_interval_min: Option<i64>,
    #[serde(default)]
    pub pickup_step_min: Option<i64>,
    #[serde(default)]
    pub allowed_period: Option<HashMap<String, i64>>,
    #[serde(default)]
    pub terms_url: Option<String>,
    #[serde(default)]
    pub disclaimer_html: Option<String>,
    #[serde(default)]
    pub ride_info: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `data.ride_options.<order_system>`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RideOptionsGroup {
    #[serde(default)]
    pub server_url: Option<String>,
    #[serde(default)]
    pub search_token: Option<String>,
    #[serde(default)]
    pub categories: HashMap<String, RideCategory>,
    #[serde(default)]
    pub scheduled_rides: Option<ScheduledRidesTerms>,
    #[serde(default)]
    pub default_category_id: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RideOptionsGroups {
    #[serde(default)]
    pub taxi: Option<RideOptionsGroup>,
    #[serde(default)]
    pub rent: Option<RideOptionsGroup>,
    #[serde(default)]
    pub carsharing: Option<RideOptionsGroup>,
    #[serde(default)]
    pub public_transport: Option<RideOptionsGroup>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CategoryListEntry {
    #[serde(default)]
    pub order_system: Option<String>,
    #[serde(default)]
    pub category_id: Option<String>,
}

/// `data` of `/rides/search/getRideOptions` – **contains `routes` (the polyline)**.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RideOptionsData {
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub city: Option<String>,
    #[serde(default)]
    pub tz_name: Option<String>,
    #[serde(default)]
    pub ride_options: Option<RideOptionsGroups>,
    #[serde(default)]
    pub routes: Option<RoutesMap>,
    #[serde(default)]
    pub categories_list: Vec<CategoryListEntry>,
    #[serde(default)]
    pub poll_interval_sec: Option<i64>,
    #[serde(default)]
    pub selected_payment_method: Option<PaymentMethod>,
    #[serde(default)]
    pub targeting: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl RideOptionsData {
    /// Decoded route for the default taxi route id (`"0"`).
    pub fn route(&self) -> Option<super::map::Route> {
        self.routes.as_ref()?.default_taxi_route()
    }

    /// Categories keyed by numeric category id (`"231"` = Bolt, `"278"` = Boda …).
    pub fn taxi_categories(&self) -> HashMap<String, RideCategory> {
        self.ride_options
            .as_ref()
            .and_then(|g| g.taxi.as_ref())
            .map(|t| t.categories.clone())
            .unwrap_or_default()
    }
}

// ===========================================================================
// mobility/search/poll  – nearby vehicles
// ===========================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApiVehicle {
    pub id: String,
    pub lat: f64,
    pub lng: f64,
    pub bearing: f64,
    pub icon_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VehicleGroups {
    #[serde(default)]
    pub taxi: Option<HashMap<String, Vec<ApiVehicle>>>,
    #[serde(default)]
    pub rent: Option<HashMap<String, Vec<ApiVehicle>>>,
    #[serde(default)]
    pub carsharing: Option<HashMap<String, Vec<ApiVehicle>>>,
    #[serde(default)]
    pub public_transport: Option<HashMap<String, Vec<ApiVehicle>>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CategoryMeta {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub group: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VehiclesData {
    #[serde(default)]
    pub vehicles: Option<VehicleGroups>,
    #[serde(default)]
    pub icons: Option<HashMap<String, HashMap<String, IconUrl>>>,
    #[serde(default)]
    pub initial_display_categories: Option<HashMap<String, Vec<String>>>,
    #[serde(default)]
    pub category_details: Option<HashMap<String, HashMap<String, CategoryMeta>>>,
    #[serde(default)]
    pub active_orders: Option<HashMap<String, Vec<Value>>>,
    #[serde(default)]
    pub invalidation_key: Option<Map<String, Value>>,
    #[serde(default)]
    pub poll_interval_sec: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl VehiclesData {
    /// Flat list of every taxi vehicle in the response.
    pub fn all_taxi_vehicles(&self) -> Vec<ApiVehicle> {
        self.vehicles
            .as_ref()
            .and_then(|v| v.taxi.as_ref())
            .map(|m| m.values().flatten().cloned().collect())
            .unwrap_or_default()
    }
}

// ===========================================================================
// createRide / polling / active order
// ===========================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MapPin {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub accessibility_label: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UiTextBlock {
    #[serde(default)]
    pub text_html: Option<String>,
    #[serde(default)]
    pub text_shortened_html: Option<String>,
    #[serde(default)]
    pub tag_html: Option<String>,
}

/// The bottom-sheet header for the live order (`"Looking for a driver…"`, `"Arriving in 2 mins"`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActiveOrderUi {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub subtitle: Option<UiTextBlock>,
    #[serde(default)]
    pub map_pin: Option<MapPin>,
    #[serde(default)]
    pub progress_bar: Option<String>,
    #[serde(default)]
    pub driver_avatar: Option<ImageRef>,
    #[serde(default)]
    pub driver_name: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `data` of `/client/v1/createRide/`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateRideData {
    #[serde(default)]
    pub order_handle: Option<OrderHandle>,
    #[serde(default)]
    pub show_order_accepted_confirmation: Option<bool>,
    #[serde(default)]
    pub active_order_ui: Option<ActiveOrderUi>,
    #[serde(default)]
    pub progress_bar: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `data` of `africa-company.taxify.eu/polling/v1/rider/`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[allow(non_snake_case)]
pub struct PollingData {
    #[serde(default)]
    pub order_handle: Option<OrderHandle>,
    #[serde(default)]
    pub order_version: Option<i64>,
    #[serde(default)]
    pub toLat: Option<f64>,
    #[serde(default)]
    pub toLng: Option<f64>,
    #[serde(default)]
    pub retry_time: Option<i64>,
    #[serde(default)]
    pub seconds_till_arrive_to_client: Option<i64>,
    #[serde(default)]
    pub seconds_till_arrive_to_destination: Option<i64>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub time_to_client: Option<i64>,
    #[serde(default)]
    pub lat: Option<f64>,
    #[serde(default)]
    pub lng: Option<f64>,
    #[serde(default)]
    pub bearing: Option<f64>,
    #[serde(default)]
    pub driver_queue: Vec<Value>,
    #[serde(default)]
    pub map_markers: Vec<Value>,
    #[serde(default)]
    pub active_order_ui: Option<ActiveOrderUi>,
    #[serde(default)]
    pub route: Vec<super::map::PollRouteSegment>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl PollingData {
    /// Decoded driver→pickup polyline for the first route segment.
    pub fn driver_route(&self) -> Option<Vec<super::map::GeoPoint>> {
        self.route.first().map(|r| r.decode())
    }
}

// ===========================================================================
// rides/order/getActive
// ===========================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CarDetails {
    #[serde(default)]
    pub car_reg_number: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub car_color: Option<String>,
    #[serde(default)]
    pub car_color_name: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DriverSummary {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub rating: Option<f64>,
    #[serde(default)]
    pub avatar: Option<ImageRef>,
    #[serde(default)]
    pub accessory_image: Option<ImageRef>,
    #[serde(default)]
    pub car_details: Option<CarDetails>,
    #[serde(default)]
    pub driver_details: Vec<Value>,
    #[serde(default)]
    pub rides_count_html: Option<String>,
    #[serde(default)]
    pub banners: Vec<Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RateWithSurge {
    #[serde(default)]
    pub start_rate_str: Option<String>,
    #[serde(default)]
    pub distance_rate_str: Option<String>,
    #[serde(default)]
    pub wait_rate_str: Option<String>,
    #[serde(default)]
    pub paid_wait_rate_str: Option<String>,
    #[serde(default)]
    pub min_price_str: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PaymentItem {
    #[serde(default)]
    pub title_html: Option<String>,
    #[serde(default)]
    pub price_html: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PaymentData {
    #[serde(default)]
    pub subtitle_html: Option<String>,
    #[serde(default)]
    pub payment_items: Vec<PaymentItem>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OrderConfigs {
    #[serde(default)]
    pub ride_in_progress_cancellation: Option<HashMap<String, bool>>,
    #[serde(default)]
    pub share_location_with_driver: Option<HashMap<String, bool>>,
    #[serde(default)]
    pub add_stop_enabled: Option<bool>,
    #[serde(default)]
    pub can_change_pickup_location: Option<bool>,
    #[serde(default)]
    pub can_create_live_activity: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `data` of `/rides/order/getActive` – the richest payload in the capture set.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OrderDetailsData {
    #[serde(default)]
    pub order_handle: Option<OrderHandle>,
    #[serde(default)]
    pub created_by: Option<String>,
    #[serde(default)]
    pub version: Option<i64>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub wait_for_confirmation_timeout: Option<i64>,
    #[serde(default)]
    pub seconds_till_arrive_to_client: Option<i64>,
    #[serde(default)]
    pub seconds_till_arrive_to_destination: Option<i64>,
    #[serde(default)]
    pub seconds_from_confirmation: Option<i64>,
    #[serde(default)]
    pub pickup_stop: Option<GeoStop>,
    #[serde(default)]
    pub destination_stops: Vec<GeoStop>,
    #[serde(default)]
    pub destinations_hash: Option<String>,
    #[serde(default)]
    pub distance: Option<i64>,
    #[serde(default)]
    pub payment_method_type: Option<String>,
    #[serde(default)]
    pub payment_method_id: Option<String>,
    #[serde(default)]
    pub retry_time: Option<i64>,
    #[serde(default)]
    pub user_note: Option<String>,
    #[serde(default)]
    pub driver: Option<Value>,
    #[serde(default)]
    pub driver_details: Vec<Value>,
    #[serde(default)]
    pub driver_summary: Option<DriverSummary>,
    #[serde(default)]
    pub rate_with_surge: Option<RateWithSurge>,
    #[serde(default)]
    pub category_id: Option<i64>,
    #[serde(default)]
    pub is_panic_button_enabled: Option<bool>,
    #[serde(default)]
    pub emergency_phone_number: Option<String>,
    #[serde(default)]
    pub upfront_price_str: Option<String>,
    #[serde(default)]
    pub promotion_upfront_price_str: Option<String>,
    #[serde(default)]
    pub price_prediction_str: Option<String>,
    #[serde(default)]
    pub promotion_price_prediction_str: Option<String>,
    #[serde(default)]
    pub pricing_changes_reason: Option<String>,
    #[serde(default)]
    pub paid_wait_time_free_seconds: Option<i64>,
    #[serde(default)]
    pub paid_wait_time_rate_str: Option<String>,
    #[serde(default)]
    pub show_order_accepted_confirmation: Option<bool>,
    #[serde(default)]
    pub car_icon_url: Option<String>,
    #[serde(default)]
    pub safety_toolkit: Option<Map<String, Value>>,
    #[serde(default)]
    pub configs: Option<OrderConfigs>,
    #[serde(default)]
    pub payment_data: Option<PaymentData>,
    #[serde(default)]
    pub active_order_ui: Option<ActiveOrderUi>,
    #[serde(default)]
    pub bottom_sheet_sticky_view: Option<Map<String, Value>>,
    #[serde(default)]
    pub bottom_menu: Vec<Value>,
    #[serde(default)]
    pub contact_options: Vec<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl OrderDetailsData {
    pub fn is_active(&self) -> bool {
        self.state
            .as_deref()
            .is_some_and(|s| !matches!(s, "cancelled" | "finished" | "canceled"))
    }

    /// `distance` in the payload is metres.
    pub fn distance_m(&self) -> Option<f64> {
        self.distance.map(|d| d as f64)
    }
}

/// Reason body posted to `/rides/order/addCancellationReason`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CancelReasonBody {
    pub reason: CancelReason,
    pub order_handle: OrderHandle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CancelReason {
    #[serde(rename = "type")]
    pub kind: String,
}

// ===========================================================================
// history / chat / modals / campaigns
// ===========================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrailingButton {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub ui_type: Option<String>,
    #[serde(default)]
    pub action_deeplink: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HistoryContent {
    #[serde(default)]
    pub ride_type: Option<String>,
    #[serde(default)]
    pub order_handle: Option<OrderHandle>,
    #[serde(default)]
    pub primary_title_html: Option<String>,
    #[serde(default)]
    pub primary_subtitle_html: Option<String>,
    #[serde(default)]
    pub primary_description_html: Option<String>,
    #[serde(default)]
    pub secondary_title_html: Option<String>,
    #[serde(default)]
    pub secondary_subtitle_html: Option<String>,
    #[serde(default)]
    pub trailing_button: Option<TrailingButton>,
    #[serde(default)]
    pub title_html: Option<String>,
    #[serde(default)]
    pub text_html: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HistoryItem {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub content: Option<HistoryContent>,
}

/// `data` of `/mobility/history/list`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HistoryData {
    #[serde(default)]
    pub ride_types: Option<HashMap<String, IconUrl>>,
    #[serde(default)]
    pub items: Vec<HistoryItem>,
}

impl HistoryData {
    /// Section headers + rides, in display order (skip banners).
    pub fn rides(&self) -> impl Iterator<Item = &HistoryContent> {
        self.items
            .iter()
            .filter_map(|i| i.content.as_ref())
            .filter(|c| c.order_handle.is_some())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChatFeatures {
    #[serde(default)]
    pub message_length_limit: Option<i64>,
    #[serde(default)]
    pub typing_indicator: Option<Map<String, Value>>,
    #[serde(default)]
    pub photo_sharing: Option<Map<String, Value>>,
    #[serde(default)]
    pub auto_translations: Option<Map<String, Value>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActiveChat {
    #[serde(default)]
    pub chat_id: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub thumbnail_url: Option<String>,
    #[serde(default)]
    pub order_handle: Option<OrderHandle>,
    #[serde(default)]
    pub start_date: Option<i64>,
    #[serde(default)]
    pub chat_status: Option<String>,
    #[serde(default)]
    pub features: Option<ChatFeatures>,
    #[serde(default)]
    pub is_blocked: Option<bool>,
}

/// `data` of `/comms/chat/getActive`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActiveChatsData {
    #[serde(default)]
    pub active_chats: Vec<ActiveChat>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModalEntry {
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub modal_id: Option<i64>,
    #[serde(default)]
    pub modal_poll_entry_id: Option<i64>,
    #[serde(default)]
    pub modal_poll_campaign_id: Option<i64>,
    #[serde(default)]
    pub params: Option<Map<String, Value>>,
    #[serde(default)]
    pub metadata: Option<Map<String, Value>>,
}

/// `data` of `/comms/modal/list`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModalsData {
    #[serde(default)]
    pub modal_count: Option<i64>,
    #[serde(default)]
    pub modals: Vec<ModalEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InfoPair {
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub value: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CouponDetails {
    #[serde(default)]
    pub image: Option<ImageRef>,
    #[serde(default)]
    pub info: Vec<InfoPair>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Coupon {
    #[serde(default)]
    pub icon: Option<ImageRef>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub details: Option<CouponDetails>,
    #[serde(default)]
    pub supported_services: Vec<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub status_description: Option<String>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub selection_messages: Option<HashMap<String, String>>,
    #[serde(default)]
    pub allowed_billing_profiles: Vec<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `data` of `/campaigns/code/list/v2`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CampaignData {
    #[serde(default)]
    pub codes: Vec<Coupon>,
    #[serde(default)]
    pub default_campaigns: Option<Map<String, Value>>,
    #[serde(default)]
    pub header_banners: Vec<Value>,
}

impl CampaignData {
    /// Codes whose `status == "active"`.
    pub fn active_codes(&self) -> Vec<&str> {
        self.codes
            .iter()
            .filter(|c| c.status.as_deref() == Some("active"))
            .filter_map(|c| c.code.as_deref())
            .collect()
    }
}

// ===========================================================================
// Request bodies (schema only – never sent by this module)
// ===========================================================================

/// Body of `POST /rides/search/getRideOptions`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RideOptionsRequest {
    pub campaign_code: HashMap<String, String>,
    pub payment_method: PaymentMethod,
    pub pickup_stop: PickupStopRequest,
    pub timezone: String,
    pub destination_stops: Vec<GeoStop>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PickupStopRequest {
    pub is_confirmed: bool,
    pub lat: f64,
    pub lng: f64,
}

/// Body of `POST /client/v1/createRide/`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CreateRideRequest {
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub category_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub payment_method_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub payment_method_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub campaign_code: Option<String>,
    #[serde(default)]
    pub destination_stops: Vec<GeoStop>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub pickup_stop: Option<GeoStop>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub price_accepted: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub price_lock_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub search_token: Option<String>,
}

/// Body of `POST /mobility/search/poll`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchPollRequest {
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub payment_method: Option<PaymentMethod>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub viewport: Option<Viewport>,
    #[serde(default)]
    pub destination_stops: Vec<GeoStop>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub pickup_stop: Option<GeoStop>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub stage: Option<String>,
}

/// Body of `POST /rides/order/getActive` / cancel / chat.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderHandleRequest {
    pub order_handle: OrderHandle,
}
