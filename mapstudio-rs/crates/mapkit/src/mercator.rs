//! Web-Mercator tile math and the lat/lon ↔ local-metres transform.
//!
//! Every map layer — raster tiles, extracted vector buildings, drawn roads —
//! lands on **one ground plane**: local metres, `x` east and `y` north, around
//! a scene origin. z stays up. Because all layers go through the same two
//! functions, a satellite tile and a building decoded from an MVT line up
//! pixel-for-pixel, which is the whole point of a map reference.

/// Mean earth radius used by Web Mercator (the spherical model), metres.
pub const EARTH_RADIUS: f64 = 6_378_137.0;
/// Ground size of one tile at zoom 0, metres.
pub const TILE0_SIZE: f64 = 2.0 * std::f64::consts::PI * EARTH_RADIUS;

/// Where a raster background can come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TileStyle {
    None,
    /// OSM raster tiles — no key needed, tile-usage-policy friendly UA required.
    Osm,
    /// Mapbox streets raster (256px), needs the access token.
    MapboxStreets,
    /// Mapbox satellite raster, needs the access token.
    MapboxSatellite,
}

impl TileStyle {
    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Osm => "OSM",
            Self::MapboxStreets => "Mapbox Streets",
            Self::MapboxSatellite => "Mapbox Satellite",
        }
    }

    /// URL of one 256px raster tile.
    pub fn tile_url(self, z: u32, x: i32, y: i32, token: &str) -> Option<String> {
        match self {
            Self::None => None,
            Self::Osm => Some(format!("https://tile.openstreetmap.org/{z}/{x}/{y}.png")),
            Self::MapboxStreets => Some(format!(
                "https://api.mapbox.com/styles/v1/mapbox/streets-v12/tiles/256/{z}/{x}/{y}?access_token={token}"
            )),
            Self::MapboxSatellite => Some(format!(
                "https://api.mapbox.com/v4/mapbox.satellite/{z}/{x}/{y}.jpg90?access_token={token}"
            )),
        }
    }
}

/// URL of one Mapbox vector tile (`mapbox-streets-v8`).
pub fn vector_tile_url(z: u32, x: i32, y: i32, token: &str) -> String {
    format!(
        "https://api.mapbox.com/v4/mapbox.mapbox-streets-v8/{z}/{x}/{y}.mvt?access_token={token}"
    )
}

/// The bundled demo token (same one the mapbox-3d-builder shipped with) so the
/// app starts loading Dar es Salaam immediately. `MAPBOX_ACCESS_TOKEN` wins.
pub const DEFAULT_ACCESS_TOKEN: &str =
    "pk.eyJ1IjoiYm9sdHVzZXIiLCJhIjoiY21kZDBzbmE4MDM4czJqcXV1OHo1YzY2ZSJ9.922Yb_-Fs0xY48TZ0BwJ0Q";

/// lat/lon → integer tile at `zoom` (floor).
pub fn lat_lon_to_tile(lat: f64, lon: f64, zoom: u32) -> (i32, i32) {
    let n = (1u32 << zoom) as f64;
    let x = ((lon + 180.0) / 360.0 * n).floor() as i32;
    let lat_rad = lat.to_radians();
    let y = ((1.0 - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / std::f64::consts::PI) / 2.0 * n)
        .floor() as i32;
    (x, y)
}

/// Tile index → lat/lon of its **north-west corner**.
pub fn tile_to_lat_lon(x: i32, y: i32, zoom: u32) -> (f64, f64) {
    tile_frac_to_lat_lon(x as f64, y as f64, zoom)
}

/// lat/lon of a FRACTIONAL tile coordinate — the shared ground-plane anchor.
///
/// Inverse spherical mercator: `lat = atan(sinh(π(1 − 2y/n)))`. The π has to
/// be *inside* the sinh — the common `(1-2y/n).sinh()` typo drops every
/// latitude to within a few degrees of the equator (the mapbox-3d-builder
/// shipped with exactly that bug, which is why its camera kept drifting).
pub fn tile_frac_to_lat_lon(x: f64, y: f64, zoom: u32) -> (f64, f64) {
    let n = (1u32 << zoom) as f64;
    let lon = x / n * 360.0 - 180.0;
    let lat = (std::f64::consts::PI * (1.0 - 2.0 * y / n))
        .sinh()
        .atan()
        .to_degrees();
    (lat, lon)
}

