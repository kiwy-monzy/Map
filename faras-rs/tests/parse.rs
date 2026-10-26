//! Offline tests: every captured answer is parsed into the typed model and
//! checked against what the API actually sent.
//!
//! The fixtures in `tests/fixtures/` are the real responses of
//! 2026-10-16 with the personal data (phone, e-mail, device token, session
//! token) replaced by placeholders.

use std::collections::BTreeSet;

use faras_rs::model::*;
use faras_rs::{FarasClient, GeoPoint};

// ── helpers ──────────────────────────────────────────────────────────────────

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {name}: {e}"))
}

fn request_fixture(name: &str) -> serde_json::Value {
    let path = format!(
        "{}/tests/fixtures/requests/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read request fixture {name}: {e}"));
    serde_json::from_str(&text).expect("request fixture is not JSON")
}

fn keys(v: &serde_json::Value) -> BTreeSet<String> {
    v.as_object()
        .expect("request body is an object")
        .keys()
        .cloned()
        .collect()
}

// ── responses ────────────────────────────────────────────────────────────────

#[test]
fn login_answer_parses() {
    let r: LoginResponse = serde_json::from_str(&fixture("userslogin.json")).unwrap();
    assert!(r.success);
    assert_eq!(r.token.as_deref(), Some("TEST-TOKEN-0000000000000000"));
    assert_eq!(r.user_id.as_deref(), Some("testuser000000000000000000"));
    assert_eq!(r.full_name().as_deref(), Some("Test Rider"));
    assert_eq!(r.country_phone_code.as_deref(), Some("+255"));
    assert_eq!(r.city.as_deref(), Some("Dar es Salaam"));
    assert_eq!(r.country.as_deref(), Some("Tanzania"));
    assert_eq!(r.login_by.as_deref(), Some("manual"));
    assert!(r.is_approved.unwrap().as_bool());
    assert!(r.is_document_uploaded.unwrap().as_bool());
    assert!(!r.is_ebirr_user.unwrap().as_bool());

    let country = r.country_detail.as_ref().expect("country detail");
    assert_eq!(country.countryname.as_deref(), Some("Tanzania"));
    assert_eq!(country.countryphonecode.as_deref(), Some("+255"));
    assert_eq!(country.phone_number_length, Some(9));
    assert!(country.user_sms.unwrap().as_bool());
}

#[test]
fn city_config_parses() {
    let cfg: CityConfigResponse =
        serde_json::from_str(&fixture("typelist_selectedcountrycity.json")).unwrap();
    assert!(cfg.success);
    assert_eq!(cfg.currency.as_deref(), Some("Tsh"));
    assert_eq!(cfg.user_points.as_deref(), Some("200"));
    assert_eq!(cfg.completed_request, Some(14));
    assert_eq!(cfg.services.len(), 7);

    // Taxi and Reward are on, the rest is off in Dar es Salaam
    assert!(cfg.service_enabled("Taxi"));
    assert!(cfg.service_enabled("Reward"));
    assert!(!cfg.service_enabled("Food"));
    assert!(!cfg.service_enabled("Bus"));

    // the four service types of the city
    let names: Vec<&str> = cfg
        .citytypes
        .iter()
        .filter_map(|t| t.typename.as_deref())
        .collect();
    assert_eq!(names, ["Boda", "Faras", "Faras XL", "Bajaj"]);

    let boda = cfg.service_type("Boda").expect("Boda");
    assert_eq!(boda.base_price, Some(0.0));
    assert_eq!(boda.price_per_unit_distance, Some(400.0));
    assert_eq!(boda.price_for_total_time, Some(70.0));
    assert_eq!(boda.min_fare, Some(1500.0));
    assert_eq!(boda.tax, Some(2.0));
    assert_eq!(boda.max_space, Some(1));
    assert_eq!(
        boda.type_details
            .as_ref()
            .unwrap()
            .vehicle_type_enum
            .as_deref(),
        Some("MOTORCYCLE")
    );

    let xl = cfg.service_type("Faras XL").expect("Faras XL");
    assert_eq!(xl.min_fare, Some(6000.0));
    assert_eq!(xl.max_space, Some(6));

    let city = cfg.city_detail.as_ref().expect("city detail");
    assert_eq!(city.cityname.as_deref(), Some("Dar es Salaam"));
    assert_eq!(city.citycode.as_deref(), Some("DeS"));
    assert_eq!(city.hqcallcenter.as_deref(), Some("+255699997000"));
    assert_eq!(city.city_currency.as_deref(), Some("Tsh"));
    assert_eq!(city.visited_areas.len(), 3);
    assert_eq!(
        city.visited_areas[0].destination_address.as_deref(),
        Some("Mlimani City Shopping Mall")
    );
    assert!(city.visited_areas[0].latitude.is_some());

    // six toll gates, all of them the Nyerere Bridge
    assert_eq!(city.city_tolls.len(), 6);
    assert!(city
        .city_tolls
        .iter()
        .all(|t| t.name.as_deref() == Some("Nyerere Bridge")));
    // the toll is a string on the wire
    assert_eq!(city.city_tolls[0].toll_amount, Some(300.0));

    assert_eq!(
        cfg.promotion.as_ref().unwrap().current_promotion,
        Some(30.0)
    );
    assert_eq!(cfg.user_weekly_options.len(), 3);
}

