//! Read the captured Faras answers without touching the network.
//!
//! The fixtures in `tests/fixtures/` are the real responses of 2026-10-16
//! (Dar es Salaam, Sinza → Mlimani City) with the personal data replaced by
//! placeholders.
//!
//! ```sh
//! cargo run --example offline
//! ```

use faras_rs::model::*;

const CITY_CONFIG: &str = include_str!("../tests/fixtures/typelist_selectedcountrycity.json");
const FARES: &str = include_str!("../tests/fixtures/calculate_trip_fares.json");
const NEARBY: &str = include_str!("../tests/fixtures/get_nearby_providers.json");
const LOGIN: &str = include_str!("../tests/fixtures/userslogin.json");

fn main() {
    let cfg: CityConfigResponse = serde_json::from_str(CITY_CONFIG).expect("city config");
    println!("=== city configuration ===");
    println!(
        "{} — {} ({} points, {} trips completed)",
        cfg.countryname.clone().unwrap_or_default(),
        cfg.city.clone().unwrap_or_default(),
        cfg.user_points.clone().unwrap_or_default(),
        cfg.completed_request.unwrap_or(0)
    );
    println!("services:");
    for s in &cfg.services {
        println!(
            "  {:<10} {}",
            s.title,
            if s.is_ready != 0 { "on" } else { "off" }
        );
    }
    println!("\nservice types and their price rules:");
    for t in &cfg.citytypes {
        println!(
            "  {:<10} base {:>6}  per km {:>6}  per min {:>5}  wait {:>4}/min  min fare {:>6}  tax {}",
            t.typename.clone().unwrap_or_default(),
            t.base_price.unwrap_or(0.0),
            t.price_per_unit_distance.unwrap_or(0.0),
            t.price_for_total_time.unwrap_or(0.0),
            t.price_for_waiting_time.unwrap_or(0.0),
            t.min_fare.unwrap_or(0.0),
            t.tax.unwrap_or(0.0)
        );
    }

    let city = cfg.city_detail.as_ref().expect("city detail");
    println!("\ncity:");
    println!(
        "  code {}  currency {}  radius {} km  timezone {}",
        city.citycode.clone().unwrap_or_default(),
        city.city_currency.clone().unwrap_or_default(),
        city.city_radius.unwrap_or(0.0),
        city.timezone.clone().unwrap_or_default()
    );
    if !city.city_tolls.is_empty() {
        println!("  toll gates:");
        for toll in &city.city_tolls {
            println!(
                "    {:<18} {:>6} for {}",
                toll.name.clone().unwrap_or_default(),
                toll.toll_amount.unwrap_or(0.0),
                toll.service_name.clone().unwrap_or_default()
            );
        }
    }

    let fares: TripFareResponse = serde_json::from_str(FARES).expect("fares");
    println!("\n=== quotes (Sinza → Mlimani City) ===");
    if let Some(est) = &fares.estimation_result {
        println!(
            "route {} km / {} min via {}",
            est.est_km.clone().unwrap_or_default(),
            est.est_time.clone().unwrap_or_default(),
            est.from.clone().unwrap_or_default()
        );
    }
    for p in &fares.prices {
        let local = p.recompute();
        println!(
            "  {:<10} {:>8} TSh   (local formula: {:>8} TSh, minimum fare used: {})",
            p.typename.clone().unwrap_or_default(),
            p.total.unwrap_or(0.0),
            local.map(|b| b.total).unwrap_or(0.0),
            local.map(|b| b.min_fare_applied).unwrap_or(false)
        );
    }

    let nearby: NearbyProvidersResponse = serde_json::from_str(NEARBY).expect("nearby");
    println!("\n=== drivers nearby ===");
    let mut last_type = String::new();
    for p in &nearby.providers {
        let t = p.typename.clone().unwrap_or_default();
        if t != last_type {
            println!("  {t}:");
            last_type = t.clone();
        }
        if let Some(loc) = p.provider_location {
            println!("    {:<26} {:.5}, {:.5}", p.id, loc.lat, loc.lon);
        }
    }

    let login: LoginResponse = serde_json::from_str(LOGIN).expect("login");
    println!("\n=== a rider ===");
    println!("  name    : {}", login.full_name().unwrap_or_default());
    println!("  phone   : {}", login.phone.clone().unwrap_or_default());
    println!("  city    : {}", login.city.clone().unwrap_or_default());
    println!("  picture : {}", login.picture.clone().unwrap_or_default());
}
