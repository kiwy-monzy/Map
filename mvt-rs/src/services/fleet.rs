use bytes::Bytes;
use fleet_lib::{ship_size_class, FleetVehicle};
use salvo::http::header;
use salvo::prelude::*;
use serde_json::{json, Value};
use std::time::Instant;

/// Crude ICAO-type → aircraft size class for picking an icon silhouette.
/// Heavy: widebodies (A330/A340/A350/A380, B747/B767/B777/B787, AN-124, etc).
/// Medium: narrowbodies (A320 family, B737, MD-88, E-Jets, CRJs, ATRs).
/// Light: GA props/turboprops/jets, helicopters caught separately.
fn aircraft_size_from_type(t: Option<&str>) -> &'static str {
    let Some(code) = t.map(|s| s.trim().to_ascii_uppercase()) else {
        return "medium";
    };
    if code.is_empty() {
        return "medium";
    }
    let c = code.as_str();
    // Helicopters: ICAO usually starts with EC/AS/H/B (Bell)/R(Robinson) or EC1xx.
    if matches!(c, "EC20" | "EC25" | "EC30" | "EC35" | "EC45" | "EC75" | "EC30T"
        | "AS32" | "AS50" | "AS55" | "AS65" | "AS3B" | "B06" | "B06T" | "B47" | "B412" | "B429"
        | "B505" | "H125" | "H130" | "H135" | "H145" | "H160" | "H175" | "R22" | "R44" | "R66")
    {
        return "helicopter";
    }
    if c.starts_with("A38") || c.starts_with("A33") || c.starts_with("A34") || c.starts_with("A35")
        || c.starts_with("B74") || c.starts_with("B76") || c.starts_with("B77") || c.starts_with("B78")
        || c == "MD11" || c == "A310" || c == "A300" || c == "IL96" || c == "A124" || c == "C5"
    {
        return "heavy";
    }
    if c.starts_with("A31") || c.starts_with("A32") || c.starts_with("B73") || c.starts_with("B72")
        || c.starts_with("E17") || c.starts_with("E19") || c.starts_with("E29") || c.starts_with("CRJ")
        || c.starts_with("MD8") || c.starts_with("MD9") || c.starts_with("AT4") || c.starts_with("AT7")
        || c.starts_with("DH8") || c == "B712" || c == "F100" || c == "RJ85" || c == "RJ1H"
    {
        return "medium";
    }
    "light"
}

use crate::services::tiles::mvt_encode::MvtEncoder;
use crate::{get_bolt_service, get_flight_service, get_fleet_tile_cache, get_fleet_tile_ttl, get_marine_service};

const MARINE_CATEGORIES: &[&str] = &[
    "cargo",
    "tanker",
    "passenger",
    "highspeed",
    "tug",
    "fishing",
    "pleasure",
    "sailing",
    "military",
    "sar",
    "pilot",
    "law_enforcement",
    "dredger",
    "wig",
    "navaid",
    "other",
    "unknown",
];

fn is_marine_category(category: &str) -> bool {
    MARINE_CATEGORIES.contains(&category)
}

fn is_marine_category_expr() -> Value {
    json!(["match", ["get", "category"],
        "marine", true,
        "cargo", true,
        "tanker", true,
        "passenger", true,
        "highspeed", true,
        "tug", true,
        "fishing", true,
        "pleasure", true,
        "sailing", true,
        "military", true,
        "sar", true,
        "pilot", true,
        "law_enforcement", true,
        "dredger", true,
        "wig", true,
        "navaid", true,
        "other", true,
        "unknown", true,
        false
    ])
}

fn default_ship_dimensions(category: &str, sub_category: Option<&str>) -> (f64, f64) {
    match sub_category.unwrap_or("") {
        "container" => (210.0, 30.0),
        "bulk_carrier" => (190.0, 30.0),
        "general_cargo" | "general" => (92.0, 16.0),
        "ferry" | "ro_ro_passenger" => (70.0, 15.0),
        "cruise" => (190.0, 28.0),
        "tug" | "pusher" | "pilot" => (32.0, 11.0),
        "fishing_vessel" => (42.0, 10.0),
        _ => match category {
            "cargo" => (118.0, 19.0),
            "tanker" => (170.0, 28.0),
            "passenger" => (82.0, 17.0),
            "highspeed" => (46.0, 11.0),
            "tug" | "pilot" => (32.0, 11.0),
            "fishing" => (42.0, 10.0),
            "pleasure" | "sailing" => (24.0, 7.0),
            "military" => (88.0, 14.0),
            _ => (58.0, 12.0),
        },
    }
}

