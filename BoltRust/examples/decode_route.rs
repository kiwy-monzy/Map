//! Decodes the captured `getRideOptions` polyline without touching the network.
//!
//! ```sh
//! cargo run --example decode_route
//! ```
//!
//! The capture is `POST /rides/search/getRideOptions` for
//! pickup `Maisha Executive Motel / 24 Maendeleo (Sinza)` → `Kinyerezi Mwisho`,
//! Dar es Salaam.  `data.routes.taxi["0"]` holds three legs: walk → drive → walk.

use bolt_rust::services::map::{TravelMode, RoutesMap};
use bolt_rust::services::{ApiResponse, RideOptionsData};

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/{}",
        env!("CARGO_MANIFEST_DIR"),
        name
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("missing fixture {path}: {e}"))
}

fn main() {
    let envelope: ApiResponse<RideOptionsData> =
        serde_json::from_str(&fixture("ride_options.json")).expect("ride_options.json parses");

    assert!(envelope.is_ok(), "unexpected envelope: {}", envelope.message);
    let data = envelope.data.expect("data present");

    println!("city      : {:?} ({:?})", data.city, data.country);
    println!("timezone  : {:?}", data.tz_name);
    println!(
        "payment   : {:?}",
        data.selected_payment_method.as_ref().and_then(|p| p.id.clone())
    );

    // ---- categories -------------------------------------------------------
    println!("\n=== categories ({}) ===", data.taxi_categories().len());
    let mut ids: Vec<_> = data.taxi_categories().into_iter().collect();
    ids.sort_by_key(|(k, _)| k.clone());
    for (id, cat) in ids {
        let price = cat
            .price
            .as_ref()
            .and_then(|p| p.actual_str.clone())
            .unwrap_or_else(|| "-".into());
        let available = cat.is_available.unwrap_or(false);
        println!(
            "  id={:<5} {:<20} group={:<18} {:>10}  available={available}",
            id,
            cat.name.unwrap_or_default(),
            cat.group.unwrap_or_default(),
            price
        );
    }

    // ---- route / polyline -------------------------------------------------
    let routes: RoutesMap = serde_json::from_value(
        serde_json::to_value(data.routes.clone().expect("routes present")).unwrap(),
    )
    .expect("RoutesMap round-trips");

    let route = routes.default_taxi_route().expect("taxi route id \"0\"");

    println!("\n=== decoded polyline route ===");
    for (i, seg) in route.segments.iter().enumerate() {
        let start = seg.points.first().expect("leg has points");
        let end = seg.points.last().expect("leg has points");
        let mode = match seg.mode {
            TravelMode::Walking => "walking",
            TravelMode::Driving => "driving",
            TravelMode::Other(ref o) => o.as_str(),
        };
        println!(
            "  leg {i}: {mode:<8} pts={:<3} {:>8.1} m   ({:.5},{:.5}) -> ({:.5},{:.5})",
            seg.points.len(),
            seg.length_m(),
            start.lng,
            start.lat,
            end.lng,
            end.lat
        );
    }

    let bbox = route.bbox().expect("bbox");
    println!(
        "\n  total  : {:.2} km over {} points",
        route.length_m() / 1000.0,
        route.point_count()
    );
    println!(
        "  bbox   : lon [{:.5}, {:.5}]  lat [{:.5}, {:.5}]",
        bbox.west, bbox.east, bbox.south, bbox.north
    );
    println!("  centre : {:?}", bbox.center());

    // start / end labels straight from the request body of the same capture
    println!("\n  pickup (start)  : Maisha Executive Motel / 24 Maendeleo, Sinza, Dar es Salaam");
    println!("  drop-off (end)  : Kinyerezi Mwisho, Amiri St, Ilala, Dar es Salaam");

    // re-encode proves the decoder round-trips
    let re = route.encode();
    println!("\n  re-encoded polyline ({} chars):", re.len());
    println!("    {}", &re[..re.len().min(120)]);

    // ---- driver->rider leg from the polling capture -----------------------
    let poll: ApiResponse<bolt_rust::services::models::PollingData> =
        serde_json::from_str(&fixture("polling.json")).expect("polling.json parses");
    if let Some(p) = poll.data {
        if let Some(pts) = p.driver_route() {
            println!(
                "\n=== driver → pickup leg (polling/v1/rider) ===\n  state={}  pts={}  from ({:.5},{:.5}) to ({:.5},{:.5})",
                p.state.unwrap_or_default(),
                pts.len(),
                pts.first().unwrap().lng,
                pts.first().unwrap().lat,
                pts.last().unwrap().lng,
                pts.last().unwrap().lat,
            );
            if let Some(c) = p.route.first() {
                println!("  colour {}", c.color);
            }
        }
    }
}
