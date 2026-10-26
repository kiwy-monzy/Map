//! Live tests against the real Faras API.
//!
//! They are `#[ignore]`d so `cargo test` stays offline; run them explicitly:
//!
//! ```sh
//! cargo test --test live -- --ignored --nocapture
//! ```
//!
//! The authenticated tests need a session in the environment:
//!
//! ```sh
//! export FARAS_TOKEN=...
//! export FARAS_USER_ID=...
//! ```

use faras_rs::model::*;
use faras_rs::{FarasClient, GeoPoint};

/// The city id of Dar es Salaam.
const CITY_ID: &str = "62d3c16fd39b259429b67607";

fn client() -> FarasClient {
    let mut c = FarasClient::new();
    c.set_min_interval(std::time::Duration::from_millis(300));
    if let (Ok(token), Ok(user_id)) = (std::env::var("FARAS_TOKEN"), std::env::var("FARAS_USER_ID"))
    {
        c.set_session(token, user_id);
    }
    c
}

fn has_session() -> bool {
    std::env::var("FARAS_TOKEN").is_ok() && std::env::var("FARAS_USER_ID").is_ok()
}

#[test]
#[ignore = "hits the live Faras API"]
fn gif_ads_are_public() -> faras_rs::Result<()> {
    let c = client();
    let gifs = c.gif_ads()?;
    assert!(gifs.success);
    Ok(())
}

#[test]
#[ignore = "hits the live Faras API"]
fn delivery_types_are_public() -> faras_rs::Result<()> {
    let c = client();
    let types = c.delivery_types(&DeliveryTypesRequest::new("Dar es Salaam"))?;
    assert!(types.success);
    Ok(())
}

#[test]
#[ignore = "hits the live Faras API"]
fn city_config_lists_the_service_types() -> faras_rs::Result<()> {
    if !has_session() {
        eprintln!("skipped: no FARAS_TOKEN / FARAS_USER_ID");
        return Ok(());
    }
    let c = client();
    let cfg = c.city_config(&CityConfigRequest::new(
        "Tanzania",
        "Dar es Salaam",
        -6.778_014,
        39.223_797,
    ))?;
    assert!(cfg.success);
    assert!(
        !cfg.citytypes.is_empty(),
        "no service types in Dar es Salaam"
    );
    assert!(cfg.service_enabled("Taxi"));
    Ok(())
}

#[test]
#[ignore = "hits the live Faras API"]
fn trip_fares_match_the_local_formula() -> faras_rs::Result<()> {
    if !has_session() {
        eprintln!("skipped: no FARAS_TOKEN / FARAS_USER_ID");
        return Ok(());
    }
    let c = client();
    let req = TripFareRequest::new(
        CITY_ID,
        GeoPoint::new(-6.778_014_032_919_504, 39.223_797_214_089_934),
        GeoPoint::new(-6.772_693_5, 39.219_641_8),
    )
    .with_addresses("Sinza Juma Ikangaa Street", "Mlimani City Shopping Mall");
    let fares = c.trip_fares(&req)?;
    assert!(fares.success);
    assert!(!fares.prices.is_empty(), "no quotes");
    for p in &fares.prices {
        assert!(
            p.matches_local_formula(),
            "{}: server total {:?} differs from the local formula",
            p.typename.clone().unwrap_or_default(),
            p.total
        );
    }
    Ok(())
}

#[test]
#[ignore = "hits the live Faras API"]
fn nearby_providers_are_returned() -> faras_rs::Result<()> {
    if !has_session() {
        eprintln!("skipped: no FARAS_TOKEN / FARAS_USER_ID");
        return Ok(());
    }
    let c = client();
    let res = c.nearby_providers(&NearbyProvidersRequest::new(
        CITY_ID,
        GeoPoint::new(-6.778_014, 39.223_797),
    ))?;
    assert!(res.success);
    Ok(())
}

#[test]
#[ignore = "hits the live Faras API"]
fn trip_status_without_a_trip_is_not_an_error() -> faras_rs::Result<()> {
    if !has_session() {
        eprintln!("skipped: no FARAS_TOKEN / FARAS_USER_ID");
        return Ok(());
    }
    let c = client();
    let status = c.trip_status()?;
    // either an active trip or the "no active trip" code — never a transport error
    assert!(status.success || status.no_active_trip());
    Ok(())
}

#[test]
#[ignore = "hits the live Faras API"]
fn login_returns_a_session() -> faras_rs::Result<()> {
    let phone = match std::env::var("FARAS_PHONE") {
        Ok(p) => p,
        Err(_) => {
            eprintln!("skipped: no FARAS_PHONE");
            return Ok(());
        }
    };
    let otp = match std::env::var("FARAS_OTP") {
        Ok(o) => o,
        Err(_) => {
            eprintln!("skipped: no FARAS_OTP");
            return Ok(());
        }
    };
    let mut c = FarasClient::new();
    let login = c.login(
        &LoginRequest::manual(&phone, "+255")
            .with_otp(&otp)
            .with_device_id("faras-rs-test-device")
            .with_device_token("faras-rs-test-push-token"),
    )?;
    assert!(login.success);
    assert!(login.token.is_some(), "no token in the login answer");
    assert!(login.user_id.is_some(), "no user id in the login answer");
    Ok(())
}