fn normalized_fleet_icon(v: &FleetVehicle) -> &'static str {
    if v.category == "flight" {
        "fleet_aircraft"
    } else if v.category == "bolt" {
        "fleet_bolt"
    } else if is_marine_category(&v.category) {
        if matches!(v.sub_category.as_deref(), Some("ferry" | "ro_ro_passenger")) {
            "fleet_ferry"
        } else {
            "fleet_ship"
        }
    } else {
        "fleet_ship"
    }
}

fn marine_hull_ring(
    v: &FleetVehicle,
    tile_z: u32,
    render_z: u32,
    x: u32,
    y: u32,
) -> Option<Vec<(f64, f64)>> {
    if !is_marine_category(&v.category) {
        return None;
    }
    let (default_len, default_width) = default_ship_dimensions(&v.category, v.sub_category.as_deref());
    let length_m = v.length_m.filter(|n| *n > 0.0).unwrap_or(default_len);
    let width_m = v.width_m.filter(|n| *n > 0.0).unwrap_or(default_width);

    // Deliberately visual: actual dimensions drive proportions, while zoom
    // controls how much screen space a hull is allowed to occupy.
    let (base_px, sqrt_scale, max_px) = match render_z {
        0..=4 => (3.8, 0.22, 6.5),
        5..=6 => (4.4, 0.34, 9.0),
        7..=8 => (5.5, 0.54, 13.0),
        9..=10 => (8.8, 1.25, 31.0),
        11..=12 => (9.8, 1.7, 42.0),
        13..=14 => (11.0, 2.15, 56.0),
        _ => (12.0, 2.55, 70.0),
    };
    let len_px = (base_px + length_m.sqrt() * sqrt_scale).clamp(3.5, max_px);
    let beam_px = (len_px * (width_m / length_m).clamp(0.13, 0.42)).clamp(1.3, len_px * 0.38);
    let len = len_px / 512.0;
    let beam = beam_px / 512.0;
    let heading = v.heading.or(v.course_deg).or(v.heading_deg).unwrap_or(0.0).to_radians();
    let forward = (heading.sin(), -heading.cos());
    let right = (heading.cos(), heading.sin());
    let (cx, cy) = lng_lat_to_tile_point(v.lng, v.lat, tile_z, x, y);

    let point = |f: f64, r: f64| -> (f64, f64) {
        (
            cx + forward.0 * len * f + right.0 * beam * r,
            cy + forward.1 * len * f + right.1 * beam * r,
        )
    };

    Some(vec![
        point(0.52, 0.0),   // bow
        point(0.24, 0.48),  // starboard shoulder
        point(-0.42, 0.48), // starboard stern
        point(-0.52, 0.24),
        point(-0.52, -0.24),
        point(-0.42, -0.48), // port stern
        point(0.24, -0.48),  // port shoulder
        point(0.52, 0.0),
    ])
}

// ── tile math ───────────────────────────────────────────────────────────────

fn tile_lon(x: f64, z: u32) -> f64 {
    x / 2.0_f64.powi(z as i32) * 360.0 - 180.0
}

fn tile_lat(y: f64, z: u32) -> f64 {
    let n = std::f64::consts::PI - 2.0 * std::f64::consts::PI * y / 2.0_f64.powi(z as i32);
    n.sinh().atan().to_degrees()
}

fn tile_bounds(z: u32, x: u32, y: u32) -> (f64, f64, f64, f64) {
    let min_lon = tile_lon(x as f64, z);
    let max_lon = tile_lon(x as f64 + 1.0, z);
    let max_lat = tile_lat(y as f64, z);
    let min_lat = tile_lat(y as f64 + 1.0, z);
    (min_lon, min_lat, max_lon, max_lat)
}

