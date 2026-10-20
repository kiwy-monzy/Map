use anyhow::Result;
use bytes::Bytes;
use flate2::read::GzDecoder;
use std::io::Read;

const MAPBOX_VECTORTILE_URL: &str = "https://api.mapbox.com/v4/mapbox.mapbox-streets-v8/{z}/{x}/{y}.mvt";

/// Hardcoded default token so the app starts loading Dar es Salaam right away.
pub const DEFAULT_ACCESS_TOKEN: &str =
    "pk.eyJ1IjoiYm9sdHVzZXIiLCJhIjoiY21kZDBzbmE4MDM4czJqcXV1OHo1YzY2ZSJ9.922Yb_-Fs0xY48TZ0BwJ0Q";

/// Raster background under the 3D buildings. `Osm` is the same tile source the
/// galileo map stack uses, so a galileo layer can be swapped in 1:1 later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackgroundStyle {
    None,
    MapboxStreets,
    MapboxSatellite,
    OsmGalileo,
}

impl BackgroundStyle {
    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "None",
            Self::MapboxStreets => "Mapbox Streets",
            Self::MapboxSatellite => "Mapbox Satellite",
            Self::OsmGalileo => "OSM (galileo source)",
        }
    }
}

pub struct MapboxClient {
    access_token: String,
    client: reqwest::blocking::Client,
}

impl MapboxClient {
    pub fn new(access_token: String) -> Self {
        Self {
            access_token,
            client: reqwest::blocking::Client::builder()
                // OSM tile policy requires an identifying user agent.
                .user_agent("galileo-mapbox-3d-builder/0.1")
                .build()
                .expect("http client"),
        }
    }

    pub fn fetch_vector_tile(&self, z: u32, x: i32, y: i32) -> Result<Bytes> {
        let url = format!(
            "{}?access_token={}",
            MAPBOX_VECTORTILE_URL
                .replace("{z}", &z.to_string())
                .replace("{x}", &x.to_string())
                .replace("{y}", &y.to_string()),
            self.access_token
        );

        let response = self.client.get(&url).send()?;
        let status = response.status();
        let bytes = response.bytes()?;
        if !status.is_success() {
            anyhow::bail!("HTTP {} ({} bytes)", status, bytes.len());
        }
        let decoded = decompress_if_gzip(&bytes);
        Ok(decoded)
    }

    /// One 256px raster background tile (png/jpeg bytes).
    pub fn fetch_raster_tile(&self, style: BackgroundStyle, z: u32, x: i32, y: i32) -> Result<Bytes> {
        let url = match style {
            BackgroundStyle::None => anyhow::bail!("no background style"),
            BackgroundStyle::MapboxStreets => format!(
                "https://api.mapbox.com/styles/v1/mapbox/streets-v12/tiles/256/{z}/{x}/{y}?access_token={}",
                self.access_token
            ),
            BackgroundStyle::MapboxSatellite => format!(
                "https://api.mapbox.com/v4/mapbox.satellite/{z}/{x}/{y}.jpg90?access_token={}",
                self.access_token
            ),
            BackgroundStyle::OsmGalileo => format!("https://tile.openstreetmap.org/{z}/{x}/{y}.png"),
        };
        let response = self.client.get(&url).send()?;
        let status = response.status();
        let bytes = response.bytes()?;
        if !status.is_success() {
            anyhow::bail!("HTTP {} ({} bytes)", status, bytes.len());
        }
        Ok(bytes)
    }
}

fn decompress_if_gzip(bytes: &Bytes) -> Bytes {
    if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        let mut decoder = GzDecoder::new(bytes.as_ref());
        let mut decoded = Vec::new();
        if decoder.read_to_end(&mut decoded).is_ok() {
            return Bytes::from(decoded);
        }
    }
    bytes.clone()
}

pub fn lat_lon_to_tile(lat: f64, lon: f64, zoom: u32) -> (i32, i32) {
    let n = (1u32 << zoom) as f64;
    let x = ((lon + 180.0) / 360.0 * n) as i32;
    let lat_rad = lat.to_radians();
    let y = ((1.0 - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / std::f64::consts::PI) / 2.0 * n) as i32;
    (x, y)
}

