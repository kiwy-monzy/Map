//! Mapbox Vector Tile decoding — the mapbox-3d-builder extraction path,
//! folded into the kit and widened beyond buildings.
//!
//! `mapbox-streets-v8` carries the layers a ground reference needs:
//! `building` (footprints + heights), `road` (centre lines + class/name/
//! structure), `water` (water polygons) and `landcover` / `landuse` / `park`
//! (green, wood, sand, paved areas). Everything is converted to **local world
//! metres** through [`crate::mercator`] at extraction time, so extracted data
//! and drawn data are one coordinate system.

use anyhow::Result;
use prost::Message;

include!(concat!(env!("OUT_DIR"), "/vector_tile.rs"));

use crate::ground::{GroundArea, GroundCover};
use crate::mercator;

/// One extracted building: footprint in world metres + roof height.
#[derive(Debug, Clone)]
pub struct ExtractedBuilding {
    pub osm_id: u64,
    /// Roof height above ground, metres.
    pub height: f32,
    /// Height of the base above ground (buildings on stilts / over terrain),
    /// metres.
    pub min_height: f32,
    /// Footprint, world metres, x east / y north. Closed implicitly.
    pub footprint: Vec<[f64; 2]>,
}

/// One extracted road centre line from the map.
#[derive(Debug, Clone)]
pub struct ExtractedRoad {
    pub name: String,
    /// Mapbox road class (motorway, trunk, primary, secondary, tertiary,
    /// street, service, path, …).
    pub class: String,
    /// `bridge` / `tunnel` / `none`.
    pub structure: String,
    /// Drawn width, metres — derived from the class.
    pub width: f64,
    /// Centre line, world metres.
    pub points: Vec<[f64; 2]>,
}

impl ExtractedRoad {
    /// Per-class carriageway widths, metres — what the class means on the
    /// ground in Dar es Salaam (two lanes of Sam Nujoma is wider than a lane
    /// of Mikocheni A service road).
    pub fn width_for_class(class: &str) -> f64 {
        match class {
            "motorway" | "trunk" => 22.0,
            "primary" | "motorway_link" | "trunk_link" => 16.0,
            "secondary" | "primary_link" => 12.0,
            "tertiary" | "secondary_link" => 9.0,
            "street" | "residential" | "unclassified" | "tertiary_link" => 7.0,
            "service" | "track" => 4.5,
            "pedestrian" | "footway" | "path" | "steps" | "sidewalk" => 2.0,
            _ => 6.0,
        }
    }
}

/// Everything pulled out of a set of tiles, already in world metres.
#[derive(Debug, Clone, Default)]
pub struct ExtractedMap {
    pub buildings: Vec<ExtractedBuilding>,
    pub roads: Vec<ExtractedRoad>,
    pub ground: Vec<GroundArea>,
}

