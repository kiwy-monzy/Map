//! Mapbox vector-tile importer.
//!
//! Downloads tiles from a Mapbox tileset (default `mapbox.mapbox-streets-v8`)
//! using the configured API key, decodes the `building` and `road` layers and
//! stores the features as GeoJSON rows in the default SQLite datasource, so
//! they are served back as regular catalog layers (`mapbox_buildings`,
//! `mapbox_roads`) fully under admin control.

use serde_json::{Map, Value, json};
use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};
use crate::{get_mapbox_api_key, get_mapbox_tileset};

// ───────────────────────────── pbf reading ──────────────────────────────────

struct PbfReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> PbfReader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn eof(&self) -> bool {
        self.pos >= self.buf.len()
    }

    fn varint(&mut self) -> AppResult<u64> {
        let mut value: u64 = 0;
        let mut shift = 0;
        loop {
            let byte = *self.buf.get(self.pos).ok_or_else(|| {
                AppError::ValidationError("Unexpected end of vector tile data".to_string())
            })?;
            self.pos += 1;
            value |= ((byte & 0x7F) as u64) << shift;
            if byte & 0x80 == 0 {
                break;
            }
            shift += 7;
            if shift > 63 {
                return Err(AppError::ValidationError("Varint too long".to_string()));
            }
        }
        Ok(value)
    }

    fn tag(&mut self) -> AppResult<(u32, u32)> {
        let v = self.varint()?;
        Ok(((v >> 3) as u32, (v & 0x7) as u32))
    }

    fn bytes(&mut self) -> AppResult<&'a [u8]> {
        let len = self.varint()? as usize;
        let end = self.pos + len;
        if end > self.buf.len() {
            return Err(AppError::ValidationError("Length prefix out of bounds".to_string()));
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn skip(&mut self, wire_type: u32) -> AppResult<()> {
        match wire_type {
            0 => {
                self.varint()?;
            }
            1 => self.pos += 8,
            2 => {
                let len = self.varint()? as usize;
                self.pos += len;
            }
            5 => self.pos += 4,
            _ => {
                return Err(AppError::ValidationError(format!(
                    "Unsupported wire type {wire_type}"
                )));
            }
        }
        Ok(())
    }
}

fn zigzag(v: u64) -> i64 {
    ((v >> 1) as i64) ^ -((v & 1) as i64)
}

// ───────────────────────────── tile decoding ────────────────────────────────

pub struct DecodedFeature {
    pub geom_type: u32, // 1 point, 2 line, 3 polygon
    pub geometry: Vec<Vec<(i64, i64)>>, // rings/lines/point groups in tile coords
    pub properties: Map<String, Value>,
}

pub struct DecodedLayer {
    pub name: String,
    pub extent: u32,
    pub features: Vec<DecodedFeature>,
}

fn decode_value(buf: &[u8]) -> AppResult<Value> {
    let mut r = PbfReader::new(buf);
    let mut out = Value::Null;
    while !r.eof() {
        let (field, wt) = r.tag()?;
        match (field, wt) {
            (1, 2) => out = Value::String(String::from_utf8_lossy(r.bytes()?).to_string()),
            (2, 5) => {
                let b: [u8; 4] = r.buf[r.pos..r.pos + 4].try_into().unwrap();
                r.pos += 4;
                out = json!(f32::from_le_bytes(b) as f64);
            }
            (3, 1) => {
                let b: [u8; 8] = r.buf[r.pos..r.pos + 8].try_into().unwrap();
                r.pos += 8;
                out = json!(f64::from_le_bytes(b));
            }
            (4, 0) => out = json!(r.varint()? as i64),
            (5, 0) => out = json!(r.varint()?),
            (6, 0) => out = json!(zigzag(r.varint()?)),
            (7, 0) => out = json!(r.varint()? != 0),
            (_, wt) => r.skip(wt)?,
        }
    }
    Ok(out)
}

