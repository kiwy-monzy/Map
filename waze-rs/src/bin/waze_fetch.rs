//! waze-fetch — fetch one XYZ tile from Waze and summarize the roads.
//!
//! Usage:
//!   waze-fetch <z> <x> <y> [--margin 0.002] [--out file.json] [--fresh]

use std::time::Duration;

use waze_rs::{road_style, road_type_name, TileCache, WazeClient, ROAD_TYPES_ALL};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("Usage: waze-fetch <z> <x> <y> [--margin 0.002] [--out file.json] [--fresh]");
        std::process::exit(2);
    }
    let z: u8 = args[0].parse().expect("z must be 0..=22");
    let x: u32 = args[1].parse().expect("x must be a number");
    let y: u32 = args[2].parse().expect("y must be a number");

    let mut margin = 0.002_f64;
    let mut out: Option<&String> = None;
    let mut fresh = false;
    let mut i = 3;
    while i < args.len() {
        match args[i].as_str() {
            "--margin" => {
                i += 1;
                margin = args
                    .get(i)
                    .expect("--margin needs a value")
                    .parse()
                    .expect("margin must be f64");
            }
            "--out" => {
                i += 1;
                out = Some(args.get(i).expect("--out needs a path"));
            }
            "--fresh" => fresh = true,
            other => {
                eprintln!("Unknown arg: {other}");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    let mut client = WazeClient::new();
    client.set_min_interval(Duration::from_secs(1));
    let cache = TileCache::new(".waze-cache");

    let body = if !fresh { cache.get(z, x, y) } else { None };

    let raw = match body {
        Some(text) => {
            eprintln!("[cache hit] {z}/{x}/{y}");
            text
        }
        None => {
            eprintln!("[fetch] {z}/{x}/{y} (margin {margin}°)…");
            let resp = client
                .features_tile(z, x, y, ROAD_TYPES_ALL, margin)
                .expect("fetch failed");
            let text = serde_json::to_string(&resp).expect("serialize");
            let _ = cache.put(z, x, y, &text);
            text
        }
    };

    let features: waze_rs::FeaturesResponse = serde_json::from_str(&raw).expect("parse");

    let segments = features.segments();
    let mut rows: Vec<(i64, u32, f64)> = Vec::new(); // (roadType, count, km)
    for s in segments {
        let rt = s.road_type.unwrap_or(0);
        let km = s.length.unwrap_or(0.0) / 1000.0;
        if let Some(r) = rows.iter_mut().find(|r| r.0 == rt) {
            r.1 += 1;
            r.2 += km;
        } else {
            rows.push((rt, 1, km));
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.1));

    println!(
        "tile {z}/{x}/{y}: {} segments, {} streets, {} venues, {} users",
        segments.len(),
        features
            .streets
            .as_ref()
            .map(|g| g.objects.len())
            .unwrap_or(0),
        features
            .venues
            .as_ref()
            .map(|g| g.objects.len())
            .unwrap_or(0),
        features
            .users
            .as_ref()
            .map(|g| g.objects.len())
            .unwrap_or(0),
    );
    println!();
    println!(
        "{:>4}  {:<20} {:<9} {:>5}  {:>8}",
        "type", "name", "color", "cnt", "km"
    );
    for (rt, cnt, km) in &rows {
        let st = road_style(*rt as u16);
        println!(
            "{rt:>4}  {:<20} {:<9} {:>5}  {:>8.2}",
            st.name, st.color, cnt, km
        );
    }

    if !rows.is_empty() {
        println!();
        println!("named streets:");
        let mut names: Vec<&str> = segments
            .iter()
            .filter_map(|s| s.primary_street_id.and_then(|id| features.street_name(id)))
            .collect();
        names.sort();
        names.dedup();
        for n in names.iter().take(10) {
            println!("  - {n}");
        }
        if names.len() > 10 {
            println!("  … and {} more", names.len() - 10);
        }
    }
    let _ = road_type_name(0);

    if let Some(path) = out {
        std::fs::write(path, &raw).expect("write out");
        eprintln!("[saved] {path}");
    }
}