#[test]
fn fare_answer_parses_and_the_local_formula_matches() {
    let fares: TripFareResponse =
        serde_json::from_str(&fixture("calculate_trip_fares.json")).unwrap();
    assert!(fares.success);
    assert_eq!(fares.payment_option.as_deref(), Some("Cash"));
    assert_eq!(fares.prices.len(), 4);
    assert_eq!(fares.service_ids.len(), 4);
    assert_eq!(fares.city_id.as_deref(), Some("62d3c16fd39b259429b67607"));
    assert_eq!(fares.luggage.as_ref().unwrap().price_per_luggage, Some(0.0));

    // every quote is reproduced by the local formula
    for p in &fares.prices {
        assert!(
            p.matches_local_formula(),
            "{}: local formula does not match the server total {:?}",
            p.typename.clone().unwrap_or_default(),
            p.total
        );
    }

    // … and the expected numbers
    let boda = fares.price_of("Boda").expect("Boda");
    assert_eq!(boda.total, Some(1500.0));
    assert_eq!(boda.min_fare, Some(1500.0));
    assert_eq!(boda.is_min_fare_used, Some(1));
    assert_eq!(boda.tax_fee, Some(2.0));

    let car = fares.price_of("Faras").expect("Faras");
    assert_eq!(car.total, Some(4000.0));
    assert_eq!(car.base_price, Some(1100.0));

    let xl = fares.price_of("Faras XL").expect("Faras XL");
    assert_eq!(xl.total, Some(6000.0));

    let bajaj = fares.price_of("Bajaj").expect("Bajaj");
    assert_eq!(bajaj.total, Some(3000.0));

    // the cheapest quote of the answer
    assert_eq!(
        fares.cheapest().and_then(|p| p.typename.clone()).as_deref(),
        Some("Boda")
    );

    // the route
    let est = fares.estimation_result.as_ref().expect("estimation");
    assert_eq!(est.est_km.as_deref(), Some("1.64"));
    assert_eq!(est.est_time.as_deref(), Some("4"));
    assert_eq!(est.from.as_deref(), Some("VALHALLA"));
    assert_eq!(est.returned_meters, Some(1642.0));
    assert!(est.estimated_path.len() > 50);
    let first = est.estimated_path[0];
    assert!((first.lat - -6.778_139).abs() < 1e-6);
    assert!((first.lon - 39.223_84).abs() < 1e-6);
}

#[test]
fn nearby_providers_parse() {
    let res: NearbyProvidersResponse =
        serde_json::from_str(&fixture("get_nearby_providers.json")).unwrap();
    assert!(res.success);
    assert_eq!(res.providers.len(), 15);

    let first = &res.providers[0];
    assert_eq!(first.typename.as_deref(), Some("Faras"));
    assert_eq!(
        first.service_type.as_deref(),
        Some("636d301312f53aae7cce9871")
    );
    let loc = first.provider_location.expect("location");
    assert!((loc.lat - -6.775_74).abs() < 1e-9);
    assert!((loc.lon - 39.229_61).abs() < 1e-9);

    // the map pin of a driver points at the image CDN
    let client = FarasClient::new();
    let url = client.provider_pin_url(first).expect("pin url");
    assert!(url.starts_with("https://images.faras.com/ride/service_type_map_pin_images/"));
}