fn decode_geometry(commands: &[u64]) -> Vec<Vec<(i64, i64)>> {
    let mut parts: Vec<Vec<(i64, i64)>> = Vec::new();
    let mut current: Vec<(i64, i64)> = Vec::new();
    let (mut cx, mut cy) = (0i64, 0i64);
    let mut i = 0;
    while i < commands.len() {
        let cmd_int = commands[i];
        i += 1;
        let cmd = cmd_int & 0x7;
        let count = (cmd_int >> 3) as usize;
        match cmd {
            1 => {
                // MoveTo: starts a new part
                for _ in 0..count {
                    if i + 1 >= commands.len() {
                        break;
                    }
                    if !current.is_empty() {
                        parts.push(std::mem::take(&mut current));
                    }
                    cx += zigzag(commands[i]);
                    cy += zigzag(commands[i + 1]);
                    i += 2;
                    current.push((cx, cy));
                }
            }
            2 => {
                for _ in 0..count {
                    if i + 1 >= commands.len() {
                        break;
                    }
                    cx += zigzag(commands[i]);
                    cy += zigzag(commands[i + 1]);
                    i += 2;
                    current.push((cx, cy));
                }
            }
            7 => {
                // ClosePath: repeat first point
                if let Some(&first) = current.first() {
                    current.push(first);
                }
            }
            _ => break,
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

fn decode_layer(buf: &[u8]) -> AppResult<DecodedLayer> {
    let mut r = PbfReader::new(buf);
    let mut name = String::new();
    let mut extent: u32 = 4096;
    let mut keys: Vec<String> = Vec::new();
    let mut values: Vec<Value> = Vec::new();
    let mut raw_features: Vec<&[u8]> = Vec::new();

    while !r.eof() {
        let (field, wt) = r.tag()?;
        match (field, wt) {
            (1, 2) => name = String::from_utf8_lossy(r.bytes()?).to_string(),
            (3, 2) => keys.push(String::from_utf8_lossy(r.bytes()?).to_string()),
            (4, 2) => values.push(decode_value(r.bytes()?)?),
            (5, 0) => extent = r.varint()? as u32,
            (2, 2) => raw_features.push(r.bytes()?),
            (_, wt) => r.skip(wt)?,
        }
    }

    let mut features = Vec::new();
    for fbuf in raw_features {
        let mut fr = PbfReader::new(fbuf);
        let mut geom_type = 0u32;
        let mut tags: Vec<u64> = Vec::new();
        let mut geometry_cmds: Vec<u64> = Vec::new();
        while !fr.eof() {
            let (field, wt) = fr.tag()?;
            match (field, wt) {
                (2, 2) => {
                    let packed = fr.bytes()?;
                    let mut pr = PbfReader::new(packed);
                    while !pr.eof() {
                        tags.push(pr.varint()?);
                    }
                }
                (3, 0) => geom_type = fr.varint()? as u32,
                (4, 2) => {
                    let packed = fr.bytes()?;
                    let mut pr = PbfReader::new(packed);
                    while !pr.eof() {
                        geometry_cmds.push(pr.varint()?);
                    }
                }
                (_, wt) => fr.skip(wt)?,
            }
        }

        let mut properties = Map::new();
        for pair in tags.chunks(2) {
            if pair.len() == 2 {
                let (ki, vi) = (pair[0] as usize, pair[1] as usize);
                if ki < keys.len() && vi < values.len() {
                    properties.insert(keys[ki].clone(), values[vi].clone());
                }
            }
        }

        features.push(DecodedFeature {
            geom_type,
            geometry: decode_geometry(&geometry_cmds),
            properties,
        });
    }

    Ok(DecodedLayer { name, extent, features })
}

pub fn decode_tile(buf: &[u8]) -> AppResult<Vec<DecodedLayer>> {
    let mut r = PbfReader::new(buf);
    let mut layers = Vec::new();
    while !r.eof() {
        let (field, wt) = r.tag()?;
        if field == 3 && wt == 2 {
            layers.push(decode_layer(r.bytes()?)?);
        } else {
            r.skip(wt)?;
        }
    }
    Ok(layers)
}

// ─────────────────────── tile coords → lon/lat GeoJSON ──────────────────────

fn tile_px_to_lonlat(z: u32, x: u32, y: u32, extent: u32, px: i64, py: i64) -> (f64, f64) {
    let n = (1u64 << z) as f64;
    let fx = x as f64 + px as f64 / extent as f64;
    let fy = y as f64 + py as f64 / extent as f64;
    let lon = fx / n * 360.0 - 180.0;
    let lat = (std::f64::consts::PI * (1.0 - 2.0 * fy / n)).sinh().atan().to_degrees();
    (lon, lat)
}

fn ring_signed_area(ring: &[(i64, i64)]) -> i64 {
    let mut area = 0i64;
    for w in ring.windows(2) {
        area += w[0].0 * w[1].1 - w[1].0 * w[0].1;
    }
    area
}

fn part_to_coords(z: u32, x: u32, y: u32, extent: u32, part: &[(i64, i64)]) -> Vec<Value> {
    part.iter()
        .map(|&(px, py)| {
            let (lon, lat) = tile_px_to_lonlat(z, x, y, extent, px, py);
            json!([
                (lon * 1e7).round() / 1e7,
                (lat * 1e7).round() / 1e7
            ])
        })
        .collect()
}

/// Convert a decoded feature to a GeoJSON geometry object in EPSG:4326.
pub fn feature_to_geojson_geometry(
    feature: &DecodedFeature,
    z: u32,
    x: u32,
    y: u32,
    extent: u32,
) -> Option<Value> {
    match feature.geom_type {
        1 => {
            let points: Vec<Value> = feature
                .geometry
                .iter()
                .flat_map(|part| part_to_coords(z, x, y, extent, part))
                .collect();
            match points.len() {
                0 => None,
                1 => Some(json!({"type": "Point", "coordinates": points[0]})),
                _ => Some(json!({"type": "MultiPoint", "coordinates": points})),
            }
        }
        2 => {
            let lines: Vec<Vec<Value>> = feature
                .geometry
                .iter()
                .filter(|p| p.len() >= 2)
                .map(|part| part_to_coords(z, x, y, extent, part))
                .collect();
            match lines.len() {
                0 => None,
                1 => Some(json!({"type": "LineString", "coordinates": lines[0]})),
                _ => Some(json!({"type": "MultiLineString", "coordinates": lines})),
            }
        }
        3 => {
            // Group rings into polygons: a positive-area ring (y-down screen
            // coords, MVT spec exterior winding) starts a new polygon.
            let mut polygons: Vec<Vec<Vec<Value>>> = Vec::new();
            for ring in feature.geometry.iter().filter(|p| p.len() >= 4) {
                let coords = part_to_coords(z, x, y, extent, ring);
                if ring_signed_area(ring) > 0 || polygons.is_empty() {
                    polygons.push(vec![coords]);
                } else if let Some(last) = polygons.last_mut() {
                    last.push(coords);
                }
            }
            match polygons.len() {
                0 => None,
                1 => Some(json!({"type": "Polygon", "coordinates": polygons[0]})),
                _ => Some(json!({"type": "MultiPolygon", "coordinates": polygons})),
            }
        }
        _ => None,
    }
}

// ───────────────────────────── import pipeline ──────────────────────────────

#[derive(Debug, Default, serde::Serialize)]
pub struct ImportReport {
    pub tiles_fetched: usize,
    pub tiles_failed: usize,
    pub buildings: usize,
    pub roads: usize,
}

async fn ensure_import_tables(pool: &SqlitePool) -> AppResult<()> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS mapbox_buildings (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            tile TEXT NOT NULL,
            z INTEGER NOT NULL DEFAULT 0,
            x INTEGER NOT NULL DEFAULT 0,
            y INTEGER NOT NULL DEFAULT 0,
            min_lon REAL NOT NULL DEFAULT 0,
            min_lat REAL NOT NULL DEFAULT 0,
            max_lon REAL NOT NULL DEFAULT 0,
            max_lat REAL NOT NULL DEFAULT 0,
            height REAL,
            min_height REAL,
            building_type TEXT,
            underground TEXT,
            geom TEXT NOT NULL
        )",
    )
    .execute(pool)
    .await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_mapbox_buildings_tile ON mapbox_buildings(tile)")
        .execute(pool)
        .await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_mapbox_buildings_zxy ON mapbox_buildings(z, x, y)")
        .execute(pool)
        .await?;
    sqlx::query(
        "CREATE VIRTUAL TABLE IF NOT EXISTS mapbox_buildings_rtree USING rtree(
            id, minx, maxx, miny, maxy
        )",
    )
    .execute(pool)
    .await?;

    sqlx::query(
        "CREATE TABLE IF NOT EXISTS mapbox_roads (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            tile TEXT NOT NULL,
            z INTEGER NOT NULL DEFAULT 0,
            x INTEGER NOT NULL DEFAULT 0,
            y INTEGER NOT NULL DEFAULT 0,
            min_lon REAL NOT NULL DEFAULT 0,
            min_lat REAL NOT NULL DEFAULT 0,
            max_lon REAL NOT NULL DEFAULT 0,
            max_lat REAL NOT NULL DEFAULT 0,
            class TEXT,
            name TEXT,
            oneway TEXT,
            structure TEXT,
            geom TEXT NOT NULL
        )",
    )
    .execute(pool)
    .await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_mapbox_roads_tile ON mapbox_roads(tile)")
        .execute(pool)
        .await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_mapbox_roads_zxy ON mapbox_roads(z, x, y)")
        .execute(pool)
        .await?;
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_mapbox_roads_class ON mapbox_roads(class)")
        .execute(pool)
        .await?;
    sqlx::query(
        "CREATE VIRTUAL TABLE IF NOT EXISTS mapbox_roads_rtree USING rtree(
            id, minx, maxx, miny, maxy
        )",
    )
    .execute(pool)
    .await?;
    Ok(())
}

