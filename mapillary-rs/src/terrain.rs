//! Baked AWS terrain: Terrarium DEM tiles stored once, reused offline.
//!
//!mirrors the `mapmap-engine` approach (`map2d/terrain.rs` there):
//! - Terrarium PNGs (`R*256 + G + B/256 − 32768`) are **baked** to disk once
//!   (`assets/terrain/`) and never re-downloaded — the renderer works offline.
//! - Contours are rasterized into **one transparent overlay texture** instead
//!   of thousands of vector polylines: a pixel is tinted when its elevation
//!   level differs from its right/down neighbour (their exact test), with a
//!   hypsometric green→brown tint, sea skipped, and an `inside(lon, lat)`
//!   clip callback (they clip to the national boundary).
//! - One shared decode path ([`decode_terrarium`]) so cached tiles, live
//!   fetches and the overlay can never disagree on heights.
//!
//! Difference from theirs: this overlay keeps major contours brighter +
//! thicker (2px stamp) since a baked PNG is also our export path, and the
//! caller gets min/max back for legends.

use crate::error::{Error, Result};

/// Terrarium tile URL (AWS Open Data `elevation-tiles-prod`).
pub fn terrarium_url(z: u8, x: u32, y: u32) -> String {
    format!("https://s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png")
}

/// THE shared Terrarium decode. Every consumer must go through here.
pub fn decode_terrarium(r: u8, g: u8, b: u8) -> f32 {
    r as f32 * 256.0 + g as f32 + b as f32 / 256.0 - 32768.0
}

/// Anything at/below this is ocean/void: skipped by contours and stats.
pub const SEA_CUT_M: f32 = -1000.0;

/// A baked tile block: merged elevation grid + its slippy origin.
#[derive(Debug, Clone)]
pub struct BakedDem {
    /// Row-major elevations, metres.
    pub grid: Vec<f32>,
    /// Grid width in posts.
    pub gw: usize,
    /// Grid height in posts.
    pub gh: usize,
    /// Slippy origin tile (x0, y0) and zoom.
    pub origin: (u32, u32),
    /// Zoom of the source tiles.
    pub zoom: u8,
    /// Min/max over valid (non-sea) posts.
    pub min_m: f32,
    /// Min/max over valid (non-sea) posts.
    pub max_m: f32,
}