/// Local MetresPerTick — the scale between mercator Y and metres, used by the
/// inverse transform. (Exposed for tests.)
pub fn mercator_scale(lat_deg: f64) -> f64 {
    lat_deg.to_radians().cos()
}

/// lat/lon → local metres around an origin. `x` east, `y` north.
///
/// Same projection the mapbox-3d-builder used (scaled mercator Y, not plain
/// equirectangular), so scenes saved by it keep their geometry.
pub fn geo_to_world(lat: f64, lon: f64, origin_lat: f64, origin_lon: f64) -> (f64, f64) {
    let d_lon = (lon - origin_lon).to_radians();
    let lat1 = origin_lat.to_radians();
    let lat2 = lat.to_radians();

    let x = d_lon * EARTH_RADIUS * lat1.cos();
    let y = ((lat2.tan() + 1.0 / lat2.cos()).ln() - (lat1.tan() + 1.0 / lat1.cos()).ln())
        * EARTH_RADIUS;
    (x, y)
}

/// Local metres → lat/lon, the inverse of [`geo_to_world`].
pub fn world_to_geo(wx: f64, wy: f64, origin_lat: f64, origin_lon: f64) -> (f64, f64) {
    let lat1 = origin_lat.to_radians();
    let lon = origin_lon + (wx / (EARTH_RADIUS * lat1.cos())).to_degrees();
    let merc_y = wy / EARTH_RADIUS;
    let lat = (merc_y + (lat1.tan() + 1.0 / lat1.cos()).ln()).sinh().atan().to_degrees();
    (lat, lon)
}

/// World-metre bounding box of one raster/vector tile around an origin.
pub fn tile_bounds(x: i32, y: i32, zoom: u32, origin_lat: f64, origin_lon: f64)
    -> ([f64; 2], [f64; 2])
{
    let (lat1, lon1) = tile_to_lat_lon(x, y, zoom);
    let (lat2, lon2) = tile_to_lat_lon(x + 1, y + 1, zoom);
    let (wx1, wy1) = geo_to_world(lat1, lon1, origin_lat, origin_lon);
    let (wx2, wy2) = geo_to_world(lat2, lon2, origin_lat, origin_lon);
    ([wx1, wy1], [wx2, wy2])
}

/// Ground size of one tile at `zoom`, metres (at the origin latitude).
pub fn tile_ground_size(zoom: u32, origin_lat: f64) -> f64 {
    TILE0_SIZE * origin_lat.to_radians().cos() / (1u32 << zoom) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn sinza_tiles_round_trip() {
        // Sinza ward, Kinondoni — Dar es Salaam.
        let (lat, lon) = (-6.7766, 39.2113);
        let (x, y) = lat_lon_to_tile(lat, lon, 15);
        assert_eq!((x, y), (19953, 17002), "Sinza z15 tile");
        // the point must fall inside the tile: compare against the centre
        let (lat2, lon2) = tile_frac_to_lat_lon(x as f64 + 0.5, y as f64 + 0.5, 15);
        assert!(
            (lat - lat2).abs() < 0.0055 && (lon - lon2).abs() < 0.0109,
            "sinza not in tile: {lat},{lon} vs centre {lat2},{lon2}"
        );
    }

    #[test]
    fn world_round_trip_is_loss_free() {
        let (o_lat, o_lon) = (-6.78, 39.21);
        let (lat, lon) = (-6.77, 39.22);
        let (wx, wy) = geo_to_world(lat, lon, o_lat, o_lon);
        let (lat2, lon2) = world_to_geo(wx, wy, o_lat, o_lon);
        assert!(close(lat, lat2) && close(lon, lon2));
    }

    #[test]
    fn metres_are_metres() {
        // one degree of longitude at the equator ≈ 111.32 km
        let (x, _) = geo_to_world(0.0, 1.0, 0.0, 0.0);
        assert!((x - 111_319.49).abs() < 1.0);
    }
}