#[test]
fn payment_methods_parse() {
    let res: PaymentMethodResponse =
        serde_json::from_str(&fixture("get_payment_method.json")).unwrap();
    assert!(res.success);
    assert_eq!(res.currency.as_deref(), Some("Tsh"));
    assert_eq!(res.wallet_balance, Some(0.0));
    assert_eq!(res.options.len(), 1);
    assert_eq!(res.options[0].name.as_deref(), Some("Cash"));
    assert!(!res.wallet_on_off.unwrap());
}

#[test]
fn trip_status_reports_the_no_trip_error() {
    let res: TripStatusResponse = serde_json::from_str(&fixture("usergettripstatus.json")).unwrap();
    assert!(!res.success);
    assert!(res.no_active_trip());
    assert_eq!(res.error_code.as_deref(), Some("453"));
}

#[test]
fn history_and_recent_locations_parse() {
    let history: UserHistoryResponse = serde_json::from_str(&fixture("userhistory.json")).unwrap();
    assert!(history.success);
    assert!(history.trips.is_empty());

    let recent: RecentLocationsResponse =
        serde_json::from_str(&fixture("get_recent_locations.json")).unwrap();
    assert!(recent.success);
    assert!(recent.recent_locations.is_empty());
}

#[test]
fn promotions_parse() {
    let res: UserPromotionResponse =
        serde_json::from_str(&fixture("getuserpromotions.json")).unwrap();
    assert!(res.success);
    assert!(res.is_referral.unwrap());
    assert!(res.is_points.unwrap());
    let promo = res.promotion.as_ref().expect("promotion");
    assert_eq!(promo.current_promotion, Some(30.0));
    assert_eq!(promo.promotion_trips, Some(10));
    assert_eq!(promo.promotion_trips_left, Some(10));
    assert!(promo.has_promo.unwrap());
}

#[test]
fn app_settings_parse() {
    let res: AppSettingsResponse =
        serde_json::from_str(&fixture("getsettingdetailuser.json")).unwrap();
    assert!(res.success);
    assert!(res.ios_user_app_force_update.unwrap());
    assert!(res.is_points.unwrap());
    assert_eq!(res.max_miles_per_trip, Some(50));
    assert_eq!(res.point_value, Some(30));
    assert_eq!(res.provider_timeout, Some(25));
    assert!(res.app_menus.contains(&"history".to_string()));
}

#[test]
fn otp_and_content_endpoints_parse() {
    let verification: VerificationResponse =
        serde_json::from_str(&fixture("verification.json")).unwrap();
    assert!(!verification.success);

    let otp: CheckOtpResponse = serde_json::from_str(&fixture("check_user_otp.json")).unwrap();
    assert!(otp.success);

    let gifs: GifAdsResponse = serde_json::from_str(&fixture("get_all_gif_ads.json")).unwrap();
    assert!(gifs.success);
    assert!(gifs.gifs.is_empty());

    let delivery: DeliveryTypesResponse =
        serde_json::from_str(&fixture("get_delivery_types.json")).unwrap();
    assert!(delivery.success);
    assert!(delivery.type_data.is_empty());
}

// ── requests ─────────────────────────────────────────────────────────────────

/// The keys the app sent, which the client must be able to reproduce.
#[test]
fn fare_request_matches_the_captured_body() {
    let captured = request_fixture("faras_calculate_trip_fares");
    let mut req = TripFareRequest::new(
        "62d3c16fd39b259429b67607",
        GeoPoint::new(-6.778_014_032_919_504, 39.223_797_214_089_934),
        GeoPoint::new(-6.772_693_5, 39.219_641_8),
    )
    .with_addresses("Sinza Juma Ikangaa Street ", "Mlimani City Shopping Mall");
    req.set_auth("TEST-TOKEN-0000000000000000", "testuser000000000000000000");
    let sent = serde_json::to_value(&req).unwrap();

    let captured_keys = keys(&captured);
    let sent_keys = keys(&sent);
    for k in &sent_keys {
        assert!(
            captured_keys.contains(k),
            "unexpected key in the request: {k}"
        );
    }
    // the optional keys are the only ones we leave out
    let optional = [
        "place_id",
        "stop1_latitude",
        "stop1_longitude",
        "stop2_latitude",
        "stop2_longitude",
        "luggage_count",
        "price_per_luggage",
    ];
    for k in captured_keys.difference(&sent_keys) {
        assert!(
            optional.contains(&k.as_str()),
            "missing key in the request: {k}"
        );
    }

    // the values that matter
    assert_eq!(sent["pickup_latitude"], captured["pickup_latitude"]);
    assert_eq!(
        sent["destination_longitude"],
        captured["destination_longitude"]
    );
    assert_eq!(sent["city_id"], captured["city_id"]);
    assert_eq!(sent["index"], captured["index"]);
    assert_eq!(sent["is_stops_updated"], captured["is_stops_updated"]);
    assert_eq!(sent["source_address"], captured["source_address"]);
}

