//! The map scene — drawn ways, parcels, ground cover and extracted map data
//! on one mercator ground plane, serialisable and GeoJSON-exportable.

use serde::{Deserialize, Serialize};

use crate::ground::GroundArea;
use crate::mercator;
use crate::model::Road;
use crate::mvt::ExtractedMap;
use crate::parcel::Parcel;

/// A complete map scene: everything the 2D plan and the 3D view draw.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapScene {
    /// Scene name ("Sinza Ward", "Mikocheni B"…).
    pub name: String,
    /// Ground-plane origin, degrees.
    pub origin_lat: f64,
    pub origin_lon: f64,
    /// Roads / railways / bridges drawn in the editor.
    pub roads: Vec<Road>,
    /// Property lines traced on the map reference.
    pub parcels: Vec<Parcel>,
    /// Drawn ground cover (water, vegetation, paved…).
    pub ground: Vec<GroundArea>,
    /// Buildings pulled out of the vector tiles, world metres.
    pub extracted: ExtractedMapData,
}

/// serde-friendly wrapper for [`ExtractedMap`] (which is plain data already).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedMapData {
    pub building_count: usize,
    #[serde(default)]
    pub buildings: Vec<ExtractedBuildingData>,
    #[serde(default)]
    pub roads: Vec<ExtractedRoadData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedBuildingData {
    pub osm_id: u64,
    pub height: f32,
    pub min_height: f32,
    pub footprint: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedRoadData {
    pub name: String,
    pub class: String,
    pub structure: String,
    pub width: f64,
    pub points: Vec<[f64; 2]>,
}

impl MapScene {
    pub fn new(name: impl Into<String>, origin_lat: f64, origin_lon: f64) -> Self {
        Self {
            name: name.into(),
            origin_lat,
            origin_lon,
            roads: Vec::new(),
            parcels: Vec::new(),
            ground: Vec::new(),
            extracted: ExtractedMapData::default(),
        }
    }

    /// Fold an extraction (from [`crate::mvt`] / [`crate::tiles`]) into the
    /// scene, converting to the serde data types.
    pub fn merge_extraction(&mut self, ex: &ExtractedMap) {
        self.extracted.building_count = ex.buildings.len();
        for b in &ex.buildings {
            self.extracted.buildings.push(ExtractedBuildingData {
                osm_id: b.osm_id,
                height: b.height,
                min_height: b.min_height,
                footprint: b.footprint.clone(),
            });
        }
        for r in &ex.roads {
            self.extracted.roads.push(ExtractedRoadData {
                name: r.name.clone(),
                class: r.class.clone(),
                structure: r.structure.clone(),
                width: r.width,
                points: r.points.clone(),
            });
        }
        // ground cover from the map merges straight in
        self.ground.extend(ex.ground.iter().cloned());
    }

    /// Save to JSON.
    pub fn save_json(&self, path: impl AsRef<std::path::Path>) -> anyhow::Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    /// Load from JSON.
    pub fn load_json(path: impl AsRef<std::path::Path>) -> anyhow::Result<Self> {
        let json = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&json)?)
    }

    /// GeoJSON export: parcels as polygons (with labels), drawn roads as
    /// lines, extracted roads as lines, building footprints as polygons.
    pub fn to_geojson(&self) -> serde_json::Value {
        use serde_json::json;

        let mut features = Vec::new();

        let to_latlon = |p: &[f64; 2]| -> serde_json::Value {
            let (lat, lon) = mercator::world_to_geo(p[0], p[1], self.origin_lat, self.origin_lon);
            json!([lon, lat])
        };

        for parcel in &self.parcels {
            let mut ring: Vec<_> = parcel.points.iter().map(to_latlon).collect();
            ring.push(ring[0].clone());
            features.push(json!({
                "type": "Feature",
                "properties": {
                    "kind": "parcel",
                    "label": parcel.label,
                    "reference": parcel.reference,
                    "area_m2": parcel.area_abs(),
                },
                "geometry": { "type": "Polygon", "coordinates": [ring] },
            }));
        }

        for road in &self.roads {
            features.push(json!({
                "type": "Feature",
                "properties": {
                    "kind": if road.is_rail() { "railway" } else { "road" },
                    "width": road.width,
                    "lanes": road.lane_count,
                    "surface": road.surface.label(),
                },
                "geometry": {
                    "type": "LineString",
                    "coordinates": road.points.iter().map(to_latlon).collect::<Vec<_>>(),
                },
            }));
        }

        for road in &self.extracted.roads {
            features.push(json!({
                "type": "Feature",
                "properties": { "kind": "osm_road", "class": road.class, "name": road.name },
                "geometry": {
                    "type": "LineString",
                    "coordinates": road.points.iter().map(to_latlon).collect::<Vec<_>>(),
                },
            }));
        }

        for b in &self.extracted.buildings {
            let mut ring: Vec<_> = b.footprint.iter().map(to_latlon).collect();
            ring.push(ring[0].clone());
            features.push(json!({
                "type": "Feature",
                "properties": { "kind": "building", "height": b.height, "osm_id": b.osm_id },
                "geometry": { "type": "Polygon", "coordinates": [ring] },
            }));
        }

        json!({
            "type": "FeatureCollection",
            "name": self.name,
            "crs": { "type": "name", "properties": { "name": "EPSG:4326" } },
            "features": features,
        })
    }

    pub fn save_geojson(&self, path: impl AsRef<std::path::Path>) -> anyhow::Result<()> {
        std::fs::write(path, serde_json::to_string_pretty(&self.to_geojson())?)?;
        Ok(())
    }
}
