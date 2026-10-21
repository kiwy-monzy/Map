use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, CACHE_CONTROL, CONNECTION, AUTHORIZATION};
use base64::Engine;
use super::params;

pub fn create_client(auth_username: &str, device_uuid: &str) -> reqwest::Client {
    let token = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", auth_username, device_uuid));
    
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("*/*"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    headers.insert(CONNECTION, HeaderValue::from_static("keep-alive"));
    headers.insert(reqwest::header::HOST, HeaderValue::from_static(params::HOST));
    headers.insert(reqwest::header::USER_AGENT, HeaderValue::from_static(params::USER_AGENT));
    headers.insert(reqwest::header::ACCEPT_LANGUAGE, HeaderValue::from_static(params::ACCEPT_LANGUAGE));
    headers.insert(AUTHORIZATION, HeaderValue::from_str(&format!("Basic {}", token)).unwrap());
    
    reqwest::Client::builder()
        .default_headers(headers)
        .build()
        .unwrap()
}