pub fn tile_to_lat_lon(x: i32, y: i32, zoom: u32) -> (f64, f64) {
    let n = (1u32 << zoom) as f64;
    let lon = x as f64 / n * 360.0 - 180.0;
    let lat = std::f64::consts::PI * (1.0 - 2.0 * y as f64 / n).sinh().atan() * 180.0 / std::f64::consts::PI;
    (lat, lon)
}

/// Lat/lon of a FRACTIONAL tile coordinate (e.g. x=1234.25) — used to place
/// the corners/grid of raster background tiles on the ground plane.
pub fn tile_frac_to_lat_lon(x: f64, y: f64, zoom: u32) -> (f64, f64) {
    let n = (1u32 << zoom) as f64;
    let lon = x / n * 360.0 - 180.0;
    // Same inversion the building/tile-border code uses, so the raster
    // background lines up exactly with the extruded buildings.
    let lat = std::f64::consts::PI * (1.0 - 2.0 * y / n).sinh().atan() * 180.0
        / std::f64::consts::PI;
    (lat, lon)
}

pub fn geo_to_world(lat: f64, lon: f64, origin_lat: f64, origin_lon: f64) -> (f32, f32) {
    let earth_radius = 6378137.0_f64;
    let d_lon = (lon - origin_lon).to_radians();
    let lat1 = origin_lat.to_radians();
    let lat2 = lat.to_radians();

    let x = d_lon * earth_radius * lat1.cos();
    let y = (lat2.tan() + 1.0 / lat2.cos()).ln() -
            (lat1.tan() + 1.0 / lat1.cos()).ln();
    let y = y * earth_radius;

    (x as f32, y as f32)
}

pub fn world_to_geo(wx: f32, wy: f32, origin_lat: f64, origin_lon: f64) -> (f64, f64) {
    let earth_radius = 6378137.0_f64;
    let lat1 = origin_lat.to_radians();

    let lon = origin_lon + (wx as f64 / (earth_radius * lat1.cos())).to_degrees();
    let merc_y = wy as f64 / earth_radius;
    let lat = (merc_y + (lat1.tan() + 1.0 / lat1.cos()).ln()).sinh().atan().to_degrees();

    (lat, lon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dar_es_salaam_coords() {
        let lat = -6.7924;
        let lon = 39.2083;
        let zoom = 15;
        
        println!("Testing Dar es Salaam: lat={}, lon={}, zoom={}", lat, lon, zoom);
        
        // Test lat_lon_to_tile
        let (tx, ty) = lat_lon_to_tile(lat, lon, zoom);
        println!("lat_lon_to_tile: tile=({}, {})", tx, ty);
        
        // Test tile_to_lat_lon (should get back approximately the same)
        let (lat2, lon2) = tile_to_lat_lon(tx, ty, zoom);
        println!("tile_to_lat_lon: lat={:.5}, lon={:.5}", lat2, lon2);
        
        // Test geo_to_world with origin at Dar es Salaam
        let (wx, wy) = geo_to_world(lat, lon, lat, lon);
        println!("geo_to_world(origin): world=({}, {})", wx, wy);
        
        // Test world_to_geo with origin at Dar es Salaam
        let (lat3, lon3) = world_to_geo(0.0, 0.0, lat, lon);
        println!("world_to_geo(0,0): lat={:.5}, lon={:.5}", lat3, lon3);
        
        // Test the problematic case: camera at (0,0,0) with origin at Dar es Salaam
        let (cam_lat, cam_lon) = world_to_geo(0.0, 0.0, lat, lon);
        println!("camera_geo at target=0: lat={:.5}, lon={:.5}", cam_lat, cam_lon);
        
        // Test tile coordinate for camera_geo result
        let (ctx, cty) = lat_lon_to_tile(cam_lat, cam_lon, zoom);
        println!("camera_geo tile: ({}, {})", ctx, cty);
        
        // Test a point near the equator (where buildings are appearing)
        let eq_lat = -2.17;
        let eq_lon = 39.20;
        let (eq_tx, eq_ty) = lat_lon_to_tile(eq_lat, eq_lon, zoom);
        println!("Equator tile: ({}, {})", eq_tx, eq_ty);
        let (eq_lat2, eq_lon2) = tile_to_lat_lon(eq_tx, eq_ty, zoom);
        println!("Equator tile center: lat={:.5}, lon={:.5}", eq_lat2, eq_lon2);
    }
}