fn lng_lat_to_tile_point(lng: f64, lat: f64, z: u32, x: u32, y: u32) -> (f64, f64) {
    let lat = lat.clamp(-85.05112878, 85.05112878);
    let scale = 2.0_f64.powi(z as i32);
    let world_x = (lng + 180.0) / 360.0 * scale;
    let lat_rad = lat.to_radians();
    let world_y =
        (1.0 - ((lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / std::f64::consts::PI)) / 2.0 * scale;
    (world_x - x as f64, world_y - y as f64)
}

fn point_in_bounds(lng: f64, lat: f64, bounds: (f64, f64, f64, f64), buffer_ratio: f64) -> bool {
    let (min_lon, min_lat, max_lon, max_lat) = bounds;
    let lon_pad = (max_lon - min_lon).abs() * buffer_ratio;
    let lat_pad = (max_lat - min_lat).abs() * buffer_ratio;
    lng >= min_lon - lon_pad
        && lng <= max_lon + lon_pad
        && lat >= min_lat - lat_pad
        && lat <= max_lat + lat_pad
}

// ── property mapping ────────────────────────────────────────────────────────

fn base_props(v: &FleetVehicle) -> Vec<(String, Value)> {
    let mut props = vec![
        ("id".to_string(), json!(v.id)),
        ("category".to_string(), json!(v.category)),
    ];
    if let Some(name) = &v.name {
        props.push(("name".to_string(), json!(name)));
    }
    if let Some(sub) = &v.sub_category {
        props.push(("sub_category".to_string(), json!(sub)));
    }
    if let Some(heading) = v.heading {
        props.push(("heading".to_string(), json!(heading)));
    }
    if let Some(speed) = v.speed_kn {
        props.push(("speed_kn".to_string(), json!(speed)));
    }
    if let Some(altitude) = v.altitude {
        props.push(("altitude_m".to_string(), json!(altitude)));
    }
    if let Some(callsign) = &v.callsign {
        props.push(("callsign".to_string(), json!(callsign)));
    }
    if let Some(eta) = &v.eta {
        props.push(("eta".to_string(), json!(eta)));
    }
    props.push(("icon".to_string(), json!(normalized_fleet_icon(v))));
    if let Some(dest) = &v.destination {
        props.push(("destination".to_string(), json!(dest)));
    }
    if let Some(color) = &v.color {
        props.push(("color".to_string(), json!(color)));
    }
    if let Some(on_ground) = v.on_ground {
        props.push(("on_ground".to_string(), json!(on_ground)));
    }
    if let Some(length) = v.length_m {
        props.push(("length_m".to_string(), json!(length)));
    }
    if let Some(width) = v.width_m {
        props.push(("width_m".to_string(), json!(width)));
    }
    if let Some(ship_type) = v.ship_type {
        props.push(("ship_type".to_string(), json!(ship_type)));
    }
    if let Some(vt) = &v.vehicle_type {
        props.push(("vehicle_type".to_string(), json!(vt)));
    }
    if let Some(flag) = &v.flag {
        props.push(("flag".to_string(), json!(flag)));
    }
    // Hull-length size band so the viewer can scale the icon proportionally
    // without re-implementing the AIS classification client-side.
    if is_marine_category(&v.category) {
        let (size_class, size_scale) = ship_size_class(v.length_m);
        props.push(("size_class".to_string(), json!(size_class)));
        props.push(("size_scale".to_string(), json!(size_scale)));
        let (default_len, default_width) = default_ship_dimensions(&v.category, v.sub_category.as_deref());
        props.push(("render_length_m".to_string(), json!(v.length_m.unwrap_or(default_len))));
        props.push(("render_width_m".to_string(), json!(v.width_m.unwrap_or(default_width))));
    } else if v.category == "flight" {
        props.push((
            "size_class".to_string(),
            json!(aircraft_size_from_type(v.vehicle_type.as_deref())),
        ));
    }
    props
}

fn props_for_geom(v: &FleetVehicle, geom_type: &str) -> Vec<(String, Value)> {
    let mut props = base_props(v);
    props.push(("geom_type".to_string(), json!(geom_type)));
    props
}

// ── live fetch ──────────────────────────────────────────────────────────────

/// Pull live vehicles from Bolt, FlightRadar24, and MarineTraffic around the
/// given centre. Each source is queried concurrently; a failure in one source
/// just yields an empty list for that source.
pub async fn fetch_live_vehicles(lat: f64, lng: f64, zoom: u8) -> Vec<FleetVehicle> {
    let flight_fut = async {
        match get_flight_service().fetch_flights(lat, lng, zoom).await {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!("fleet: flight fetch failed: {e}");
                Vec::new()
            }
        }
    };
    let marine_fut = async {
        match get_marine_service().fetch_vessels(lat, lng, zoom as f64).await {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!("fleet: marine fetch failed: {e}");
                Vec::new()
            }
        }
    };
    let bolt_fut = async {
        let svc = get_bolt_service().await;
        let svc = svc.read().await;
        if !svc.is_logged_in() {
            return Vec::new();
        }
        match svc.fetch_vehicles(lat, lng, zoom).await {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!("fleet: bolt fetch failed: {e}");
                Vec::new()
            }
        }
    };

    let (flights, ships, bolts) = tokio::join!(flight_fut, marine_fut, bolt_fut);
    let mut all = Vec::with_capacity(flights.len() + ships.len() + bolts.len());
    all.extend(flights);
    all.extend(ships);
    all.extend(bolts);
    all
}

