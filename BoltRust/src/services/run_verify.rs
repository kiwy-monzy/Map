use std::env;
use uuid::Uuid;
use super::startverify::start_verification;
use super::confirmverify::confirm_verification;

pub async fn run_verification() {
    let mut uuid = env::var("BOLT_DEVICE_UUID").ok();
    let auth_username = env::var("BOLT_AUTH_USERNAME").ok();

    if uuid.is_none() {
        let new_uuid = Uuid::new_v4().to_string().to_uppercase();
        println!("Verification needed, generating new UUID...");
        // No .env write here – caller may handle if needed
        uuid = Some(new_uuid);
    }
    let uuid = uuid.unwrap();

    if auth_username.is_none() {
        println!("No auth_username found. Starting verification process.");
        let phone_number = inquire::Text::new("Enter your phone number (e.g. +255...):")
            .prompt()
            .unwrap();
        let pickup_lat = -6.7779995296175217f64;
        let pickup_lng = 39.22382254979437f64;

        match start_verification(&uuid, pickup_lat, pickup_lng, &phone_number, None).await {
            Ok(_) => {
                if let Err(e) = confirm_verification(&uuid, pickup_lat, pickup_lng, &phone_number, None).await {
                    eprintln!("Confirmation failed: {}", e);
                }
            }
            Err(e) => {
                eprintln!("Failed to start verification: {}", e);
            }
        }
    } else {
        println!("BOLT_DEVICE_UUID and BOLT_AUTH_USERNAME are set. No verification needed.");
    }
}