/// Walk a GeoJSON geometry and return (min_lon, min_lat, max_lon, max_lat).
fn geojson_bbox(geom: &Value) -> Option<(f64, f64, f64, f64)> {
    fn walk(v: &Value, b: &mut Option<(f64, f64, f64, f64)>) {
        if let Some(arr) = v.as_array() {
            // Leaf coord: [lon, lat] (numbers).
            if arr.len() >= 2 && arr[0].is_number() && arr[1].is_number() {
                let lon = arr[0].as_f64().unwrap_or(0.0);
                let lat = arr[1].as_f64().unwrap_or(0.0);
                *b = Some(match *b {
                    None => (lon, lat, lon, lat),
                    Some((mnx, mny, mxx, mxy)) => (mnx.min(lon), mny.min(lat), mxx.max(lon), mxy.max(lat)),
                });
                return;
            }
            for item in arr {
                walk(item, b);
            }
        }
    }
    let coords = geom.get("coordinates")?;
    let mut b: Option<(f64, f64, f64, f64)> = None;
    walk(coords, &mut b);
    b
}

fn lonlat_to_tile(lat: f64, lon: f64, zoom: u32) -> (u32, u32) {
    let n = (1u64 << zoom) as f64;
    let x = ((lon + 180.0) / 360.0 * n).floor().clamp(0.0, n - 1.0) as u32;
    let lat_rad = lat.to_radians();
    let y = ((1.0 - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / std::f64::consts::PI) / 2.0 * n)
        .floor()
        .clamp(0.0, n - 1.0) as u32;
    (x, y)
}

