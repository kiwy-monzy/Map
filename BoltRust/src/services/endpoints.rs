//! Base URL / endpoint catalogue reverse-engineered from the Quantumult X export
//! in `C:\Users\PC\Documents\MEGA\QUANT EXPORT\0boltsvc.net`.
//!
//! Every entry below is taken verbatim from a captured `basic` (URL) + `request_headers`
//! pair, so the host, path, HTTP method and required auth are exact.

/// Main rider API (`user.live.boltsvc.net`) – Basic auth `uid_<user_id>:<device uuid>`.
pub const USER_LIVE: &str = "https://user.live.boltsvc.net";
/// Legacy / gateway API (`node.bolt.eu`) – used for pickup pre-fetch and external place lookup.
pub const NODE_GATEWAY: &str = "https://node.bolt.eu";
/// Ride execution API (`africa-company.taxify.eu`) – order creation + rider polling.
pub const AFRICA_COMPANY: &str = "https://africa-company.taxify.eu";
/// Telemetry sink.
pub const MIXPANEL: &str = "https://api.mixpanel.com";
/// Realtime channel.
pub const MQTT: &str = "wss://rider-mqtt-broker.ws.bolt.eu:443/mqtt/global";
/// Marketing / coin side-app.
pub const TAPCOINS: &str = "https://api.tapcoins.xyz";
/// Unrelated captures that live in the same export folder.
pub const HALOTEL_BSS: &str = "http://169.255.187.86:8090";
pub const MOODLE_UDSM: &str = "https://lms.udsm.ac.tz";

/// HTTP method used by an endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
}

impl Method {
    pub const fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
        }
    }
}

/// Whether the endpoint expects the `Authorization: Basic …` header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auth {
    /// No auth header at all.
    None,
    /// `Basic base64(uid_x:device_uuid)`.
    Basic,
    /// `Basic …` but the capture used a `$device:<uuid>` distinct id (registration flow).
    BasicDevice,
}

/// One captured endpoint.
#[derive(Debug, Clone, Copy)]
pub struct Endpoint {
    /// Human label from the export folder name.
    pub name: &'static str,
    pub method: Method,
    /// One of the base URL constants above.
    pub base: &'static str,
    /// Path only – query string is built by the caller.
    pub path: &'static str,
    pub auth: Auth,
    /// Short note about what the call returns / where it sits in the flow.
    pub note: &'static str,
}

impl Endpoint {
    /// Absolute URL without a query string.
    pub fn url(&self) -> String {
        format!("{}{}", self.base, self.path)
    }
}

