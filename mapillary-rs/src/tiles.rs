//! Vector tiles: endpoints, tile math, fetching and MVT → GeoJSON decoding.
//!
//! Data lives at zoom 14. Tile URLs look like
//! `https://tiles.mapillary.com/maps/vtp/{tileset}/2/{z}/{x}/{y}?access_token=…`

use crate::error::{Error, Result};
use fast_mvt::{MvtReaderRef, MvtValueRef};
use std::f64::consts::PI;

/// A tile-set endpoint (first path segment after `/maps/vtp/`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tileset {
    /// Image coverage: layers `image` (points), `sequence` (lines), `overview`.
    Coverage,
    /// Vision-corrected coverage positions.
    ComputedCoverage,
    /// Detected objects (street lights, poles, benches…): layer `point`.
    MapFeaturePoints,
    /// Detected traffic signs: layer `traffic_sign`.
    MapFeatureTrafficSigns,
}

impl Tileset {
    /// URL path segment.
    pub fn as_str(self) -> &'static str {
        match self {
            Tileset::Coverage => "mly1_public",
            Tileset::ComputedCoverage => "mly1_computed_public",
            Tileset::MapFeaturePoints => "mly_map_feature_point",
            Tileset::MapFeatureTrafficSigns => "mly_map_feature_traffic_sign",
        }
    }

    /// Expected layer name inside the decoded tile for point-like data.
    pub fn point_layer(self) -> &'static str {
        match self {
            Tileset::Coverage => "image",
            Tileset::ComputedCoverage => "image",
            Tileset::MapFeaturePoints => "point",
            Tileset::MapFeatureTrafficSigns => "traffic_sign",
        }
    }
}

impl std::fmt::Display for Tileset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Slippy-map tile coordinate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tile {
    /// Zoom (Mapillary data: 14).
    pub z: u8,
    /// Column.
    pub x: u32,
    /// Row.
    pub y: u32,
}

/// `lon/lat` → tile, same math as the Python `deg2num` helper.
pub fn deg2num(lat_deg: f64, lon_deg: f64, zoom: u8) -> Tile {
    let n = 2f64.powi(zoom as i32);
    let xtile = ((lon_deg + 180.0) / 360.0 * n) as u32;
    let lat_rad = lat_deg.to_radians();
    let ytile = ((1.0 - lat_rad.tan().asinh() / PI) / 2.0 * n) as u32;
    Tile { z: zoom, x: xtile, y: ytile }
}

/// All z14 tiles intersecting `west,south,east,north` (inclusive).
pub fn tiles_for_bbox(west: f64, south: f64, east: f64, north: f64, zoom: u8) -> Vec<Tile> {
    let ll = deg2num(south, west, zoom);
    let ur = deg2num(north, east, zoom);
    let (x0, x1) = (ll.x.min(ur.x), ll.x.max(ur.x));
    let (y0, y1) = (ll.y.min(ur.y), ll.y.max(ur.y));
    let mut out = Vec::new();
    for x in x0..=x1 {
        for y in y0..=y1 {
            out.push(Tile { z: zoom, x, y });
        }
    }
    out
}

/// A polyline ring in lon/lat space.
pub type Ring = Vec<(f64, f64)>;

/// Stitch unordered OSM ways into chains by exact endpoint matching
/// (ways share node coordinates, so float equality holds).
/// If `close`, each chain is closed into a ring (first point appended);
/// otherwise chains stay open (coastlines, rivers).
pub fn stitch_chains(ways: Vec<Ring>, close: bool) -> Vec<Ring> {
    let mut ways = ways;
    let mut out: Vec<Ring> = Vec::new();
    while let Some(mut chain) = ways.pop() {
        loop {
            if close && chain.first() == chain.last() && chain.len() > 3 {
                break;
            }
            if !close && chain.len() > 100000 {
                break;
            }
            let (first, last) = (chain[0], chain[chain.len() - 1]);
            let mut joined = false;
            for i in (0..ways.len()).rev() {
                let w = &ways[i];
                let (wf, wl) = (w[0], w[w.len() - 1]);
                if wl == last {
                    let mut w = ways.remove(i);
                    w.pop();
                    chain.extend(w.into_iter().rev());
                    joined = true;
                    break;
                } else if wf == last {
                    let mut w = ways.remove(i);
                    w.remove(0);
                    chain.extend(w);
                    joined = true;
                    break;
                } else if wf == first {
                    let mut w = ways.remove(i);
                    w.remove(0);
                    w.extend(chain);
                    chain = w;
                    joined = true;
                    break;
                } else if wl == first {
                    let mut w = ways.remove(i);
                    w.pop();
                    w.extend(chain.into_iter().rev());
                    chain = w.into_iter().rev().collect();
                    joined = true;
                    break;
                }
            }
            if !joined {
                break;
            }
            if chain.len() > 100000 {
                break;
            }
        }
        if close && chain.first() != chain.last() {
            chain.push(chain[0]);
        }
        out.push(chain);
    }
    out
}
/// Tile-space pixel → WGS84, given the layer `extent` (usually 4096).
fn pixel_to_lonlat(z: u8, x: u32, y: u32, extent: f64, px: i32, py: i32) -> (f64, f64) {
    let n = 2f64.powi(z as i32);
    let lon = (x as f64 + px as f64 / extent) / n * 360.0 - 180.0;
    let t = PI * (1.0 - 2.0 * (y as f64 + py as f64 / extent) / n);
    let lat = t.sinh().atan().to_degrees();
    (lon, lat)
}