fn prop_str(props: &Map<String, Value>, key: &str) -> Option<String> {
    props.get(key).map(|v| match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    })
}

fn prop_f64(props: &Map<String, Value>, key: &str) -> Option<f64> {
    props.get(key).and_then(|v| v.as_f64())
}

/// Download `building` and `road` layers for the tile square around
/// (lat, lon) at `zoom` with the given `radius` (in tiles, clamped to 3) and
/// store them in the default SQLite datasource. Re-importing a tile replaces
/// its previous rows.
pub async fn import_buildings_and_roads(
    data_pool: &SqlitePool,
    lat: f64,
    lon: f64,
    zoom: u32,
    radius: u32,
) -> AppResult<ImportReport> {
    let api_key = get_mapbox_api_key();
    if api_key.trim().is_empty() {
        return Err(AppError::ValidationError(
            "No Mapbox API key configured. Set it in admin > Settings or config.yaml (mapbox.api_key).".to_string(),
        ));
    }
    let tileset = get_mapbox_tileset();
    let zoom = zoom.clamp(13, 16);
    let radius = radius.min(3);

    ensure_import_tables(data_pool).await?;

    let client = reqwest::Client::builder()
        .user_agent(format!("mvt-rs/{}", crate::VERSION))
        .build()
        .map_err(|e| AppError::ValidationError(format!("HTTP client error: {e}")))?;

    let (cx, cy) = lonlat_to_tile(lat, lon, zoom);
    let mut report = ImportReport::default();

    for dx in -(radius as i64)..=(radius as i64) {
        for dy in -(radius as i64)..=(radius as i64) {
            let tx = cx as i64 + dx;
            let ty = cy as i64 + dy;
            let max = (1i64 << zoom) - 1;
            if tx < 0 || ty < 0 || tx > max || ty > max {
                continue;
            }
            let (tx, ty) = (tx as u32, ty as u32);
            let url = format!(
                "https://api.mapbox.com/v4/{tileset}/{zoom}/{tx}/{ty}.mvt?access_token={api_key}"
            );

            let resp = match client.get(&url).send().await {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!("Mapbox tile {zoom}/{tx}/{ty} request failed: {e}");
                    report.tiles_failed += 1;
                    continue;
                }
            };
            if resp.status() == reqwest::StatusCode::NO_CONTENT
                || resp.status() == reqwest::StatusCode::NOT_FOUND
            {
                continue;
            }
            if !resp.status().is_success() {
                tracing::warn!("Mapbox tile {zoom}/{tx}/{ty}: HTTP {}", resp.status());
                report.tiles_failed += 1;
                continue;
            }
            let bytes = match resp.bytes().await {
                Ok(b) => b,
                Err(e) => {
                    tracing::warn!("Mapbox tile {zoom}/{tx}/{ty} body error: {e}");
                    report.tiles_failed += 1;
                    continue;
                }
            };

            let layers = decode_tile(&bytes)?;
            report.tiles_fetched += 1;
            let tile_key = format!("{zoom}/{tx}/{ty}");

            // Replace any rows previously imported for this tile.
            sqlx::query(
                "DELETE FROM mapbox_buildings_rtree
                 WHERE id IN (SELECT id FROM mapbox_buildings WHERE tile = ?)",
            )
            .bind(&tile_key)
            .execute(data_pool)
            .await?;
            sqlx::query("DELETE FROM mapbox_buildings WHERE tile = ?")
                .bind(&tile_key)
                .execute(data_pool)
                .await?;
            sqlx::query(
                "DELETE FROM mapbox_roads_rtree
                 WHERE id IN (SELECT id FROM mapbox_roads WHERE tile = ?)",
            )
            .bind(&tile_key)
            .execute(data_pool)
            .await?;
            sqlx::query("DELETE FROM mapbox_roads WHERE tile = ?")
                .bind(&tile_key)
                .execute(data_pool)
                .await?;

            for layer in &layers {
                match layer.name.as_str() {
                    "building" => {
                        let mut tx_db = data_pool.begin().await?;
                        for feature in &layer.features {
                            let Some(geom) = feature_to_geojson_geometry(
                                feature, zoom, tx, ty, layer.extent,
                            ) else {
                                continue;
                            };
                            let Some((mnx, mny, mxx, mxy)) = geojson_bbox(&geom) else { continue };
                            let props = &feature.properties;
                            sqlx::query(
                                "INSERT INTO mapbox_buildings
                                 (tile, z, x, y, min_lon, min_lat, max_lon, max_lat,
                                  height, min_height, building_type, underground, geom)
                                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                            )
                            .bind(&tile_key)
                            .bind(zoom as i64)
                            .bind(tx as i64)
                            .bind(ty as i64)
                            .bind(mnx)
                            .bind(mny)
                            .bind(mxx)
                            .bind(mxy)
                            .bind(prop_f64(props, "height"))
                            .bind(prop_f64(props, "min_height"))
                            .bind(prop_str(props, "type"))
                            .bind(prop_str(props, "underground"))
                            .bind(geom.to_string())
                            .execute(&mut *tx_db)
                            .await?;
                            sqlx::query(
                                "INSERT INTO mapbox_buildings_rtree(id, minx, maxx, miny, maxy)
                                 VALUES (last_insert_rowid(), ?, ?, ?, ?)",
                            )
                            .bind(mnx).bind(mxx).bind(mny).bind(mxy)
                            .execute(&mut *tx_db).await?;
                            report.buildings += 1;
                        }
                        tx_db.commit().await?;
                    }
                    "road" => {
                        let mut tx_db = data_pool.begin().await?;
                        for feature in &layer.features {
                            let Some(geom) = feature_to_geojson_geometry(
                                feature, zoom, tx, ty, layer.extent,
                            ) else {
                                continue;
                            };
                            let Some((mnx, mny, mxx, mxy)) = geojson_bbox(&geom) else { continue };
                            let props = &feature.properties;
                            sqlx::query(
                                "INSERT INTO mapbox_roads
                                 (tile, z, x, y, min_lon, min_lat, max_lon, max_lat,
                                  class, name, oneway, structure, geom)
                                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                            )
                            .bind(&tile_key)
                            .bind(zoom as i64)
                            .bind(tx as i64)
                            .bind(ty as i64)
                            .bind(mnx)
                            .bind(mny)
                            .bind(mxx)
                            .bind(mxy)
                            .bind(prop_str(props, "class"))
                            .bind(prop_str(props, "name"))
                            .bind(prop_str(props, "oneway"))
                            .bind(prop_str(props, "structure"))
                            .bind(geom.to_string())
                            .execute(&mut *tx_db)
                            .await?;
                            sqlx::query(
                                "INSERT INTO mapbox_roads_rtree(id, minx, maxx, miny, maxy)
                                 VALUES (last_insert_rowid(), ?, ?, ?, ?)",
                            )
                            .bind(mnx).bind(mxx).bind(mny).bind(mxy)
                            .execute(&mut *tx_db).await?;
                            report.roads += 1;
                        }
                        tx_db.commit().await?;
                    }
                    _ => {}
                }
            }
        }
    }

    Ok(report)
}