impl BakedDem {
    /// Merge cached (or freshly fetched) Terrarium PNGs covering `bbox`
    /// into one grid. Tiles are cached under `cache_dir` as
    /// `terrarium_{z}_{x}_{y}.png` — bake once, offline afterwards.
    pub fn bake(
        http: &crate::http::Client,
        bbox: (f64, f64, f64, f64),
        zoom: u8,
        cache_dir: &std::path::Path,
    ) -> Result<Self> {
        let (w, s, e, n) = bbox;
        let n_tiles = 2f64.powi(zoom as i32);
        let mut x0 = ((w + 180.0) / 360.0 * n_tiles).floor() as i32;
        let mut x1 = ((e + 180.0) / 360.0 * n_tiles).floor() as i32;
        let y_of = |lat: f64| {
            let r = lat.to_radians();
            ((1.0 - (r.tan() + 1.0 / r.cos()).ln() / std::f64::consts::PI) / 2.0 * n_tiles).floor()
                as i32
        };
        let (mut y0, mut y1) = (y_of(n), y_of(s));
        if x1 < x0 {
            std::mem::swap(&mut x0, &mut x1);
        }
        if y1 < y0 {
            std::mem::swap(&mut y0, &mut y1);
        }
        std::fs::create_dir_all(cache_dir)?;
        let (gw, gh) = ((x1 - x0 + 1) as usize * 256, (y1 - y0 + 1) as usize * 256);
        let mut grid = vec![f32::NAN; gw * gh];
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let cache = cache_dir.join(format!("terrarium_{zoom}_{tx}_{ty}.png"));
                if !cache.exists() {
                    let bytes = http
                        .get(terrarium_url(zoom, tx as u32, ty as u32))
                        .send()?
                        .bytes()?
                        .to_vec();
                    std::fs::write(&cache, &bytes)?;
                }
                let tile = image::open(&cache)
                    .map_err(|e| Error::Image(e.to_string()))?
                    .to_rgb8();
                for py in 0..256u32 {
                    for px in 0..256u32 {
                        let p = tile.get_pixel(px, py);
                        grid[((ty - y0) as usize * 256 + py as usize) * gw
                            + (tx - x0) as usize * 256
                            + px as usize] = decode_terrarium(p[0], p[1], p[2]);
                    }
                }
            }
        }
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for v in &grid {
            if v.is_finite() && *v > SEA_CUT_M {
                lo = lo.min(*v);
                hi = hi.max(*v);
            }
        }
        Ok(Self { grid, gw, gh, origin: (x0 as u32, y0 as u32), zoom, min_m: lo, max_m: hi })
    }

    /// Post (i, j) → lon/lat.
    pub fn post_lonlat(&self, i: usize, j: usize) -> (f64, f64) {
        let n = 2f64.powi(self.zoom as i32);
        let lon = (self.origin.0 as f64 + i as f64 / 256.0) / n * 360.0 - 180.0;
        let t = std::f64::consts::PI
            * (1.0 - 2.0 * (self.origin.1 as f64 + j as f64 / 256.0) / n);
        (lon, t.sinh().atan().to_degrees())
    }

    /// Geographic bounds `[lon_w, lat_s, lon_e, lat_n]` of the block.
    pub fn bounds(&self) -> [f64; 4] {
        let (wl, nl) = self.post_lonlat(0, 0);
        let (el, sl) = self.post_lonlat(self.gw - 1, self.gh - 1);
        [wl, sl, el, nl]
    }

    /// Bilinear height query (their `ElevationSource::height_m`, bilinear
    /// instead of nearest so cameras/placements don't stair-step).
    pub fn height_m(&self, lon: f64, lat: f64) -> f32 {
        let n = 2f64.powi(self.zoom as i32);
        let fx = (lon + 180.0) / 360.0 * n - self.origin.0 as f64;
        let lr = lat.to_radians();
        let fy = (1.0 - (lr.tan() + 1.0 / lr.cos()).ln() / std::f64::consts::PI) * 0.5 * n
            - self.origin.1 as f64;
        let (fx, fy) = (fx * 256.0, fy * 256.0);
        let (x0, y0) = (fx.floor() as isize, fy.floor() as isize);
        let (tx, ty) = (fx - x0 as f64, fy - y0 as f64);
        let at = |x: isize, y: isize| -> f32 {
            if x < 0 || y < 0 || x >= self.gw as isize || y >= self.gh as isize {
                return f32::NAN;
            }
            self.grid[y as usize * self.gw + x as usize]
        };
        let (a, b, c, d) = (at(x0, y0), at(x0 + 1, y0), at(x0, y0 + 1), at(x0 + 1, y0 + 1));
        if [a, b, c, d].iter().any(|v| !v.is_finite() || *v <= SEA_CUT_M) {
            return f32::NAN;
        }
        (a * (1.0 - tx) as f32 + b * tx as f32) * (1.0 - ty) as f32
            + (c * (1.0 - tx) as f32 + d * tx as f32) * ty as f32
    }

    /// Rasterize contours into one transparent overlay image at grid
    /// resolution: a pixel is tinted when its level differs from its
    /// right/down neighbour (their test), hypsometric green→brown tint,
    /// sea skipped, `inside` clips (they pass the national boundary).
    /// Major levels get full alpha + a 2px stamp; minors get low alpha.
    pub fn contour_overlay(
        &self,
        minor_iv: f64,
        major_iv: f64,
        inside: impl Fn(f64, f64) -> bool,
    ) -> image::RgbaImage {
        let (gw, gh) = (self.gw, self.gh);
        let mut out = image::RgbaImage::new(gw as u32, gh as u32);
        let level = |e: f32, iv: f64| (e as f64 / iv).floor() as i32;
        for j in 0..gh {
            for i in 0..gw {
                let e = self.grid[j * gw + i];
                if !e.is_finite() || e <= 0.5 {
                    continue; // no contours over the sea (their rule)
                }
                let er = if i + 1 < gw { self.grid[j * gw + i + 1] } else { e };
                let ed = if j + 1 < gh { self.grid[(j + 1) * gw + i] } else { e };
                let minor_hit =
                    level(e, minor_iv) != level(er, minor_iv) || level(e, minor_iv) != level(ed, minor_iv);
                let major_hit =
                    level(e, major_iv) != level(er, major_iv) || level(e, major_iv) != level(ed, major_iv);
                if !minor_hit && !major_hit {
                    continue;
                }
                let (lon, lat) = self.post_lonlat(i, j);
                if !inside(lon, lat) {
                    continue;
                }
                // Hypsometric tint: low = soft green, high = brown (theirs).
                let t = (e / 3000.0).clamp(0.0, 1.0);
                let (r, g, b) = (
                    (110.0 + 90.0 * t) as u8,
                    (120.0 - 40.0 * t) as u8,
                    (80.0 - 40.0 * t) as u8,
                );
                if major_hit {
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        if i + dx < gw && j + dy < gh {
                            out.put_pixel((i + dx) as u32, (j + dy) as u32, image::Rgba([r, g, b, 200]));
                        }
                    }
                } else {
                    out.put_pixel(i as u32, j as u32, image::Rgba([r, g, b, 110]));
                }
            }
        }
        out
    }
}