// ── tile rendering ──────────────────────────────────────────────────────────

/// Render a live-fleet MVT tile. Results are cached in memory per
/// (tile z, x, y, render zoom) for `FLEET_TILE_TTL` seconds.
pub async fn live_tile(z: u32, x: u32, y: u32, render_z: u32) -> Bytes {
    let ttl = std::time::Duration::from_secs(get_fleet_tile_ttl());
    let render_z = render_z.clamp(0, 18);

    if let Ok(cache) = get_fleet_tile_cache().lock() {
        if let Some((bytes, ts)) = cache.get(&(z, x, y, render_z)) {
            if ts.elapsed() < ttl {
                return bytes.clone();
            }
        }
    }

    let bounds = tile_bounds(z, x, y);
    let center_lng = (bounds.0 + bounds.2) / 2.0;
    let center_lat = (bounds.1 + bounds.3) / 2.0;
    let vehicles = fetch_live_vehicles(center_lat, center_lng, z.min(18) as u8).await;

    let mut encoder = MvtEncoder::new();
    let mut hulls = encoder.add_layer("fleet_hulls", 4096);
    let mut points = encoder.add_layer("fleet_points", 4096);
    // Use a small (1/16th-tile) buffer so symbols straddling the edge still
    // render, but coordinates never exceed the MVT buffer MapLibre tolerates.
    for vehicle in vehicles.iter().filter(|v| point_in_bounds(v.lng, v.lat, bounds, 0.0625)) {
        let (tx, ty) = lng_lat_to_tile_point(vehicle.lng, vehicle.lat, z, x, y);
        if !tx.is_finite() || !ty.is_finite() {
            continue;
        }
        // Clamp to the MVT buffer window MapLibre accepts (~[-0.1, 1.1] in
        // normalized tile space at extent 4096). Vehicles further out still
        // get a row from upstream but we drop them rather than emit huge
        // out-of-extent coordinates.
        if tx < -0.1 || tx > 1.1 || ty < -0.1 || ty > 1.1 {
            continue;
        }
        if let Some(ring) = marine_hull_ring(vehicle, z, render_z, x, y) {
            hulls.add_polygon_feature(&[ring], props_for_geom(vehicle, "hull"));
        }
        points.add_point_feature(tx, ty, props_for_geom(vehicle, "point"));
    }
    encoder.commit_layer(hulls);
    encoder.commit_layer(points);
    let body = encoder.encode();

    if let Ok(mut cache) = get_fleet_tile_cache().lock() {
        cache.insert((z, x, y, render_z), (body.clone(), Instant::now()));
        // Evict stale entries opportunistically to keep the map from growing
        // without bound across the whole web-mercator pyramid.
        if cache.len() > 4096 {
            cache.retain(|_, (_, ts)| ts.elapsed() < ttl);
        }
    }
    body
}

// ── GeoJSON / JSON debug endpoints ──────────────────────────────────────────

