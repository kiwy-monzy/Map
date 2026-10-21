use inquire::Text;
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE};
use reqwest::Response;
use serde::{Deserialize, Serialize};
use serde_json;
use crate::services::client::client;
use std::fs;
use std::path::Path;
use std::error::Error;

const ENV_PATH: &str = ".env";

fn write_env_var(key: &str, value: &str) {
    let mut lines = if Path::new(ENV_PATH).exists() {
        fs::read_to_string(ENV_PATH).unwrap().lines().map(|l| l.to_string()).collect::<Vec<_>>()
    } else {
        vec![]
    };
    let mut found = false;
    for line in lines.iter_mut() {
        if line.starts_with(&format!("{}= ", key)) {
            *line = format!("{}= {}", key, value);
            found = true;
            break;
        }
    }
    if !found {
        lines.push(format!("{}= {}", key, value));
    }
    fs::write(ENV_PATH, lines.join("\n")).unwrap();
}

#[derive(Serialize)]
struct ConfirmVerificationBody {
    #[serde(rename = "type")]
    type_field: String,
    password: String,
    timezone: String,
    phone_number: String,
    code: String,
    last_known_state: LastKnownState,
}

#[derive(Deserialize)]
struct ConfirmResponse {
    code: i32,
    message: String,
    data: Option<ConfirmData>,
}

#[derive(Deserialize)]
struct ConfirmData {
    auth: Option<AuthData>,
}

#[derive(Deserialize)]
struct AuthData {
    auth_username: Option<String>,
}

#[derive(Serialize)]
struct LastKnownState {
    location: Location,
    opened_product: OpenedProduct,
}

#[derive(Serialize)]
struct Location {
    lng: f64,
    lat: f64,
}

#[derive(Serialize)]
struct OpenedProduct {
    product: String,
}

pub async fn confirm_verification(
    uuid: &str,
    pickup_lat: f64,
    pickup_lng: f64,
    phone_number: &str,
    auth_username: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let otp = Text::new("Enter the 4-digit OTP you received:").prompt().unwrap();
    let confirm_url = format!(
        "https://user.live.boltsvc.net/profile/verification/confirm/v3?lng={}&rh_session_id={}&country=tz&distinct_id=device:{}&deviceId={}&device_os_version=iOS18.2&deviceType=iphone&brand=bolt&language=en-GB&session_id={}&version=CI.169.1&gps_lat={}&device_name=iPhone12,1&gps_accuracy_m=5.0&gps_age=2.9224886894226074&lat={}&gps_lng={}",
        pickup_lng, uuid, uuid, uuid, auth_username.unwrap_or("").to_string().replace("uid_", ""), pickup_lat, pickup_lat, pickup_lng
    );
    let confirm_body = ConfirmVerificationBody {
        type_field: "phone".to_string(),
        password: uuid.to_string(),
        timezone: "Africa/Dar_es_Salaam".to_string(),
        phone_number: phone_number.to_string(),
        code: otp,
        last_known_state: LastKnownState {
            location: Location {
                lng: pickup_lng,
                lat: pickup_lat,
            },
            opened_product: OpenedProduct {
                product: "taxi".to_string(),
            },
        },
    };
    let client = client::create_client(auth_username.unwrap_or(""), uuid);
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    let res: Response = client.post(&confirm_url).headers(headers).json(&confirm_body).send().await?;
    let status = res.status();
    println!("Response headers: {:#?}", res.headers());
    let bytes = res.bytes().await.unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    let parsed: Result<ConfirmResponse, _> = serde_json::from_str(&text);
    match parsed {
        Ok(data) => {
            if data.code == 0 && data.message == "OK" {
                if let Some(auth) = data.data.and_then(|d| d.auth).and_then(|a| a.auth_username) {
                    write_env_var("BOLT_AUTH_USERNAME", &auth);
                    println!("Verification successful. Auth username saved.");
                } else {
                    println!("Verification succeeded but no auth_username found in response.");
                }
            } else {
                println!("Verification failed: {}", data.message);
            }
        }
        Err(_) => {
            println!("Failed to parse confirmation response. Status: {}, Body (utf8 lossy): {}", status, text);
            println!("Raw bytes: {:?}", bytes);
        }
    }
    Ok(())
}