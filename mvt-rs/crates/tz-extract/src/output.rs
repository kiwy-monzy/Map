use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use log::info;
use rusqlite::{params, Connection};
use safetensors::tensor::TensorView;
use safetensors::Dtype;

use crate::model::*;
use crate::wkb;

pub fn write_admin_sqlite(path: &Path, admins: &[AdminNode]) -> Result<()> {
    info!("Writing admin.sqlite ({} rows)...", admins.len());
    if path.exists() {
        std::fs::remove_file(path).ok();
    }
    let mut conn = Connection::open(path).context("opening admin.sqlite")?;
    conn.execute_batch(
        r#"
        PRAGMA journal_mode=OFF;
        PRAGMA synchronous=OFF;
        CREATE TABLE admin (
            osm_id      INTEGER PRIMARY KEY,
            parent_id   INTEGER,
            admin_level INTEGER NOT NULL,
            name        TEXT NOT NULL,
            name_en     TEXT,
            name_sw     TEXT,
            min_lon REAL, min_lat REAL, max_lon REAL, max_lat REAL,
            geom_wkb    BLOB
        );
        CREATE INDEX idx_admin_parent ON admin(parent_id);
        CREATE INDEX idx_admin_level  ON admin(admin_level);
        CREATE INDEX idx_admin_name   ON admin(name);
        "#,
    )?;

    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO admin (osm_id, parent_id, admin_level, name, name_en, name_sw,
                                min_lon, min_lat, max_lon, max_lat, geom_wkb)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        )?;
        for a in admins {
            let geom = if a.rings.is_empty() {
                Vec::new()
            } else {
                wkb::polygon(&a.rings)
            };
            stmt.execute(params![
                a.osm_id,
                a.parent_osm_id,
                a.admin_level,
                a.name,
                a.name_en,
                a.name_sw,
                a.bbox.min_lon,
                a.bbox.min_lat,
                a.bbox.max_lon,
                a.bbox.max_lat,
                geom,
            ])?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn write_roads_sqlite(path: &Path, roads: &[Road]) -> Result<()> {
    info!("Writing roads.sqlite ({} rows)...", roads.len());
    if path.exists() {
        std::fs::remove_file(path).ok();
    }
    let mut conn = Connection::open(path).context("opening roads.sqlite")?;
    conn.execute_batch(
        r#"
        PRAGMA journal_mode=OFF;
        PRAGMA synchronous=OFF;
        CREATE TABLE roads (
            osm_id        INTEGER PRIMARY KEY,
            highway_type  TEXT NOT NULL,
            name          TEXT,
            admin_id      INTEGER,
            min_lon REAL, min_lat REAL, max_lon REAL, max_lat REAL,
            geom_wkb      BLOB NOT NULL,
            tags_json     TEXT
        );
        CREATE INDEX idx_roads_type     ON roads(highway_type);
        CREATE INDEX idx_roads_admin    ON roads(admin_id);
        CREATE INDEX idx_roads_name     ON roads(name);
        CREATE INDEX idx_roads_bbox     ON roads(min_lon, min_lat, max_lon, max_lat);
        "#,
    )?;

    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO roads (osm_id, highway_type, name, admin_id,
                                min_lon, min_lat, max_lon, max_lat, geom_wkb, tags_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        )?;
        for r in roads {
            let bb = crate::extract::line_bbox(&r.coords);
            let geom = wkb::linestring(&r.coords);
            let tags_json = serde_json::to_string(&r.tags).unwrap_or_else(|_| "{}".into());
            stmt.execute(params![
                r.osm_id,
                r.highway_type,
                r.name,
                r.admin_osm_id,
                bb.min_lon,
                bb.min_lat,
                bb.max_lon,
                bb.max_lat,
                geom,
                tags_json,
            ])?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn write_buildings_sqlite(path: &Path, buildings: &[Building]) -> Result<()> {
    info!("Writing buildings.sqlite ({} rows)...", buildings.len());
    if path.exists() {
        std::fs::remove_file(path).ok();
    }
    let mut conn = Connection::open(path).context("opening buildings.sqlite")?;
    conn.execute_batch(
        r#"
        PRAGMA journal_mode=OFF;
        PRAGMA synchronous=OFF;
        CREATE TABLE buildings (
            osm_id        INTEGER PRIMARY KEY,
            building_type TEXT NOT NULL,
            name          TEXT,
            admin_id      INTEGER,
            min_lon REAL, min_lat REAL, max_lon REAL, max_lat REAL,
            geom_wkb      BLOB NOT NULL,
            tags_json     TEXT
        );
        CREATE INDEX idx_buildings_type  ON buildings(building_type);
        CREATE INDEX idx_buildings_admin ON buildings(admin_id);
        CREATE INDEX idx_buildings_bbox  ON buildings(min_lon, min_lat, max_lon, max_lat);
        "#,
    )?;

    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO buildings (osm_id, building_type, name, admin_id,
                                    min_lon, min_lat, max_lon, max_lat, geom_wkb, tags_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        )?;
        for b in buildings {
            let bb = crate::extract::line_bbox(&b.ring);
            let geom = wkb::polygon(std::slice::from_ref(&b.ring));
            let tags_json = serde_json::to_string(&b.tags).unwrap_or_else(|_| "{}".into());
            stmt.execute(params![
                b.osm_id,
                b.building_type,
                b.name,
                b.admin_osm_id,
                bb.min_lon,
                bb.min_lat,
                bb.max_lon,
                bb.max_lat,
                geom,
                tags_json,
            ])?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn write_bundle_bin(path: &Path, bundle: &Bundle) -> Result<()> {
    info!("Writing bundle.bin...");
    let bytes = bincode::serialize(bundle)?;
    std::fs::write(path, bytes)?;
    Ok(())
}

/// Write a safetensors file with summary counts as tensors.
/// This is purely a convenience for downstream candle/ML pipelines that want
/// to ingest the same data — geometries themselves are too large/variable to
/// store as tensors, so we store counts and id arrays.
pub fn write_bundle_safetensors(path: &Path, bundle: &Bundle) -> Result<()> {
    info!("Writing bundle.safetensors...");

    let admin_levels: Vec<i32> = {
        let mut v: Vec<_> = bundle.counts.admin_by_level.iter().collect();
        v.sort_by_key(|(k, _)| **k);
        v.into_iter().map(|(k, _)| *k).collect()
    };
    let admin_counts: Vec<i64> = admin_levels
        .iter()
        .map(|l| bundle.counts.admin_by_level[l] as i64)
        .collect();

    let road_type_counts: Vec<i64> = bundle
        .road_types
        .iter()
        .map(|t| *bundle.counts.roads_by_type.get(t).unwrap_or(&0) as i64)
        .collect();
    let building_type_counts: Vec<i64> = bundle
        .building_types
        .iter()
        .map(|t| *bundle.counts.buildings_by_type.get(t).unwrap_or(&0) as i64)
        .collect();

    // Build raw little-endian byte buffers for each tensor.
    let admin_levels_bytes: Vec<u8> = admin_levels
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let admin_counts_bytes: Vec<u8> = admin_counts
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let road_type_counts_bytes: Vec<u8> = road_type_counts
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let building_type_counts_bytes: Vec<u8> = building_type_counts
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let totals_bytes: Vec<u8> = [
        bundle.counts.admin as i64,
        bundle.counts.roads as i64,
        bundle.counts.buildings as i64,
    ]
    .iter()
    .flat_map(|v| v.to_le_bytes())
    .collect();

    let tensors: Vec<(String, TensorView)> = vec![
        (
            "admin_levels".into(),
            TensorView::new(Dtype::I32, vec![admin_levels.len()], &admin_levels_bytes)?,
        ),
        (
            "admin_counts_per_level".into(),
            TensorView::new(Dtype::I64, vec![admin_counts.len()], &admin_counts_bytes)?,
        ),
        (
            "road_type_counts".into(),
            TensorView::new(Dtype::I64, vec![road_type_counts.len()], &road_type_counts_bytes)?,
        ),
        (
            "building_type_counts".into(),
            TensorView::new(
                Dtype::I64,
                vec![building_type_counts.len()],
                &building_type_counts_bytes,
            )?,
        ),
        (
            "totals".into(),
            TensorView::new(Dtype::I64, vec![3], &totals_bytes)?,
        ),
    ];

    // Metadata stores the string vocab (road types, building types) so the
    // tensor indices map back to OSM tag values.
    let mut meta: HashMap<String, String> = HashMap::new();
    meta.insert("road_types".into(), bundle.road_types.join(","));
    meta.insert("building_types".into(), bundle.building_types.join(","));
    meta.insert(
        "totals_layout".into(),
        "admin,roads,buildings".into(),
    );

    let bytes = safetensors::serialize(tensors, &Some(meta))?;
    std::fs::write(path, bytes)?;
    Ok(())
}
