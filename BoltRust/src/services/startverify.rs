use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE};
use serde::Serialize;
use crate::services::client::client;
use crate::services::client::url;
use std::error::Error;

#[derive(Serialize)]
struct StartVerificationBody {
    #[serde(rename = "type")]
    type_field: String,
    timezone: String,
    last_known_state: LastKnownState,
    password: String,
    phone_number: String,
    method: String,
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

pub async fn start_verification(
    uuid: &str,
    pickup_lat: f64,
    pickup_lng: f64,
    phone_number: &str,
    auth_username: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let url_params = url::VerificationUrlParams::new(
        uuid.to_string(),
        uuid.to_string(),
        pickup_lng,
        pickup_lng,
        pickup_lat,
        uuid.to_string(),
        pickup_lat,
    );
    let url = url_params.build_url();
    let client = client::create_client(auth_username.unwrap_or(""), uuid);
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    let body = StartVerificationBody {
        type_field: "phone".to_string(),
        timezone: "Africa/Dar_es_Salaam".to_string(),
        last_known_state: LastKnownState {
            location: Location {
                lng: pickup_lng,
                lat: pickup_lat,
            },
            opened_product: OpenedProduct {
                product: "taxi".to_string(),
            },
        },
        password: uuid.to_string(),
        phone_number: phone_number.to_string(),
        method: "voice".to_string(),
    };
    client.post(&url).headers(headers).json(&body).send().await?;
    println!("Verification request sent successfully. Please check your phone for the OTP.");
    Ok(())
}