fn value_to_json(v: MvtValueRef<'_>) -> serde_json::Value {
    match v {
        MvtValueRef::String(s) => serde_json::Value::String(s.to_string()),
        MvtValueRef::Float(f) => serde_json::json!(f),
        MvtValueRef::Double(f) => serde_json::json!(f),
        MvtValueRef::Int(i) => serde_json::json!(i),
        MvtValueRef::UInt(i) => serde_json::json!(i),
        MvtValueRef::SInt(i) => serde_json::json!(i),
        MvtValueRef::Bool(b) => serde_json::Value::Bool(b),
        MvtValueRef::Null => serde_json::Value::Null,
    }
}

fn ring_to_json(ring: &geo_types::LineString<i32>, tile: &Tile, extent: f64) -> Vec<Vec<f64>> {
    ring.0
        .iter()
        .map(|p| {
            let (lon, lat) = pixel_to_lonlat(tile.z, tile.x, tile.y, extent, p.x, p.y);
            vec![lon, lat]
        })
        .collect()
}

/// `geo-types` (i32 tile pixels) → GeoJSON geometry object.
fn geometry_to_json(g: &geo_types::Geometry<i32>, tile: &Tile, extent: f64) -> serde_json::Value {
    use geo_types::Geometry::*;
    match g {
        Point(p) => {
            let (lon, lat) = pixel_to_lonlat(tile.z, tile.x, tile.y, extent, p.x(), p.y());
            serde_json::json!({"type": "Point", "coordinates": [lon, lat]})
        }
        MultiPoint(mp) => {
            let coords: Vec<_> = mp
                .0
                .iter()
                .map(|p| {
                    let (lon, lat) = pixel_to_lonlat(tile.z, tile.x, tile.y, extent, p.x(), p.y());
                    vec![lon, lat]
                })
                .collect();
            serde_json::json!({"type": "MultiPoint", "coordinates": coords})
        }
        LineString(ls) => {
            serde_json::json!({"type": "LineString", "coordinates": ring_to_json(ls, tile, extent)})
        }
        MultiLineString(mls) => {
            let lines: Vec<_> = mls.0.iter().map(|l| ring_to_json(l, tile, extent)).collect();
            serde_json::json!({"type": "MultiLineString", "coordinates": lines})
        }
        Polygon(poly) => {
            let mut rings = vec![ring_to_json(poly.exterior(), tile, extent)];
            for hole in poly.interiors() {
                rings.push(ring_to_json(hole, tile, extent));
            }
            serde_json::json!({"type": "Polygon", "coordinates": rings})
        }
        MultiPolygon(mp) => {
            let polys: Vec<_> = mp
                .0
                .iter()
                .map(|poly| {
                    let mut rings = vec![ring_to_json(poly.exterior(), tile, extent)];
                    for hole in poly.interiors() {
                        rings.push(ring_to_json(hole, tile, extent));
                    }
                    rings
                })
                .collect();
            serde_json::json!({"type": "MultiPolygon", "coordinates": polys})
        }
        GeometryCollection(_) => serde_json::json!({"type": "GeometryCollection", "geometries": []}),
        Rect(_) | Triangle(_) | Line(_) => serde_json::Value::Null,
    }
}

