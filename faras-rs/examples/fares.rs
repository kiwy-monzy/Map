//! Quote a Faras trip for every service type of Dar es Salaam.
//!
//! ```sh
//! export FARAS_TOKEN=...
//! export FARAS_USER_ID=...
//! cargo run --example fares
//! cargo run --example fares -- --from -6.778014,39.223797 --to -6.772693,39.219642
//! ```

use faras_rs::model::{CityConfigRequest, TripFareRequest};
use faras_rs::{FarasClient, GeoPoint};

const CITY_ID: &str = "62d3c16fd39b259429b67607";

fn main() {
    let mut pickup = GeoPoint::new(-6.778_014_032_919_504, 39.223_797_214_089_934);
    let mut destination = GeoPoint::new(-6.772_693_5, 39.219_641_8);

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--from" => {
                i += 1;
                if let Some((lat, lon)) = args.get(i).and_then(|s| parse_point(s)) {
                    pickup = GeoPoint::new(lat, lon);
                }
            }
            "--to" => {
                i += 1;
                if let Some((lat, lon)) = args.get(i).and_then(|s| parse_point(s)) {
                    destination = GeoPoint::new(lat, lon);
                }
            }
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    let token = match std::env::var("FARAS_TOKEN") {
        Ok(t) => t,
        Err(_) => {
            eprintln!("FARAS_TOKEN is not set — log in first (faras login)");
            std::process::exit(2);
        }
    };
    let user_id = match std::env::var("FARAS_USER_ID") {
        Ok(u) => u,
        Err(_) => {
            eprintln!("FARAS_USER_ID is not set");
            std::process::exit(2);
        }
    };

    let mut client = FarasClient::new();
    client.set_session(token, user_id);

    // The price rules of the city — useful to know what the app will charge.
    match client.city_config(&CityConfigRequest::new(
        "Tanzania",
        "Dar es Salaam",
        pickup.lat,
        pickup.lon,
    )) {
        Ok(cfg) => {
            println!("service types in {}:", cfg.city.clone().unwrap_or_default());
            for t in &cfg.citytypes {
                println!(
                    "  {:<10} base {:>6}  per km {:>6}  per min {:>5}  min fare {:>6}",
                    t.typename.clone().unwrap_or_default(),
                    t.base_price.unwrap_or(0.0),
                    t.price_per_unit_distance.unwrap_or(0.0),
                    t.price_for_total_time.unwrap_or(0.0),
                    t.min_fare.unwrap_or(0.0)
                );
            }
            println!();
        }
        Err(e) => eprintln!("warning: the city config could not be read: {e}"),
    }

    let req = TripFareRequest::new(CITY_ID, pickup, destination);
    let fares = match client.trip_fares(&req) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    if let Some(est) = &fares.estimation_result {
        println!(
            "route: {} km, {} min ({})",
            est.est_km.clone().unwrap_or_default(),
            est.est_time.clone().unwrap_or_default(),
            est.from.clone().unwrap_or_default()
        );
        println!();
    }

    println!(
        "{:<12} {:>10} {:>10} {:>10}  local",
        "type", "distance", "min fare", "total"
    );
    for p in &fares.prices {
        let local = match p.recompute() {
            Some(b) => format!("{:.0}", b.total),
            None => "-".into(),
        };
        println!(
            "{:<12} {:>10} {:>10} {:>10}  {}",
            p.typename.clone().unwrap_or_default(),
            p.estimated_distance.clone().unwrap_or_default(),
            p.min_fare.unwrap_or(0.0),
            p.total.unwrap_or(0.0),
            local
        );
    }

    if let Some(cheapest) = fares.cheapest() {
        println!(
            "\ncheapest: {} for TSh {}",
            cheapest.typename.clone().unwrap_or_default(),
            cheapest.total.unwrap_or(0.0)
        );
    }
}

fn parse_point(s: &str) -> Option<(f64, f64)> {
    let (lat, lon) = s.split_once(',')?;
    Some((lat.trim().parse().ok()?, lon.trim().parse().ok()?))
}
