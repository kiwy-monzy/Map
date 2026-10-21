use super::params;

pub struct VerificationUrlParams {
    pub session_id: String,
    pub device_id: String,
    pub lng: f64,
    pub gps_lng: f64,
    pub gps_lat: f64,
    pub distinct_id: String,
    pub lat: f64,
}

impl VerificationUrlParams {
    pub fn new(session_id: String, device_id: String, lng: f64, gps_lng: f64, gps_lat: f64, distinct_id: String, lat: f64) -> Self {
        Self { session_id, device_id, lng, gps_lng, gps_lat, distinct_id, lat }
    }

    pub fn build_url(&self) -> String {
        format!("{}/profile/verification/start/v2?version={}&language={}&brand={}&deviceType={}&session_id={}&deviceId={}&lng={}&device_os_version={}&gps_lng={}&device_name={}&country={}&gps_lat={}&distinct_id=$device:{}&gps_accuracy_m={}&lat={}&gps_age={}", params::BASE_URL, params::VERSION, params::LANGUAGE, params::BRAND, params::DEVICE_TYPE, self.session_id, self.device_id, self.lng, params::DEVICE_OS_VERSION, self.gps_lng, params::DEVICE_NAME, params::COUNTRY, self.gps_lat, self.distinct_id, params::GPS_ACCURACY_M, self.lat, params::VERIFICATION_GPS_AGE)
    }
}

pub struct FetchUrlParams {
    pub rh_session_id: String,
    pub device_id: String,
    pub user_id: String,
    pub session_id: String,
}

impl FetchUrlParams {
    pub fn new(rh_session_id: String, device_id: String, user_id: String, session_id: String) -> Self {
        Self { rh_session_id, device_id, user_id, session_id }
    }

    pub fn build_url(&self) -> String {
        format!("{}/mobility/search/poll?version={}&rh_session_id={}&language={}&gps_lat={}&device_name={}&distinct_id={}&device_os_version={}&gps_accuracy_m={}&deviceId={}&deviceType={}&gps_lng={}&brand={}&lat={}&user_id={}&session_id={}u1735756510&gps_age={}&lng={}", params::BASE_URL, params::VERSION, self.rh_session_id, params::LANGUAGE, params::LOCATION_LAT, params::DEVICE_NAME, params::FETCH_DISTINCT_ID, params::DEVICE_OS_VERSION, params::GPS_ACCURACY_M, self.device_id, params::DEVICE_TYPE, params::LOCATION_LNG, params::BRAND, params::LOCATION_LAT, self.user_id, self.session_id, params::FETCH_GPS_AGE, params::LOCATION_LNG)
    }
}