/// Project a fleet-lib FleetVehicle into the shape the Tauri viewer (and
/// other clients) expect: stringy `name`/`sub_category`/`icon`/`color`,
/// `altitude_m` field, and a `from` placeholder. Keeps the public JSON
/// contract stable regardless of upstream field renames.
fn vehicle_to_viewer_json(v: &FleetVehicle) -> Value {
    let name = v
        .name
        .clone()
        .or_else(|| v.callsign.clone())
        .unwrap_or_else(|| v.id.clone());
    let sub_category = v.sub_category.clone().unwrap_or_default();
    let icon = normalized_fleet_icon(v).to_string();
    let color = v.color.clone().unwrap_or_else(|| match v.category.as_str() {
        "flight" => "#f59e0b".to_string(),
        "marine" => "#0ea5e9".to_string(),
        "bolt" => "#34D186".to_string(),
        _ => "#94a3b8".to_string(),
    });
    json!({
        "id": v.id,
        "name": name,
        "category": v.category,
        "sub_category": sub_category,
        "lat": v.lat,
        "lng": v.lng,
        "heading": v.heading.unwrap_or(0.0),
        "speed_kn": v.speed_kn.unwrap_or(0.0),
        "altitude_m": v.altitude,
        "callsign": v.callsign,
        "eta": v.eta,
        "from": Value::Null,
        "destination": v.destination,
        "icon": icon,
        "color": color,
        "on_ground": v.on_ground,
        "length_m": v.length_m,
        "width_m": v.width_m,
        "render_length_m": if is_marine_category(&v.category) {
            let (length, _) = default_ship_dimensions(&v.category, v.sub_category.as_deref());
            json!(v.length_m.unwrap_or(length))
        } else {
            Value::Null
        },
        "render_width_m": if is_marine_category(&v.category) {
            let (_, width) = default_ship_dimensions(&v.category, v.sub_category.as_deref());
            json!(v.width_m.unwrap_or(width))
        } else {
            Value::Null
        },
    })
}

fn feature_for_vehicle(v: &FleetVehicle) -> Value {
    let mut props = vehicle_to_viewer_json(v);
    let altitude = v.altitude.unwrap_or(0.0);
    let coords = json!([v.lng, v.lat, altitude]);
    if let Value::Object(map) = &mut props {
        map.remove("lat");
        map.remove("lng");
    }
    json!({
        "type": "Feature",
        "properties": props,
        "geometry": { "type": "Point", "coordinates": coords }
    })
}

#[handler]
pub async fn live_json(req: &mut Request, res: &mut Response) {
    let lat = req.query::<f64>("lat").unwrap_or(-6.8160);
    let lng = req.query::<f64>("lng").unwrap_or(39.2880);
    let zoom = req.query::<u8>("zoom").unwrap_or(10);
    let vehicles = fetch_live_vehicles(lat, lng, zoom).await;
    let mapped: Vec<Value> = vehicles.iter().map(vehicle_to_viewer_json).collect();
    res.render(Json(json!({
        "provider": "fleet",
        "sources": ["flightradar24", "marinetraffic", "bolt"],
        "center": [lng, lat],
        "zoom": zoom,
        "count": mapped.len(),
        "vehicles": mapped,
    })));
}

#[handler]
pub async fn live_geojson_handler(req: &mut Request, res: &mut Response) {
    let lat = req.query::<f64>("lat").unwrap_or(-6.8160);
    let lng = req.query::<f64>("lng").unwrap_or(39.2880);
    let zoom = req.query::<u8>("zoom").unwrap_or(10);
    let vehicles = fetch_live_vehicles(lat, lng, zoom).await;
    let features: Vec<Value> = vehicles.iter().map(feature_for_vehicle).collect();
    res.render(Json(json!({
        "type": "FeatureCollection",
        "features": features,
    })));
}

#[handler]
pub async fn live_tile_handler(req: &mut Request, res: &mut Response) {
    let z = req.param::<u32>("z").unwrap_or(0);
    let x = req.param::<u32>("x").unwrap_or(0);
    let y = req.param::<u32>("y").unwrap_or(0);
    let render_z = req.query::<u32>("render_z").unwrap_or(z);
    let body = live_tile(z, x, y, render_z).await;

    res.headers_mut().insert(
        header::CONTENT_TYPE,
        "application/vnd.mapbox-vector-tile".parse().unwrap(),
    );
    let cache_value = format!("public, max-age={}", get_fleet_tile_ttl());
    res.headers_mut()
        .insert(header::CACHE_CONTROL, cache_value.parse().unwrap());
    res.body(salvo::http::ResBody::Once(body));
}

