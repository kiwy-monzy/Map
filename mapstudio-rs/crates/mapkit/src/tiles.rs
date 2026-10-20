//! Shiftable raster map tiles — the mercator background property lines are
//! traced over — plus the vector-tile and raster fetcher with a disk cache.
//!
//! The background is *shiftable* in the app sense: the tile grid moves with
//! the mercator ground plane, so panning the view shifts the tiles while the
//! drawn content (property lines, roads, parcels) stays pinned to the world —
//! the map is a reference sheet under the drawing, not the drawing itself.

use anyhow::{anyhow, Result};
use std::collections::HashMap;
use std::sync::Arc;
use std::path::PathBuf;
use std::sync::Mutex;

use crate::mercator::{self, TileStyle};

/// Blocking tile fetcher: raster backgrounds and Mapbox vector tiles, cached
/// on disk under `cache_dir` so re-panning is instant and offline-friendly.
#[derive(Clone)]
pub struct TileClient {
    pub access_token: String,
    client: reqwest::blocking::Client,
    cache_dir: PathBuf,
    /// in-memory decoded rasters keyed by (z, x, y)
    memory: Arc<Mutex<HashMap<(u32, i32, i32), TileImage>>>,
}

/// One decoded raster tile.
#[derive(Debug, Clone)]
pub struct TileImage {
    pub width: u32,
    pub height: u32,
    /// RGBA8, row-major.
    pub pixels: Vec<u8>,
}

impl TileClient {
    pub fn new(access_token: impl Into<String>, cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            access_token: access_token.into(),
            client: reqwest::blocking::Client::builder()
                // OSM tile policy requires an identifying user agent.
                .user_agent("mapmap-studio/0.2 (aedifex mapkit)")
                .build()
                .expect("http client"),
            cache_dir: cache_dir.into(),
            memory: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    fn cache_path(&self, style: &str, z: u32, x: i32, y: i32) -> PathBuf {
        self.cache_dir.join(format!("{style}_{z}_{x}_{y}.bin"))
    }

    /// Fetch one raw tile body (cache → network). Vector tiles are
    /// decompressed; rasters are returned as the server sent them.
    pub fn fetch_raw(&self, style: &str, url: String) -> Result<Vec<u8>> {
        let mut key = format!("{style}");
        // cheap: embed the url hash in the key
        let h = fnv1a(url.as_bytes());
        key.push_str(&format!("_{h:016x}"));

        let path = self.cache_path(&key, 0, 0, 0);
        if let Ok(bytes) = std::fs::read(&path) {
            return Ok(bytes);
        }
        let response = self.client.get(&url).send()?;
        let status = response.status();
        let bytes = response.bytes()?;
        if !status.is_success() {
            return Err(anyhow!("HTTP {status} for {url}"));
        }
        let mut data = bytes.to_vec();
        if style == "vector" || data.starts_with(&[0x1f, 0x8b]) {
            data = crate::mvt::decompress_if_gzip(&data);
        }
        let _ = std::fs::create_dir_all(&self.cache_dir);
        let _ = std::fs::write(&path, &data);
        Ok(data)
    }

    /// Fetch + decode one vector tile, appending its extraction to `out`.
    pub fn fetch_vector(
        &self,
        z: u32,
        x: i32,
        y: i32,
        origin_lat: f64,
        origin_lon: f64,
        out: &mut crate::mvt::ExtractedMap,
    ) -> Result<()> {
        let url = mercator::vector_tile_url(z, x, y, &self.access_token);
        let body = self.fetch_raw("vector", url)?;
        crate::mvt::parse_tile(&body, x, y, z, origin_lat, origin_lon, out)
    }

    /// Fetch + decode one raster tile as RGBA8 (memory + disk cached).
    pub fn fetch_raster(&self, style: TileStyle, z: u32, x: i32, y: i32) -> Result<TileImage> {
        if let Some(hit) = self.memory.lock().unwrap().get(&(z, x, y)) {
            return Ok(hit.clone());
        }
        let token = &self.access_token;
        let url = style
            .tile_url(z, x, y, token)
            .ok_or_else(|| anyhow!("no background style"))?;
        let bytes = self.fetch_raw("raster", url)?;
        let img = decode_rgba(&bytes)?;
        self.memory
            .lock()
            .unwrap()
            .insert((z, x, y), img.clone());
        Ok(img)
    }
}

/// Decode PNG or JPEG bytes into flat RGBA8.
pub fn decode_rgba(bytes: &[u8]) -> Result<TileImage> {
    let img = image::load_from_memory(bytes)?;
    let rgba = img.to_rgba8();
    Ok(TileImage {
        width: rgba.width(),
        height: rgba.height(),
        pixels: rgba.into_raw(),
    })
}

fn fnv1a(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in data {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
