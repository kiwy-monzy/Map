//! OSM extract service — serves MVT tiles + admin tree from the bundle produced
//! by the `tz-extract` companion crate.
//!
//! Expected layout under `osm_extract_dir`:
//!   admin.sqlite
//!   roads.sqlite
//!   buildings.sqlite
//!   bundle.bin           (bincode-serialized tree + counts)
//!   bundle.safetensors   (counts as tensors; not used here)

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use bytes::Bytes;
use salvo::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};
use crate::services::tiles::mvt_encode::MvtEncoder;

// ───────────────────────── State ─────────────────────────

pub struct OsmExtract {
    pub admin_pool: SqlitePool,
    pub roads_pool: SqlitePool,
    pub buildings_pool: SqlitePool,
    pub bundle: Bundle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bbox {
    pub min_lon: f64,
    pub min_lat: f64,
    pub max_lon: f64,
    pub max_lat: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeNode {
    pub osm_id: i64,
    pub admin_level: i32,
    pub name: String,
    pub bbox: Bbox,
    pub children: Vec<TreeNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleCounts {
    pub admin: usize,
    pub roads: usize,
    pub buildings: usize,
    pub roads_by_type: std::collections::HashMap<String, usize>,
    pub buildings_by_type: std::collections::HashMap<String, usize>,
    pub admin_by_level: std::collections::HashMap<i32, usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bundle {
    pub tree: Vec<TreeNode>,
    pub road_types: Vec<String>,
    pub building_types: Vec<String>,
    pub counts: BundleCounts,
}

static OSM: OnceLock<Option<OsmExtract>> = OnceLock::new();

pub fn get_osm_extract() -> Option<&'static OsmExtract> {
    OSM.get().and_then(|o| o.as_ref())
}

pub async fn init_osm_extract(dir: Option<PathBuf>) {
    let initialized = match dir {
        None => {
            tracing::info!("OSM extract: paths.osm_extract is unset in config — /osm/* endpoints will return 503");
            None
        }
        Some(d) => {
            let abs = std::fs::canonicalize(&d).unwrap_or_else(|_| d.clone());
            if !d.exists() {
                tracing::warn!(
                    "OSM extract: configured path '{}' does not exist (resolved to '{}'); /osm/* will return 503. \
                     Run the server from the project root or use an absolute path.",
                    d.display(),
                    abs.display(),
                );
                None
            } else {
                match try_load(&d).await {
                    Ok(x) => {
                        tracing::info!(
                            "OSM extract loaded from {}: {} admin, {} roads, {} buildings",
                            abs.display(),
                            x.bundle.counts.admin,
                            x.bundle.counts.roads,
                            x.bundle.counts.buildings
                        );
                        Some(x)
                    }
                    Err(e) => {
                        tracing::warn!(
                            "OSM extract: found '{}' but failed to load: {}",
                            abs.display(),
                            e
                        );
                        None
                    }
                }
            }
        }
    };
    let _ = OSM.set(initialized);
}

async fn try_load(dir: &Path) -> Result<OsmExtract, Box<dyn std::error::Error + Send + Sync>> {
    let admin_path = dir.join("admin.sqlite");
    let roads_path = dir.join("roads.sqlite");
    let buildings_path = dir.join("buildings.sqlite");
    let bundle_path = dir.join("bundle.bin");

    for p in [&admin_path, &roads_path, &buildings_path, &bundle_path] {
        if !p.exists() {
            return Err(format!("missing: {}", p.display()).into());
        }
    }

    let admin_pool = open_ro(&admin_path).await?;
    let roads_pool = open_ro(&roads_path).await?;
    let buildings_pool = open_ro(&buildings_path).await?;

    let bytes = std::fs::read(&bundle_path)?;
    let bundle: Bundle = bincode::deserialize(&bytes)?;

    Ok(OsmExtract {
        admin_pool,
        roads_pool,
        buildings_pool,
        bundle,
    })
}

async fn open_ro(path: &Path) -> Result<SqlitePool, sqlx::Error> {
    let opts = SqliteConnectOptions::new()
        .filename(path)
        .read_only(true)
        .create_if_missing(false);
    SqlitePoolOptions::new()
        .max_connections(8)
        .connect_with(opts)
        .await
}

// ───────────────────────── Tile geometry ─────────────────────────

fn tile_bounds(x: f64, y: f64, z: f64) -> (f64, f64, f64, f64) {
    let n = std::f64::consts::PI - (2.0 * std::f64::consts::PI * y) / (2.0_f64).powf(z);
    let lat1 = n.sinh().atan().to_degrees();
    let lon1 = x / (2.0_f64).powf(z) * 360.0 - 180.0;

    let n2 = std::f64::consts::PI - (2.0 * std::f64::consts::PI * (y + 1.0)) / (2.0_f64).powf(z);
    let lat2 = n2.sinh().atan().to_degrees();
    let lon2 = (x + 1.0) / (2.0_f64).powf(z) * 360.0 - 180.0;

    (lon1.min(lon2), lat1.min(lat2), lon1.max(lon2), lat1.max(lat2))
}

fn coord_to_tile(lon: f64, lat: f64, min_lon: f64, min_lat: f64, max_lon: f64, max_lat: f64) -> (f64, f64) {
    let tx = (lon - min_lon) / (max_lon - min_lon);
    let ty = (lat - min_lat) / (max_lat - min_lat);
    (tx, 1.0 - ty)
}

// ───────────────────────── WKB decoder ─────────────────────────

#[derive(Debug, Clone)]
pub enum Geom {
    Line(Vec<(f64, f64)>),
    Polygon(Vec<Vec<(f64, f64)>>),
    MultiPolygon(Vec<Vec<Vec<(f64, f64)>>>),
}

fn rd_u32(b: &[u8], i: &mut usize) -> Option<u32> {
    if *i + 4 > b.len() { return None; }
    let v = u32::from_le_bytes(b[*i..*i + 4].try_into().ok()?);
    *i += 4;
    Some(v)
}
fn rd_f64(b: &[u8], i: &mut usize) -> Option<f64> {
    if *i + 8 > b.len() { return None; }
    let v = f64::from_le_bytes(b[*i..*i + 8].try_into().ok()?);
    *i += 8;
    Some(v)
}
fn rd_ring(b: &[u8], i: &mut usize) -> Option<Vec<(f64, f64)>> {
    let n = rd_u32(b, i)? as usize;
    let mut r = Vec::with_capacity(n);
    for _ in 0..n {
        let x = rd_f64(b, i)?;
        let y = rd_f64(b, i)?;
        r.push((x, y));
    }
    Some(r)
}
pub fn decode_wkb(b: &[u8]) -> Option<Geom> {
    if b.len() < 5 || b[0] != 1 { return None; }
    let mut i = 1usize;
    let typ = rd_u32(b, &mut i)?;
    match typ {
        2 => Some(Geom::Line(rd_ring(b, &mut i)?)),
        3 => {
            let nr = rd_u32(b, &mut i)? as usize;
            let mut rings = Vec::with_capacity(nr);
            for _ in 0..nr {
                rings.push(rd_ring(b, &mut i)?);
            }
            Some(Geom::Polygon(rings))
        }
        6 => {
            let np = rd_u32(b, &mut i)? as usize;
            let mut polys = Vec::with_capacity(np);
            for _ in 0..np {
                // nested polygon — re-read header
                if i >= b.len() || b[i] != 1 { return None; }
                i += 1;
                let _ = rd_u32(b, &mut i)?;
                let nr = rd_u32(b, &mut i)? as usize;
                let mut rings = Vec::with_capacity(nr);
                for _ in 0..nr {
                    rings.push(rd_ring(b, &mut i)?);
                }
                polys.push(rings);
            }
            Some(Geom::MultiPolygon(polys))
        }
        _ => None,
    }
}

// ───────────────────────── Tile queries ─────────────────────────

fn admin_descendants(tree: &[TreeNode], target: i64, out: &mut Vec<i64>) -> bool {
    for n in tree {
        if n.osm_id == target {
            collect_subtree(n, out);
            return true;
        }
        if admin_descendants(&n.children, target, out) {
            return true;
        }
    }
    false
}
fn collect_subtree(n: &TreeNode, out: &mut Vec<i64>) {
    out.push(n.osm_id);
    for c in &n.children {
        collect_subtree(c, out);
    }
}

pub async fn roads_tile(z: u32, x: u32, y: u32, admin_id: Option<i64>) -> AppResult<Bytes> {
    let st = get_osm_extract()
        .ok_or_else(|| AppError::ServiceUnavailable("OSM extract not loaded".into()))?;

    let (min_lon, min_lat, max_lon, max_lat) = tile_bounds(x as f64, y as f64, z as f64);

    let admin_ids: Option<Vec<i64>> = admin_id.map(|id| {
        let mut out = Vec::new();
        let _ = admin_descendants(&st.bundle.tree, id, &mut out);
        if out.is_empty() { vec![id] } else { out }
    });

    let mut sql = String::from(
        "SELECT highway_type, name, geom_wkb FROM roads \
         WHERE NOT (max_lon < ?1 OR min_lon > ?3 OR max_lat < ?2 OR min_lat > ?4)",
    );
    if let Some(ref ids) = admin_ids {
        sql.push_str(" AND admin_id IN (");
        for (i, _) in ids.iter().enumerate() {
            if i > 0 { sql.push(','); }
            sql.push('?');
        }
        sql.push(')');
    }

    let mut q = sqlx::query_as::<_, (String, Option<String>, Vec<u8>)>(sqlx::AssertSqlSafe(sql))
        .bind(min_lon)
        .bind(min_lat)
        .bind(max_lon)
        .bind(max_lat);
    if let Some(ref ids) = admin_ids {
        for id in ids {
            q = q.bind(*id);
        }
    }
    let rows = q.fetch_all(&st.roads_pool).await.map_err(AppError::SQLError)?;

    let mut enc = MvtEncoder::new();
    let mut layer = enc.add_layer("roads", 4096);
    for (hwy, name, wkb) in rows {
        let geom = match decode_wkb(&wkb) { Some(g) => g, None => continue };
        let props: Vec<(String, Value)> = vec![
            ("highway".into(), Value::String(hwy)),
            ("name".into(), name.map(Value::String).unwrap_or(Value::Null)),
        ];
        if let Geom::Line(coords) = geom {
            let tc: Vec<(f64, f64)> = coords
                .iter()
                .map(|&(lo, la)| coord_to_tile(lo, la, min_lon, min_lat, max_lon, max_lat))
                .collect();
            layer.add_linestring_feature(&tc, props);
        }
    }
    enc.commit_layer(layer);
    Ok(enc.encode())
}

pub async fn buildings_tile(z: u32, x: u32, y: u32, admin_id: Option<i64>) -> AppResult<Bytes> {
    let st = get_osm_extract()
        .ok_or_else(|| AppError::ServiceUnavailable("OSM extract not loaded".into()))?;
    let (min_lon, min_lat, max_lon, max_lat) = tile_bounds(x as f64, y as f64, z as f64);

    let admin_ids: Option<Vec<i64>> = admin_id.map(|id| {
        let mut out = Vec::new();
        let _ = admin_descendants(&st.bundle.tree, id, &mut out);
        if out.is_empty() { vec![id] } else { out }
    });

    let mut sql = String::from(
        "SELECT building_type, name, geom_wkb FROM buildings \
         WHERE NOT (max_lon < ?1 OR min_lon > ?3 OR max_lat < ?2 OR min_lat > ?4)",
    );
    if let Some(ref ids) = admin_ids {
        sql.push_str(" AND admin_id IN (");
        for (i, _) in ids.iter().enumerate() {
            if i > 0 { sql.push(','); }
            sql.push('?');
        }
        sql.push(')');
    }

    let mut q = sqlx::query_as::<_, (String, Option<String>, Vec<u8>)>(sqlx::AssertSqlSafe(sql))
        .bind(min_lon)
        .bind(min_lat)
        .bind(max_lon)
        .bind(max_lat);
    if let Some(ref ids) = admin_ids {
        for id in ids { q = q.bind(*id); }
    }
    let rows = q.fetch_all(&st.buildings_pool).await.map_err(AppError::SQLError)?;

    let mut enc = MvtEncoder::new();
    let mut layer = enc.add_layer("buildings", 4096);
    for (bt, name, wkb) in rows {
        let geom = match decode_wkb(&wkb) { Some(g) => g, None => continue };
        let props: Vec<(String, Value)> = vec![
            ("building".into(), Value::String(bt)),
            ("name".into(), name.map(Value::String).unwrap_or(Value::Null)),
        ];
        if let Geom::Polygon(rings) = geom {
            let trings: Vec<Vec<(f64, f64)>> = rings.iter().map(|ring| {
                ring.iter().map(|&(lo, la)|
                    coord_to_tile(lo, la, min_lon, min_lat, max_lon, max_lat)
                ).collect()
            }).collect();
            layer.add_polygon_feature(&trings, props);
        }
    }
    enc.commit_layer(layer);
    Ok(enc.encode())
}

pub async fn admin_tile(z: u32, x: u32, y: u32, admin_id: Option<i64>) -> AppResult<Bytes> {
    let st = get_osm_extract()
        .ok_or_else(|| AppError::ServiceUnavailable("OSM extract not loaded".into()))?;
    let (min_lon, min_lat, max_lon, max_lat) = tile_bounds(x as f64, y as f64, z as f64);

    let mut sql = String::from(
        "SELECT osm_id, admin_level, name, geom_wkb FROM admin \
         WHERE NOT (max_lon < ?1 OR min_lon > ?3 OR max_lat < ?2 OR min_lat > ?4) \
         AND length(geom_wkb) > 0",
    );
    if admin_id.is_some() {
        sql.push_str(" AND osm_id = ?5");
    }

    let mut query = sqlx::query_as::<_, (i64, i32, String, Vec<u8>)>(sqlx::AssertSqlSafe(sql))
        .bind(min_lon).bind(min_lat).bind(max_lon).bind(max_lat)
        ;
    if let Some(id) = admin_id {
        query = query.bind(id);
    }
    let rows = query.fetch_all(&st.admin_pool).await.map_err(AppError::SQLError)?;

    let mut enc = MvtEncoder::new();
    let mut layer = enc.add_layer("admin", 4096);
    for (id, lvl, name, wkb) in rows {
        let geom = match decode_wkb(&wkb) { Some(g) => g, None => continue };
        let props: Vec<(String, Value)> = vec![
            ("osm_id".into(), Value::Number(id.into())),
            ("admin_level".into(), Value::Number(lvl.into())),
            ("name".into(), Value::String(name)),
        ];
        let rings = match geom {
            Geom::Polygon(r) => r,
            Geom::Line(l) => vec![l],
            Geom::MultiPolygon(polys) => {
                for rings in polys {
                    let trings: Vec<Vec<(f64, f64)>> = rings.iter().map(|ring| {
                        ring.iter().map(|&(lo, la)|
                            coord_to_tile(lo, la, min_lon, min_lat, max_lon, max_lat)
                        ).collect()
                    }).collect();
                    layer.add_polygon_feature(&trings, props.clone());
                }
                continue;
            }
        };
        let trings: Vec<Vec<(f64, f64)>> = rings.iter().map(|ring| {
            ring.iter().map(|&(lo, la)|
                coord_to_tile(lo, la, min_lon, min_lat, max_lon, max_lat)
            ).collect()
        }).collect();
        layer.add_polygon_feature(&trings, props);
    }
    enc.commit_layer(layer);
    Ok(enc.encode())
}

// ───────────────────────── HTTP handlers ─────────────────────────

#[handler]
pub async fn tree_json(_req: &mut Request, res: &mut Response) {
    match get_osm_extract() {
        Some(st) => {
            res.render(Json(&st.bundle));
        }
        None => {
            res.status_code(StatusCode::NOT_FOUND);
            res.render(Json(serde_json::json!({"error": "OSM extract not loaded"})));
        }
    }
}

#[handler]
pub async fn roads_tile_handler(req: &mut Request, res: &mut Response) {
    let z: u32 = req.param("z").unwrap_or(0);
    let x: u32 = req.param("x").unwrap_or(0);
    let y: u32 = req.param("y").unwrap_or(0);
    let admin_id: Option<i64> = req.query("admin_id");
    match roads_tile(z, x, y, admin_id).await {
        Ok(b) => {
            res.add_header("Content-Type", "application/x-protobuf", true).ok();
            res.write_body(b).ok();
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": e.to_string()})));
        }
    }
}

#[handler]
pub async fn buildings_tile_handler(req: &mut Request, res: &mut Response) {
    let z: u32 = req.param("z").unwrap_or(0);
    let x: u32 = req.param("x").unwrap_or(0);
    let y: u32 = req.param("y").unwrap_or(0);
    let admin_id: Option<i64> = req.query("admin_id");
    match buildings_tile(z, x, y, admin_id).await {
        Ok(b) => {
            res.add_header("Content-Type", "application/x-protobuf", true).ok();
            res.write_body(b).ok();
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": e.to_string()})));
        }
    }
}

#[handler]
pub async fn admin_tile_handler(req: &mut Request, res: &mut Response) {
    let z: u32 = req.param("z").unwrap_or(0);
    let x: u32 = req.param("x").unwrap_or(0);
    let y: u32 = req.param("y").unwrap_or(0);
    let admin_id: Option<i64> = req.query("admin_id");
    match admin_tile(z, x, y, admin_id).await {
        Ok(b) => {
            res.add_header("Content-Type", "application/x-protobuf", true).ok();
            res.write_body(b).ok();
        }
        Err(e) => {
            res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
            res.render(Json(serde_json::json!({"error": e.to_string()})));
        }
    }
}

pub fn routes() -> Router {
    Router::new()
        .push(Router::with_path("osm/tree.json").get(tree_json))
        .push(Router::with_path("osm/roads/<z>/<x>/<y>.pbf").get(roads_tile_handler))
        .push(Router::with_path("osm/buildings/<z>/<x>/<y>.pbf").get(buildings_tile_handler))
        .push(Router::with_path("osm/admin/<z>/<x>/<y>.pbf").get(admin_tile_handler))
}
