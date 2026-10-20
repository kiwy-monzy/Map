use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// One administrative unit (Region, District, Ward, Village, Street-as-area, etc.)
/// Built from an OSM relation with boundary=administrative.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminNode {
    pub osm_id: i64,
    pub admin_level: i32,
    pub name: String,
    pub name_en: Option<String>,
    pub name_sw: Option<String>,
    pub parent_osm_id: Option<i64>,
    pub bbox: Bbox,
    /// Outer ring ways for the polygon (already assembled in pass 4).
    /// Each ring is a vector of (lon, lat).
    pub rings: Vec<Vec<(f64, f64)>>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct Bbox {
    pub min_lon: f64,
    pub min_lat: f64,
    pub max_lon: f64,
    pub max_lat: f64,
}

impl Bbox {
    pub fn empty() -> Self {
        Self {
            min_lon: f64::MAX,
            min_lat: f64::MAX,
            max_lon: f64::MIN,
            max_lat: f64::MIN,
        }
    }

    pub fn expand(&mut self, lon: f64, lat: f64) {
        if lon < self.min_lon { self.min_lon = lon; }
        if lat < self.min_lat { self.min_lat = lat; }
        if lon > self.max_lon { self.max_lon = lon; }
        if lat > self.max_lat { self.max_lat = lat; }
    }

    pub fn contains_point(&self, lon: f64, lat: f64) -> bool {
        lon >= self.min_lon && lon <= self.max_lon && lat >= self.min_lat && lat <= self.max_lat
    }

    pub fn contains_bbox(&self, other: &Bbox) -> bool {
        self.min_lon <= other.min_lon
            && self.min_lat <= other.min_lat
            && self.max_lon >= other.max_lon
            && self.max_lat >= other.max_lat
    }

    pub fn area(&self) -> f64 {
        (self.max_lon - self.min_lon).max(0.0) * (self.max_lat - self.min_lat).max(0.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Road {
    pub osm_id: i64,
    pub highway_type: String,
    pub name: Option<String>,
    pub admin_osm_id: Option<i64>,
    pub coords: Vec<(f64, f64)>, // lon,lat polyline
    /// All raw OSM tags (lanes, surface, maxspeed, oneway, ref, ...).
    pub tags: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Building {
    pub osm_id: i64,
    pub building_type: String,
    pub name: Option<String>,
    pub admin_osm_id: Option<i64>,
    /// Closed ring (first == last)
    pub ring: Vec<(f64, f64)>,
    pub tags: HashMap<String, String>,
}

/// Compact tree view (no geometry) for fast Tauri sidebar load.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeNode {
    pub osm_id: i64,
    pub admin_level: i32,
    pub name: String,
    pub bbox: Bbox,
    pub children: Vec<TreeNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bundle {
    pub tree: Vec<TreeNode>, // roots = lowest admin_level (country / region)
    pub road_types: Vec<String>,
    pub building_types: Vec<String>,
    pub counts: BundleCounts,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BundleCounts {
    pub admin: usize,
    pub roads: usize,
    pub buildings: usize,
    pub roads_by_type: HashMap<String, usize>,
    pub buildings_by_type: HashMap<String, usize>,
    pub admin_by_level: HashMap<i32, usize>,
}