#[handler]
pub async fn style(req: &mut Request, res: &mut Response) {
    let base = format!(
        "{}://{}",
        req.uri().scheme_str().unwrap_or("http"),
        req.headers()
            .get("host")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("127.0.0.1:5887")
    );

    res.render(Json(json!({
        "version": 8,
        "name": "Fleet live traffic",
        "glyphs": format!("{base}/services/map_assets/glyphs/{{fontstack}}/{{range}}.pbf"),
        "sprite": format!("{base}/services/map_assets/sprites/fleet/sprite"),
        "sources": {
            "osm": {
                "type": "raster",
                "tiles": ["https://tile.openstreetmap.org/{z}/{x}/{y}.png"],
                "tileSize": 256,
                "attribution": "OpenStreetMap"
            },
            "fleet": {
                "type": "vector",
                "tiles": [format!("{base}/services/fleet/tiles/{{z}}/{{x}}/{{y}}.pbf?render_z={{z}}")],
                "minzoom": 0,
                "maxzoom": 16
            }
        },
        "layers": [
            { "id": "osm", "type": "raster", "source": "osm" },
            {
                "id": "fleet-hulls",
                "type": "fill",
                "source": "fleet",
                "source-layer": "fleet_hulls",
                "filter": ["==", ["get", "geom_type"], "hull"],
                "paint": {
                    "fill-color": ["coalesce", ["get", "color"], "#0ea5e9"],
                    "fill-opacity": ["interpolate", ["linear"], ["zoom"], 0, 0.42, 7, 0.58, 11, 0.72, 14, 0.84],
                    "fill-outline-color": "rgba(15, 23, 42, 0.55)"
                }
            },
            {
                "id": "fleet-hulls-outline",
                "type": "line",
                "source": "fleet",
                "source-layer": "fleet_hulls",
                "filter": ["==", ["get", "geom_type"], "hull"],
                "paint": {
                    "line-color": "rgba(15, 23, 42, 0.72)",
                    "line-width": ["interpolate", ["linear"], ["zoom"], 0, 0.18, 7, 0.28, 12, 0.75, 15, 1.2],
                    "line-opacity": ["interpolate", ["linear"], ["zoom"], 0, 0.35, 7, 0.5, 11, 0.72, 14, 0.82]
                }
            },
            {
                "id": "fleet-points",
                "type": "symbol",
                "source": "fleet",
                "source-layer": "fleet_points",
                "filter": ["==", ["get", "geom_type"], "point"],
                "layout": {
                    "icon-image": ["coalesce", ["get", "icon"], "fleet_aircraft"],
                    "icon-size": [
                        "interpolate", ["linear"], ["zoom"],
                        0, ["case", is_marine_category_expr(), 0.0, 0.38],
                        5, ["case", is_marine_category_expr(), 0.0, 0.52],
                        8.5, ["case", is_marine_category_expr(), 0.0, 0.68],
                        9.5, ["case", is_marine_category_expr(), 0.0, 0.76],
                        15, ["case", is_marine_category_expr(), 0.0, 1.15]
                    ],
                    "icon-rotate": ["coalesce", ["get", "heading"], 0],
                    "icon-rotation-alignment": "map",
                    "icon-allow-overlap": true,
                    "text-field": ["coalesce", ["get", "name"], ["get", "callsign"], ""],
                    "text-font": ["Noto Sans Regular"],
                    "text-size": ["interpolate", ["linear"], ["zoom"], 8, 8, 13, 11],
                    "text-anchor": "top",
                    "text-offset": [0, 1.25],
                    "text-optional": true
                },
                "paint": {
                    "icon-opacity": [
                        "case",
                        is_marine_category_expr(),
                        0.0,
                        1.0
                    ],
                    "text-opacity": ["interpolate", ["linear"], ["zoom"], 7.5, 0.0, 9, 0.0, 10, 1.0],
                    "text-color": "#111827",
                    "text-halo-color": "#ffffff",
                    "text-halo-width": 2
                }
            }
        ],
        "center": [39.2880, -6.8160],
        "zoom": 7.5,
        "pitch": 55,
        "bearing": -18
    })));
}

pub fn routes() -> Router {
    Router::with_path("fleet")
        .push(Router::with_path("live.json").get(live_json))
        .push(Router::with_path("live.geojson").get(live_geojson_handler))
        .push(Router::with_path("tiles/{z}/{x}/{y}.pbf").get(live_tile_handler))
        .push(Router::with_path("style.json").get(style))
}