/// Decode one MVT buffer and append its features to `out`.
pub fn parse_tile(
    data: &[u8],
    tile_x: i32,
    tile_y: i32,
    zoom: u32,
    origin_lat: f64,
    origin_lon: f64,
    out: &mut ExtractedMap,
) -> Result<()> {
    let tile = Tile::decode(data)?;
    let (tlat1, tlon1) = mercator::tile_to_lat_lon(tile_x, tile_y, zoom);
    let (tlat2, tlon2) = mercator::tile_to_lat_lon(tile_x + 1, tile_y + 1, zoom);
    let th_lat = tlat1 - tlat2;
    let tw_lon = tlon2 - tlon1;

    // Tile-local 0..1 → world metres.
    let to_world = |fx: f64, fy: f64| -> [f64; 2] {
        let lat = tlat1 - fy * th_lat;
        let lon = tlon1 + fx * tw_lon;
        let (wx, wy) = mercator::geo_to_world(lat, lon, origin_lat, origin_lon);
        [wx, wy]
    };

    for layer in &tile.layers {
        let keys: Vec<&str> = layer.keys.iter().map(|s| s.as_str()).collect();
        let name = layer.name.as_str();

        for feature in &layer.features {
            let tags = tag_map(&keys, layer, feature);
            match name {
                "building" => {
                    if feature.r#type != Some(tile::GeomType::Polygon as i32) {
                        continue;
                    }
                    let height = fnum(&tags, &["height", "render_height"]).unwrap_or(3.0).max(1.0);
                    let min_h = fnum(&tags, &["min_height"]).unwrap_or(0.0);
                    for ring in decode_polygon(&feature.geometry) {
                        if ring.len() < 4 {
                            continue;
                        }
                        // to world metres first, then measure — the area floor
                        // is in m² and a tile-fraction ring is 0..1
                        let world: Vec<[f64; 2]> = ring.iter().map(|p| to_world(p[0], p[1])).collect();
                        let area: f64 = world
                            .windows(2)
                            .map(|w| w[0][0] * w[1][1] - w[1][0] * w[0][1])
                            .sum::<f64>()
                            .abs()
                            * 0.5;
                        if area < 9.0 {
                            continue;
                        }
                        out.buildings.push(ExtractedBuilding {
                            osm_id: feature.id.unwrap_or(0),
                            height,
                            min_height: min_h,
                            footprint: world,
                        });
                    }
                }
                "road" => {
                    if feature.r#type != Some(tile::GeomType::Linestring as i32) {
                        continue;
                    }
                    let class = tags.get("class").map(|s| s.as_str()).unwrap_or("street");
                    let structure = tags.get("structure").map(|s| s.as_str()).unwrap_or("none");
                    if matches!(class, "sidewalk" | "steps") {
                        continue;
                    }
                    let name = tags.get("name").cloned().unwrap_or_default();
                    let lines = decode_lines(&feature.geometry);
                    for pts in lines {
                        if pts.len() < 2 {
                            continue;
                        }
                        let world: Vec<[f64; 2]> = pts.iter().map(|p| to_world(p[0], p[1])).collect();
                        let width = ExtractedRoad::width_for_class(class);
                        out.roads.push(ExtractedRoad {
                            name: name.clone(),
                            class: class.to_string(),
                            structure: structure.to_string(),
                            width,
                            points: world,
                        });
                    }
                }
                "water" => {
                    if feature.r#type != Some(tile::GeomType::Polygon as i32) {
                        continue;
                    }
                    for ring in decode_polygon(&feature.geometry) {
                        if ring.len() < 4 {
                            continue;
                        }
                        let world: Vec<[f64; 2]> = ring.iter().map(|p| to_world(p[0], p[1])).collect();
                        let mut a = GroundArea::new(world, GroundCover::Water);
                        a.name = "Water".to_string();
                        out.ground.push(a);
                    }
                }
                "landcover" | "landuse" | "park" => {
                    if feature.r#type != Some(tile::GeomType::Polygon as i32) {
                        continue;
                    }
                    let class = tags.get("class").map(|s| s.as_str()).unwrap_or("");
                    let cover = match (name, class) {
                        (_, "wood") | (_, "forest") | (_, "scrub") => Some(GroundCover::Vegetation),
                        (_, "grass") | ("park", _) | (_, "recreation_ground") => Some(GroundCover::Grass),
                        (_, "sand") => Some(GroundCover::Sand),
                        (_, "farmland") | (_, "bare") => Some(GroundCover::Bare),
                        (_, "rock") => Some(GroundCover::Rock),
                        (_, "wetland") => Some(GroundCover::Water),
                        _ => None,
                    };
                    let Some(cover) = cover else { continue };
                    for ring in decode_polygon(&feature.geometry) {
                        if ring.len() < 4 {
                            continue;
                        }
                        let world: Vec<[f64; 2]> = ring.iter().map(|p| to_world(p[0], p[1])).collect();
                        let mut a = GroundArea::new(world, cover);
                        a.name = class.to_string();
                        out.ground.push(a);
                    }
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn tag_map(keys: &[&str], layer: &tile::Layer, feature: &tile::Feature) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for w in feature.tags.chunks(2) {
        if let (Some(&ki), Some(&vi)) = (w.first(), w.get(1)) {
            if let (Some(k), Some(v)) = (keys.get(ki as usize), layer.values.get(vi as usize)) {
                let s = if let Some(s) = &v.string_value {
                    s.clone()
                } else if let Some(f) = v.float_value {
                    format!("{f}")
                } else if let Some(d) = v.double_value {
                    format!("{d}")
                } else if let Some(i) = v.int_value {
                    format!("{i}")
                } else if let Some(u) = v.uint_value {
                    format!("{u}")
                } else if let Some(b) = v.bool_value {
                    format!("{b}")
                } else {
                    continue;
                };
                map.insert((*k).to_string(), s);
            }
        }
    }
    map
}