/// Decode raw `.pbf` tile bytes into a GeoJSON `FeatureCollection`.
///
/// Equivalent of the Python `vt_bytes_to_geojson(content, x, y, z)`.
/// Every feature keeps its source tile (`_tile: "z/x/y"`, `_layer`) and all
/// MVT tags in `properties`.
///
/// Two engines: `fast-mvt` (zero-copy, fastest) first; dense tiles can
/// exceed its 32 MiB protobuf element budget, in which case we re-decode
/// with `mvt-reader` (owned model, no such cap).
pub fn tile_bytes_to_geojson(bytes: &[u8], tile: &Tile) -> Result<serde_json::Value> {
    match decode_fast(bytes, tile) {
        Ok(fc) => Ok(fc),
        Err(Error::TileDecode(msg)) if msg.contains("ElementMemoryLimit") => {
            decode_owned(bytes, tile)
        }
        Err(other) => Err(other),
    }
}

/// Fast path: zero-copy `fast-mvt` decode.
fn decode_fast(bytes: &[u8], tile: &Tile) -> Result<serde_json::Value> {
    let reader = MvtReaderRef::new(bytes)
        .map_err(|e| Error::TileDecode(format!("{e:?}")))?;
    let mut features = Vec::new();
    for layer in reader.layers() {
        let extent = layer.extent() as f64;
        for feature in layer.features() {
            let geometry = feature
                .geometry()
                .map_err(|e| Error::TileDecode(format!("{e:?}")))?;
            let mut props = serde_json::Map::new();
            for prop in feature.properties() {
                let (key, value) =
                    prop.map_err(|e| Error::TileDecode(format!("{e:?}")))?;
                props.insert(key.to_string(), value_to_json(value));
            }
            if let Some(id) = feature.id() {
                props.insert("mvt_id".to_string(), serde_json::json!(id));
            }
            props.insert(
                "_tile".to_string(),
                serde_json::Value::String(format!("{}/{}/{}", tile.z, tile.x, tile.y)),
            );
            props.insert(
                "_layer".to_string(),
                serde_json::Value::String(layer.name().to_string()),
            );
            features.push(serde_json::json!({
                "type": "Feature",
                "geometry": geometry_to_json(&geometry, tile, extent),
                "properties": props,
            }));
        }
    }
    Ok(serde_json::json!({"type": "FeatureCollection", "features": features}))
}

/// Fallback path: owned `mvt-reader` decode (no element-memory cap).
/// Same output contract as [`decode_fast`].
fn decode_owned(bytes: &[u8], tile: &Tile) -> Result<serde_json::Value> {
    let reader = mvt_reader::Reader::new(bytes.to_vec())
        .map_err(|e| Error::TileDecode(format!("{e:?}")))?;
    let names = reader
        .get_layer_names()
        .map_err(|e| Error::TileDecode(format!("{e:?}")))?;
    let meta = reader
        .get_layer_metadata()
        .map_err(|e| Error::TileDecode(format!("{e:?}")))?;
    let mut features = Vec::new();
    for (idx, name) in names.iter().enumerate() {
        let extent = meta.get(idx).map(|l| l.extent as f64).unwrap_or(4096.0);
        let feats = reader
            .get_features_as::<i32>(idx)
            .map_err(|e| Error::TileDecode(format!("{e:?}")))?;
        for feat in feats {
            let mut props = serde_json::Map::new();
            if let Some(prop_map) = feat.properties.as_ref() {
                for (key, value) in prop_map {
                    props.insert(key.clone(), owned_value_to_json(value));
                }
            }
            if let Some(id) = feat.id {
                props.insert("mvt_id".to_string(), serde_json::json!(id));
            }
            props.insert(
                "_tile".to_string(),
                serde_json::Value::String(format!("{}/{}/{}", tile.z, tile.x, tile.y)),
            );
            props.insert("_layer".to_string(), serde_json::Value::String(name.clone()));
            features.push(serde_json::json!({
                "type": "Feature",
                "geometry": geometry_to_json(&feat.geometry, tile, extent),
                "properties": props,
            }));
        }
    }
    Ok(serde_json::json!({"type": "FeatureCollection", "features": features}))
}

/// `mvt-reader` tag value → JSON.
fn owned_value_to_json(v: &mvt_reader::feature::Value) -> serde_json::Value {
    match v {
        mvt_reader::feature::Value::String(s) => serde_json::Value::String(s.clone()),
        mvt_reader::feature::Value::Bool(b) => serde_json::Value::Bool(*b),
        mvt_reader::feature::Value::Int(i) => serde_json::json!(*i),
        mvt_reader::feature::Value::UInt(i) => serde_json::json!(*i),
        mvt_reader::feature::Value::SInt(i) => serde_json::json!(*i),
        mvt_reader::feature::Value::Float(f) => serde_json::json!(*f),
        mvt_reader::feature::Value::Double(f) => serde_json::json!(*f),
        mvt_reader::feature::Value::Null => serde_json::Value::Null,
    }
}