#[test]
fn other_requests_match_the_captured_bodies() {
    let cases: Vec<(&str, serde_json::Value)> = vec![
        (
            "faras_get_near_by_providers",
            serde_json::to_value(NearbyProvidersRequest::new(
                "62d3c16fd39b259429b67607",
                GeoPoint::new(-6.778_014, 39.223_797),
            ))
            .unwrap(),
        ),
        (
            "faras_get_payment_method",
            serde_json::to_value(PaymentMethodRequest::new()).unwrap(),
        ),
        (
            "faras_get_recent_locations",
            serde_json::to_value(RecentLocationsRequest::new(GeoPoint::new(
                -6.778_014, 39.223_797,
            )))
            .unwrap(),
        ),
        (
            "faras_get_trip_status",
            serde_json::to_value(TripStatusRequest::new()).unwrap(),
        ),
        (
            "faras_user_history",
            serde_json::to_value(UserHistoryRequest::new()).unwrap(),
        ),
        (
            "faras_typelist_selected_countrycity",
            serde_json::to_value(CityConfigRequest::new(
                "Tanzania", "Sinza", -6.778_014, 39.223_797,
            ))
            .unwrap(),
        ),
        (
            "faras_user_promotion",
            serde_json::to_value(UserPromotionRequest::new(
                "Dar es Salaam",
                GeoPoint::new(-6.778_014, 39.223_797),
            ))
            .unwrap(),
        ),
        (
            "faras_get_detailsuser",
            serde_json::to_value(AppSettingsRequest::new()).unwrap(),
        ),
        (
            "faras_delivery_type",
            serde_json::to_value(DeliveryTypesRequest::new("Dar es Salaam")).unwrap(),
        ),
        (
            "faras_verification",
            serde_json::to_value(VerificationRequest::new("700000000", "+255")).unwrap(),
        ),
        (
            "faras_check_otp_code",
            serde_json::to_value(CheckOtpRequest::new("700000000", "+255", "8122")).unwrap(),
        ),
        (
            "faras_userslogin",
            serde_json::to_value(
                LoginRequest::manual("700000000", "+255")
                    .with_otp("8122")
                    .with_device_id("device-1")
                    .with_device_token("test-device-token"),
            )
            .unwrap(),
        ),
    ];

    for (fixture_name, sent) in cases {
        let captured = request_fixture(fixture_name);
        let captured_keys = keys(&captured);
        let sent_keys = keys(&sent);
        for k in &sent_keys {
            assert!(
                captured_keys.contains(k),
                "{fixture_name}: unexpected key {k}"
            );
        }
        for k in captured_keys.difference(&sent_keys) {
            assert!(
                k == "token" || k == "user_id" || k == "latitude" || k == "longitude",
                "{fixture_name}: missing key {k}"
            );
        }
    }
}

#[test]
fn recent_locations_send_the_coordinates_as_strings() {
    let captured = request_fixture("faras_get_recent_locations");
    let sent = serde_json::to_value(RecentLocationsRequest::new(GeoPoint::new(
        -6.778_014_032_919_504,
        39.223_797_214_089_934,
    )))
    .unwrap();
    assert!(sent["latitude"].is_string());
    assert_eq!(sent["latitude"], captured["latitude"]);
    assert_eq!(sent["longitude"], captured["longitude"]);
}

#[test]
fn promotions_send_the_camel_cased_city_field() {
    let captured = request_fixture("faras_user_promotion");
    let sent = serde_json::to_value(UserPromotionRequest::new(
        "Dar es Salaam",
        GeoPoint::new(-6.778_014, 39.223_797),
    ))
    .unwrap();
    assert_eq!(sent["subAdminCity"], captured["subAdminCity"]);
    assert_eq!(sent["city"], captured["city"]);
}