/// Complete catalogue (34 Bolt endpoints captured).
pub const ENDPOINTS: &[Endpoint] = &[
    // ---------------------------------------------------------------- session / auth
    Endpoint {
        name: "AUTH BOLT",
        method: Method::Post,
        base: USER_LIVE,
        path: "/mobility/appState/get/v1",
        auth: Auth::Basic,
        note: "Bootstrap: login_state, location_config (MQTT url), home screen, targeting.",
    },
    Endpoint {
        name: "REGISTER UUID",
        method: Method::Post,
        base: USER_LIVE,
        path: "/mobility/appState/get/v1",
        auth: Auth::BasicDevice,
        note: "Same appState call but for a brand-new device (phone_uuid, nonce, passkey).",
    },
    Endpoint {
        name: "SEND PHONE CODE",
        method: Method::Post,
        base: USER_LIVE,
        path: "/profile/verification/start/v2",
        auth: Auth::BasicDevice,
        note: "Starts OTP. Body: type/password/timezone/phone_number/method/last_known_state.",
    },
    Endpoint {
        name: "SENDING CODE TO LOGIN",
        method: Method::Post,
        base: USER_LIVE,
        path: "/profile/verification/start/v2",
        auth: Auth::BasicDevice,
        note: "Same as SEND PHONE CODE, login variant.",
    },
    Endpoint {
        name: "VERIFY CODE",
        method: Method::Post,
        base: USER_LIVE,
        path: "/profile/verification/confirm/v3",
        auth: Auth::BasicDevice,
        note: "Confirms OTP -> auth_username / auth_token.",
    },
    Endpoint {
        name: "AUTH CODE BOLT MAIN",
        method: Method::Post,
        base: USER_LIVE,
        path: "/profile/verification/confirm/v3",
        auth: Auth::BasicDevice,
        note: "Confirm with a real code; returns full login_state + contact_configurations.",
    },
    Endpoint {
        name: "MAIN VERIFY BY PHONE CODE",
        method: Method::Post,
        base: USER_LIVE,
        path: "/profile/verification/confirm/v3",
        auth: Auth::BasicDevice,
        note: "Duplicate capture of the confirm call.",
    },
    // ---------------------------------------------------------------- device
    Endpoint {
        name: "DEVICE INFO",
        method: Method::Post,
        base: USER_LIVE,
        path: "/device/info/set",
        auth: Auth::Basic,
        note: "Posts the device fingerprint map (kernel, mac, locale, build …).",
    },
    Endpoint {
        name: "DEVICE TOKEN BOLT PUSH NOTIFY",
        method: Method::Post,
        base: USER_LIVE,
        path: "/comms/push/setToken",
        auth: Auth::Basic,
        note: "Body: { device_token }.",
    },
    // ---------------------------------------------------------------- map / search
    Endpoint {
        name: "STEP 0 GET LOCATION DATA",
        method: Method::Post,
        base: USER_LIVE,
        path: "/rides/search/reverseGeocode",
        auth: Auth::Basic,
        note: "Body: { lat, lng, reason } -> address + place_id.",
    },
    Endpoint {
        name: "REVECE GEOCODE",
        method: Method::Post,
        base: USER_LIVE,
        path: "/rides/search/reverseGeocode",
        auth: Auth::Basic,
        note: "Duplicate capture of reverseGeocode.",
    },
    Endpoint {
        name: "INITIAL LOCATION",
        method: Method::Post,
        base: USER_LIVE,
        path: "/rides/search/reverseGeocodeAndSnap",
        auth: Auth::Basic,
        note: "reverseGeocode + snap-to-road in one call.",
    },
    Endpoint {
        name: "GET PICKUP SUGGESTION",
        method: Method::Get,
        base: USER_LIVE,
        path: "/rides/search/getPickupSuggestions",
        auth: Auth::Basic,
        note: "Query: search_string, lat/lng, gps_*, external_search.",
    },
    Endpoint {
        name: "SEARCH DROP OFF",
        method: Method::Get,
        base: USER_LIVE,
        path: "/rides/search/getDropoffSuggestions",
        auth: Auth::Basic,
        note: "Query: search_string – returns google/internal suggestions.",
    },
    Endpoint {
        name: "BOLT RECOD DROP OFF",
        method: Method::Post,
        base: USER_LIVE,
        path: "/rides/search/recordDropoffEntered/v2",
        auth: Auth::Basic,
        note: "Analytics: which suggestion the user tapped.",
    },
    Endpoint {
        name: "SELECTED PLACE ID",
        method: Method::Get,
        base: NODE_GATEWAY,
        path: "/user/user/findExternalSourceAddressDetails",
        auth: Auth::Basic,
        note: "Query: place_id=google|…&source=google -> real coordinates.",
    },
    // ---------------------------------------------------------------- quote / booking (structs only – not exercised)
    Endpoint {
        name: "BOLT BEFORE CONFIMINF TEQUEST",
        method: Method::Post,
        base: NODE_GATEWAY,
        path: "/gateway/v1/getPickupData",
        auth: Auth::Basic,
        note: "Pre-confirm quote: pickup spots, search_token, price_lock_hash, ui_data.",
    },
    Endpoint {
        name: "SHOW LOCATION TO AND FROM DETAILS AND PRICE",
        method: Method::Post,
        base: USER_LIVE,
        path: "/rides/search/getRideOptions",
        auth: Auth::Basic,
        note: "Categories + prices + **routes (polyline)** for pickup/destination.",
    },
    Endpoint {
        name: "LOOKING FOR DRIVER",
        method: Method::Post,
        base: AFRICA_COMPANY,
        path: "/client/v1/createRide/",
        auth: Auth::Basic,
        note: "createRide – captures kept for schema only.",
    },
    Endpoint {
        name: "STEP 1 BOLT",
        method: Method::Post,
        base: AFRICA_COMPANY,
        path: "/client/v1/createRide/",
        auth: Auth::Basic,
        note: "Duplicate createRide capture.",
    },
    // ---------------------------------------------------------------- live order
    Endpoint {
        name: "BOLT DRIVERRS",
        method: Method::Post,
        base: USER_LIVE,
        path: "/mobility/search/poll",
        auth: Auth::Basic,
        note: "Nearby vehicles by category + icons + category_details.",
    },
    Endpoint {
        name: "REQUESTING RIDER",
        method: Method::Get,
        base: AFRICA_COMPANY,
        path: "/polling/v1/rider/",
        auth: Auth::Basic,
        note: "Long-poll: state, driver position, active_order_ui.",
    },
    Endpoint {
        name: "DRIVER TIME TO REACH",
        method: Method::Get,
        base: AFRICA_COMPANY,
        path: "/polling/v1/rider/",
        auth: Auth::Basic,
        note: "Poll while waiting_driver_confirmation.",
    },
    Endpoint {
        name: "REQUEST ACCEPTED",
        method: Method::Get,
        base: AFRICA_COMPANY,
        path: "/polling/v1/rider/",
        auth: Auth::Basic,
        note: "Poll after driver accepted – carries `route[].polyline`.",
    },
    Endpoint {
        name: "STEP 2 CHEKING ORDER STATUS AND ETA",
        method: Method::Get,
        base: AFRICA_COMPANY,
        path: "/polling/v1/rider/",
        auth: Auth::Basic,
        note: "Poll with ETA; same shape as REQUEST ACCEPTED.",
    },
    Endpoint {
        name: "STETP 2 Alternative",
        method: Method::Get,
        base: AFRICA_COMPANY,
        path: "/polling/v1/rider/",
        auth: Auth::Basic,
        note: "Duplicate of STEP 2.",
    },
    Endpoint {
        name: "STEP MAIN GET ORDER DETAILS",
        method: Method::Post,
        base: USER_LIVE,
        path: "/rides/order/getActive",
        auth: Auth::Basic,
        note: "Full active order: stops, driver, safety toolkit, bottom menu, contact options.",
    },
    Endpoint {
        name: "STEP 4 GET ACTIVE CHAT",
        method: Method::Get,
        base: USER_LIVE,
        path: "/comms/chat/getActive",
        auth: Auth::None,
        note: "Active chats for the order.",
    },
    Endpoint {
        name: "DRIVER FOUND",
        method: Method::Post,
        base: USER_LIVE,
        path: "/comms/modal/list",
        auth: Auth::Basic,
        note: "In-app modal/banner queue.",
    },
    Endpoint {
        name: "STEP 6 ORDER CANCLE",
        method: Method::Post,
        base: USER_LIVE,
        path: "/rides/order/addCancellationReason",
        auth: Auth::Basic,
        note: "Cancel reason – capture returned an empty body.",
    },
    // ---------------------------------------------------------------- misc
    Endpoint {
        name: "BOLT HISTORY",
        method: Method::Post,
        base: USER_LIVE,
        path: "/mobility/history/list",
        auth: Auth::Basic,
        note: "Ride history sections + rebook deep links.",
    },
    Endpoint {
        name: "COUPON CODE",
        method: Method::Post,
        base: USER_LIVE,
        path: "/campaigns/code/list/v2",
        auth: Auth::Basic,
        note: "Campaign codes + default_campaigns.",
    },
    Endpoint {
        name: "RIDERS HOMESCREE BODA",
        method: Method::Post,
        base: USER_LIVE,
        path: "/rider/homeScreen/content/get",
        auth: Auth::Basic,
        note: "Home screen sections (capture had an empty body).",
    },
    Endpoint {
        name: "DATA BOLT",
        method: Method::Post,
        base: MIXPANEL,
        path: "/track/",
        auth: Auth::None,
        note: "Mixpanel batch (query `ip=1`).",
    },
    // ---------------------------------------------------------------- non-Bolt in same folder
    Endpoint {
        name: "CHECK HALOTEL PAYMENTS",
        method: Method::Post,
        base: HALOTEL_BSS,
        path: "/mobileservice/mobile/v2.0/searchHistoryTransaction",
        auth: Auth::None,
        note: "Unrelated – Halotel BSS, gzip encoded.",
    },
    Endpoint {
        name: "COLLECT",
        method: Method::Post,
        base: TAPCOINS,
        path: "/coin/collect",
        auth: Auth::None,
        note: "Unrelated – form body, not JSON.",
    },
    Endpoint {
        name: "SEARCH USER",
        method: Method::Post,
        base: MOODLE_UDSM,
        path: "/webservice/rest/server.php",
        auth: Auth::None,
        note: "Unrelated – Moodle tool_mobile_call_external_functions.",
    },
];

/// Look up a captured endpoint by its export folder name.
pub fn find(name: &str) -> Option<&'static Endpoint> {
    ENDPOINTS.iter().find(|e| e.name == name)
}

/// Every distinct base URL used by the Bolt endpoints.
pub fn bolt_bases() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for e in ENDPOINTS {
        let bolt = matches!(
            e.base,
            USER_LIVE | NODE_GATEWAY | AFRICA_COMPANY | MIXPANEL | MQTT
        );
        if bolt && !out.contains(&e.base) {
            out.push(e.base);
        }
    }
    out
}
