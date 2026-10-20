//! Web Mercator tile math (EPSG:3857 / slippy map).

pub const TILE_SIZE: f32 = 256.0;

#[inline]
pub fn lon_to_x(lon: f64, z: u8) -> f64 {
    let n = f64::from(1u32 << z);
    ((lon + 180.0) / 360.0 * n).clamp(0.0, n - 1e-9)
}

#[inline]
pub fn lat_to_y(lat: f64, z: u8) -> f64 {
    let n = f64::from(1u32 << z);
    let lat = lat.clamp(-85.05112878, 85.05112878);
    let rad = lat.to_radians();
    ((1.0 - (rad.tan() + 1.0 / rad.cos()).ln() / std::f64::consts::PI) / 2.0 * n)
        .clamp(0.0, n - 1e-9)
}

#[inline]
pub fn x_to_lon(x: f64, z: u8) -> f64 {
    let n = f64::from(1u32 << z);
    x / n * 360.0 - 180.0
}

#[inline]
pub fn y_to_lat(y: f64, z: u8) -> f64 {
    let n = f64::from(1u32 << z);
    let rad = std::f64::consts::PI * (1.0 - 2.0 * y / n);
    rad.sinh().atan().to_degrees()
}

/// Geographic bounds of a tile.
pub fn tile_bounds(z: u8, x: u32, y: u32) -> (f64, f64, f64, f64) {
    // (west, south, east, north)
    (
        x_to_lon(x as f64, z),
        y_to_lat((y + 1) as f64, z),
        x_to_lon((x + 1) as f64, z),
        y_to_lat(y as f64, z),
    )
}

/// Project lon/lat to pixel coordinates inside a tile (origin top-left).
pub fn project(lon: f64, lat: f64, z: u8, tile_x: u32, tile_y: u32, scale: f32) -> (f32, f32) {
    let px = (lon_to_x(lon, z) - tile_x as f64) * f64::from(TILE_SIZE);
    let py = (lat_to_y(lat, z) - tile_y as f64) * f64::from(TILE_SIZE);
    ((px as f32) * scale, (py as f32) * scale)
}

/// Meters per pixel at a given latitude/zoom (for width scaling sanity).
pub fn meters_per_pixel(lat: f64, z: u8) -> f64 {
    156543.03392 * (lat.to_radians()).cos() / f64::from(1u32 << z)
}