fn fnum(tags: &std::collections::HashMap<String, String>, keys: &[&str]) -> Option<f32> {
    keys.iter().find_map(|k| tags.get(*k)?.parse::<f32>().ok())
}

// ── geometry command decoding ───────────────────────────────────────────────

fn decode_zigzag(value: u32) -> i32 {
    ((value >> 1) as i32) ^ (-((value & 1) as i32))
}

/// Decode polygon geometry into rings in tile-fraction coordinates (0..1).
fn decode_polygon(geometry: &[u32]) -> Vec<Vec<[f64; 2]>> {
    let mut rings: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut cx = 0_i32;
    let mut cy = 0_i32;
    let mut iter = geometry.iter();

    while let Some(&command_id) = iter.next() {
        let command = command_id & 0x7;
        let count = (command_id >> 3) as usize;
        match command {
            1 => {
                // MoveTo — starts a new ring
                for _ in 0..count {
                    let (Some(&rx), Some(&ry)) = (iter.next(), iter.next()) else { return rings };
                    cx += decode_zigzag(rx);
                    cy += decode_zigzag(ry);
                    rings.push(vec![tile_point(cx, cy)]);
                }
            }
            2 => {
                // LineTo — extend the current ring
                let Some(ring) = rings.last_mut() else { continue };
                for _ in 0..count {
                    let (Some(&rx), Some(&ry)) = (iter.next(), iter.next()) else { return rings };
                    cx += decode_zigzag(rx);
                    cy += decode_zigzag(ry);
                    ring.push(tile_point(cx, cy));
                }
            }
            7 => {
                // ClosePath
                if let Some(ring) = rings.last_mut() {
                    if ring.len() >= 3 {
                        let first = ring[0];
                        ring.push(first);
                    }
                }
            }
            _ => {}
        }
    }
    rings.retain(|r| r.len() >= 4);
    rings
}

/// Decode linestring geometry into polylines in tile-fraction coordinates.
fn decode_lines(geometry: &[u32]) -> Vec<Vec<[f64; 2]>> {
    let mut lines: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut cx = 0_i32;
    let mut cy = 0_i32;
    let mut iter = geometry.iter();

    while let Some(&command_id) = iter.next() {
        let command = command_id & 0x7;
        let count = (command_id >> 3) as usize;
        match command {
            1 => {
                for _ in 0..count {
                    let (Some(&rx), Some(&ry)) = (iter.next(), iter.next()) else { return lines };
                    cx += decode_zigzag(rx);
                    cy += decode_zigzag(ry);
                    lines.push(vec![tile_point(cx, cy)]);
                }
            }
            2 => {
                let Some(line) = lines.last_mut() else { continue };
                for _ in 0..count {
                    let (Some(&rx), Some(&ry)) = (iter.next(), iter.next()) else { return lines };
                    cx += decode_zigzag(rx);
                    cy += decode_zigzag(ry);
                    line.push(tile_point(cx, cy));
                }
            }
            _ => {}
        }
    }
    lines
}

fn tile_point(x: i32, y: i32) -> [f64; 2] {
    [x as f64 / 4096.0, y as f64 / 4096.0]
}

/// Decompress a response body if gzip.
pub fn decompress_if_gzip(bytes: &[u8]) -> Vec<u8> {
    if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        use std::io::Read;
        let mut decoder = flate2::read::GzDecoder::new(bytes);
        let mut out = Vec::new();
        if decoder.read_to_end(&mut out).is_ok() {
            return out;
        }
    }
    bytes.to_vec()
}

/// Debug helper: layer names + feature counts of an MVT buffer.
pub fn tile_debug(data: &[u8]) -> Result<Vec<(String, usize)>> {
    let tile = Tile::decode(data)?;
    let mut out = Vec::new();
    for layer in &tile.layers {
        out.push((layer.name.clone(), layer.features.len()));
    }
    Ok(out)
}