// ─────────────────────── bulk bbox importer ────────────────────────────────

/// Download all Mapbox `building` + `road` tiles inside a lon/lat bbox at one
/// zoom level and store them in the existing mapbox_buildings / mapbox_roads
/// tables. Tile keys are unique per (z, x, y) so re-runs skip tiles already in
/// the database — the operation is resumable.
///
/// `concurrency` controls the number of simultaneous HTTP requests; Mapbox
/// allows ~600 req/min on the Tiles API, so 10–20 is a safe value.
pub async fn import_bbox(
    data_pool: &SqlitePool,
    api_key: &str,
    tileset: &str,
    min_lon: f64,
    min_lat: f64,
    max_lon: f64,
    max_lat: f64,
    zoom: u32,
    concurrency: usize,
) -> AppResult<ImportReport> {
    use futures::stream::{FuturesUnordered, StreamExt};

    if api_key.trim().is_empty() {
        return Err(AppError::ValidationError(
            "No Mapbox API key configured. Set mapbox.api_key in config.yaml or admin > Settings.".to_string(),
        ));
    }
    let api_key = api_key.to_string();
    let tileset = tileset.to_string();
    let zoom = zoom.clamp(8, 16);
    let concurrency = concurrency.clamp(1, 32);

    ensure_import_tables(data_pool).await?;

    // Tile range for the bbox at this zoom. Web-Mercator: x grows east, y grows south.
    let (x_min, y_max) = lonlat_to_tile(min_lat, min_lon, zoom);
    let (x_max, y_min) = lonlat_to_tile(max_lat, max_lon, zoom);
    let (x_min, x_max) = (x_min.min(x_max), x_min.max(x_max));
    let (y_min, y_max) = (y_min.min(y_max), y_min.max(y_max));
    let total: usize =
        ((x_max - x_min + 1) as usize) * ((y_max - y_min + 1) as usize);

    tracing::info!(
        "Mapbox bbox import: z={zoom}, x [{x_min}..={x_max}], y [{y_min}..={y_max}] = {total} tiles"
    );

    // Look up already-imported tile keys at this zoom so we can skip them.
    let prefix = format!("{zoom}/%");
    let existing: std::collections::HashSet<String> = sqlx::query_scalar::<_, String>(
        "SELECT DISTINCT tile FROM mapbox_buildings WHERE tile LIKE ?
         UNION
         SELECT DISTINCT tile FROM mapbox_roads WHERE tile LIKE ?",
    )
    .bind(&prefix)
    .bind(&prefix)
    .fetch_all(data_pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .collect();

    let client = reqwest::Client::builder()
        .user_agent(format!("mvt-rs/{}", crate::VERSION))
        .build()
        .map_err(|e| AppError::ValidationError(format!("HTTP client error: {e}")))?;

    let mut report = ImportReport::default();
    let mut tiles: Vec<(u32, u32)> = Vec::with_capacity(total);
    for tx in x_min..=x_max {
        for ty in y_min..=y_max {
            let key = format!("{zoom}/{tx}/{ty}");
            if existing.contains(&key) {
                continue;
            }
            tiles.push((tx, ty));
        }
    }
    let to_fetch = tiles.len();
    let skipped = total - to_fetch;
    tracing::info!("Skipping {skipped} already-imported tiles; fetching {to_fetch}");

    let progress_every = (to_fetch / 50).max(50);
    let mut in_flight = FuturesUnordered::new();
    let mut tile_iter = tiles.into_iter();
    let mut done = 0usize;
    let started = std::time::Instant::now();

    // Prime the pipeline.
    for _ in 0..concurrency {
        if let Some((tx, ty)) = tile_iter.next() {
            in_flight.push(fetch_one(
                client.clone(),
                tileset.clone(),
                api_key.clone(),
                zoom,
                tx,
                ty,
            ));
        }
    }

    while let Some(res) = in_flight.next().await {
        match res {
            Ok(Some(fetched)) => {
                report.tiles_fetched += 1;
                // Replace any existing rows for this tile (defensive; we already filtered).
                let _ = sqlx::query(
                    "DELETE FROM mapbox_buildings_rtree
                     WHERE id IN (SELECT id FROM mapbox_buildings WHERE tile = ?)",
                )
                .bind(&fetched.tile_key)
                .execute(data_pool)
                .await;
                let _ = sqlx::query("DELETE FROM mapbox_buildings WHERE tile = ?")
                    .bind(&fetched.tile_key)
                    .execute(data_pool)
                    .await;
                let _ = sqlx::query(
                    "DELETE FROM mapbox_roads_rtree
                     WHERE id IN (SELECT id FROM mapbox_roads WHERE tile = ?)",
                )
                .bind(&fetched.tile_key)
                .execute(data_pool)
                .await;
                let _ = sqlx::query("DELETE FROM mapbox_roads WHERE tile = ?")
                    .bind(&fetched.tile_key)
                    .execute(data_pool)
                    .await;

                let mut tx_db = data_pool.begin().await?;
                for layer in &fetched.layers {
                    match layer.name.as_str() {
                        "building" => {
                            for feature in &layer.features {
                                let Some(geom) = feature_to_geojson_geometry(
                                    feature, zoom, fetched.tx, fetched.ty, layer.extent,
                                ) else { continue };
                                let Some((mnx, mny, mxx, mxy)) = geojson_bbox(&geom) else { continue };
                                let p = &feature.properties;
                                sqlx::query(
                                    "INSERT INTO mapbox_buildings
                                     (tile, z, x, y, min_lon, min_lat, max_lon, max_lat,
                                      height, min_height, building_type, underground, geom)
                                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                                )
                                .bind(&fetched.tile_key)
                                .bind(zoom as i64)
                                .bind(fetched.tx as i64)
                                .bind(fetched.ty as i64)
                                .bind(mnx).bind(mny).bind(mxx).bind(mxy)
                                .bind(prop_f64(p, "height"))
                                .bind(prop_f64(p, "min_height"))
                                .bind(prop_str(p, "type"))
                                .bind(prop_str(p, "underground"))
                                .bind(geom.to_string())
                                .execute(&mut *tx_db).await?;
                                sqlx::query(
                                    "INSERT INTO mapbox_buildings_rtree(id, minx, maxx, miny, maxy)
                                     VALUES (last_insert_rowid(), ?, ?, ?, ?)",
                                )
                                .bind(mnx).bind(mxx).bind(mny).bind(mxy)
                                .execute(&mut *tx_db).await?;
                                report.buildings += 1;
                            }
                        }
                        "road" => {
                            for feature in &layer.features {
                                let Some(geom) = feature_to_geojson_geometry(
                                    feature, zoom, fetched.tx, fetched.ty, layer.extent,
                                ) else { continue };
                                let Some((mnx, mny, mxx, mxy)) = geojson_bbox(&geom) else { continue };
                                let p = &feature.properties;
                                sqlx::query(
                                    "INSERT INTO mapbox_roads
                                     (tile, z, x, y, min_lon, min_lat, max_lon, max_lat,
                                      class, name, oneway, structure, geom)
                                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                                )
                                .bind(&fetched.tile_key)
                                .bind(zoom as i64)
                                .bind(fetched.tx as i64)
                                .bind(fetched.ty as i64)
                                .bind(mnx).bind(mny).bind(mxx).bind(mxy)
                                .bind(prop_str(p, "class"))
                                .bind(prop_str(p, "name"))
                                .bind(prop_str(p, "oneway"))
                                .bind(prop_str(p, "structure"))
                                .bind(geom.to_string())
                                .execute(&mut *tx_db).await?;
                                sqlx::query(
                                    "INSERT INTO mapbox_roads_rtree(id, minx, maxx, miny, maxy)
                                     VALUES (last_insert_rowid(), ?, ?, ?, ?)",
                                )
                                .bind(mnx).bind(mxx).bind(mny).bind(mxy)
                                .execute(&mut *tx_db).await?;
                                report.roads += 1;
                            }
                        }
                        _ => {}
                    }
                }
                tx_db.commit().await?;
            }
            Ok(None) => {
                // Empty tile (NO_CONTENT or 404) — still counts as fetched (not failed)
                report.tiles_fetched += 1;
            }
            Err(_) => {
                report.tiles_failed += 1;
            }
        }
        done += 1;
        if done % progress_every == 0 || done == to_fetch {
            let pct = done as f64 / to_fetch.max(1) as f64 * 100.0;
            let secs = started.elapsed().as_secs_f64();
            let rate = done as f64 / secs.max(1e-3);
            let eta = (to_fetch - done) as f64 / rate.max(1e-3);
            tracing::info!(
                "Mapbox import progress: {done}/{to_fetch} ({pct:.1}%) — {:.1} tiles/s, ETA {:.0}s, {} buildings, {} roads, {} failed",
                rate, eta, report.buildings, report.roads, report.tiles_failed
            );
        }
        if let Some((tx, ty)) = tile_iter.next() {
            in_flight.push(fetch_one(
                client.clone(),
                tileset.clone(),
                api_key.clone(),
                zoom,
                tx,
                ty,
            ));
        }
    }

    Ok(report)
}

struct FetchedTile {
    tile_key: String,
    tx: u32,
    ty: u32,
    layers: Vec<DecodedLayer>,
}

async fn fetch_one(
    client: reqwest::Client,
    tileset: String,
    api_key: String,
    zoom: u32,
    tx: u32,
    ty: u32,
) -> AppResult<Option<FetchedTile>> {
    let url = format!(
        "https://api.mapbox.com/v4/{tileset}/{zoom}/{tx}/{ty}.mvt?access_token={api_key}"
    );
    let resp = client.get(&url).send().await.map_err(|e| {
        AppError::ValidationError(format!("HTTP error {zoom}/{tx}/{ty}: {e}"))
    })?;
    if resp.status() == reqwest::StatusCode::NO_CONTENT
        || resp.status() == reqwest::StatusCode::NOT_FOUND
    {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(AppError::ValidationError(format!(
            "Mapbox tile {zoom}/{tx}/{ty}: HTTP {}",
            resp.status()
        )));
    }
    let bytes = resp.bytes().await.map_err(|e| {
        AppError::ValidationError(format!("Body error {zoom}/{tx}/{ty}: {e}"))
    })?;
    let layers = decode_tile(&bytes)?;
    Ok(Some(FetchedTile {
        tile_key: format!("{zoom}/{tx}/{ty}"),
        tx,
        ty,
        layers,
    }))
}

/// Make sure the catalog has published layers for the imported tables.
pub async fn ensure_import_layers_registered() -> AppResult<Vec<String>> {
    use crate::config::seed::build_sqlite_layer;
    use crate::models::catalog::StateLayer;

    let mut created = Vec::new();
    let catalog = crate::get_catalog().await;
    let mut catalog = catalog.write().await;

    if catalog.find_layer_by_name("mapbox_buildings", StateLayer::Any).is_none() {
        let layer = build_sqlite_layer(
            "mapbox_buildings",
            "mapbox_buildings",
            "Mapbox Buildings",
            "Buildings imported from the Mapbox Streets tileset (3D extrusion ready)",
            "mapbox_buildings",
            "fill",
            vec![
                "id".into(),
                "height".into(),
                "min_height".into(),
                "building_type".into(),
            ],
        );
        catalog.add_layer(layer).await?;
        created.push("mapbox_buildings".to_string());
    }

    if catalog.find_layer_by_name("mapbox_roads", StateLayer::Any).is_none() {
        let layer = build_sqlite_layer(
            "mapbox_roads",
            "mapbox_roads",
            "Mapbox Roads",
            "Roads imported from the Mapbox Streets tileset",
            "mapbox_roads",
            "line",
            vec!["id".into(), "class".into(), "name".into(), "oneway".into(), "structure".into()],
        );
        catalog.add_layer(layer).await?;
        created.push("mapbox_roads".to_string());
    }

    Ok(created)
}
