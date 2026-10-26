//! Web-Mercator tile math: XYZ tile → lat/lon bbox.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bbox {
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

const MAX_LAT: f64 = 85.0511;

/// Bbox of one XYZ tile (lon/lat degrees).
pub fn tile_bbox(z: u8, x: u32, y: u32) -> Bbox {
    let n = (1u64 << z) as f64;
    // Clamp the *tile index*, not the edges: the southern edge of a tile is
    // at y + 1, and clamping that value would collapse the bottom row of the
    // world onto the northern edge.
    let y = (y as f64).clamp(0.0, n - 1.0);
    let x = (x as f64).clamp(0.0, n - 1.0);
    let west = x / n * 360.0 - 180.0;
    let east = (x + 1.0) / n * 360.0 - 180.0;
    let lat = |yv: f64| -> f64 {
        let lin = std::f64::consts::PI * (1.0 - 2.0 * yv / n);
        lin.sinh().atan().to_degrees()
    };
    Bbox {
        west,
        south: lat(y + 1.0),
        east,
        north: lat(y),
    }
}

/// Expand a bbox by `deg` degrees on every side (clamped to Mercator bounds).
pub fn expand(b: Bbox, deg: f64) -> Bbox {
    Bbox {
        west: b.west - deg,
        east: b.east + deg,
        south: (b.south - deg).max(-MAX_LAT),
        north: (b.north + deg).min(MAX_LAT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn z0_covers_world() {
        let b = tile_bbox(0, 0, 0);
        assert!((b.west - -180.0).abs() < 1e-9);
        assert!((b.east - 180.0).abs() < 1e-9);
        assert!(b.north > 85.0 - 0.01 && b.south < -85.0 + 0.01);
    }

    #[test]
    fn dar_es_salaam_tile() {
        // z15 x19951 y17002 — a tile vendored in mapbox-3d-builder (Dar es Salaam)
        let b = tile_bbox(15, 19951, 17002);
        assert!((b.west - 39.188_232).abs() < 0.001);
        assert!((b.east - 39.199_219).abs() < 0.001);
        assert!((b.north - -6.773_716).abs() < 0.001);
        assert!((b.south - -6.784_626).abs() < 0.001);
    }

    #[test]
    fn the_southern_edge_of_the_world_is_not_clamped_away() {
        // z0 used to return south == north because the edge was clamped
        let b = tile_bbox(0, 0, 0);
        assert!((b.south - -85.051_129).abs() < 1e-3);
        assert!((b.north - 85.051_129).abs() < 1e-3);
    }

    #[test]
    fn the_bottom_row_reaches_the_southern_limit() {
        let n = 1u64 << 4;
        let b = tile_bbox(4, 0, n as u32 - 1);
        assert!(b.south < -85.0, "south edge was clamped: {b:?}");
    }
}
