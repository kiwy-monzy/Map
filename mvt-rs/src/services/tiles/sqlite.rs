use bytes::Bytes;
use sqlx::SqlitePool;
use serde_json::Value;

use crate::{
    error::{AppError, AppResult},
    services::utils::validate_filter,
    models::catalog::Layer,
    config::consts::*,
};

use super::mvt_encode::MvtEncoder;

fn tile_bounds(x: f64, y: f64, z: f64) -> (f64, f64, f64, f64) {
    let n = std::f64::consts::PI - (2.0 * std::f64::consts::PI * y) / (2.0_f64).powf(z);
    let lat1 = n.sinh().atan().to_degrees();
    let lon1 = x / (2.0_f64).powf(z) * 360.0 - 180.0;

    let n2 = std::f64::consts::PI - (2.0 * std::f64::consts::PI * (y + 1.0)) / (2.0_f64).powf(z);
    let lat2 = n2.sinh().atan().to_degrees();
    let lon2 = (x + 1.0) / (2.0_f64).powf(z) * 360.0 - 180.0;

    (lon1.min(lon2), lat1.min(lat2), lon1.max(lon2), lat1.max(lat2))
}

/// Convert lon/lat to tile-space coordinates (normalized 0.0-1.0)
fn coord_to_tile(lon: f64, lat: f64, min_lon: f64, min_lat: f64, max_lon: f64, max_lat: f64) -> (f64, f64) {
    let tx = (lon - min_lon) / (max_lon - min_lon);
    let ty = (lat - min_lat) / (max_lat - min_lat);
    (tx, 1.0 - ty)
}

/// Clamp coordinate to valid MVT extent range
/// MVT spec allows coordinates outside [0, extent] if they're within [-buffer, extent+buffer]
/// but MapLibre enforces a stricter bound of roughly [0, 28000] absolute coordinates
fn clamp_coord(val: i64, extent: u32) -> i64 {
    let max = (extent as i64) + (extent as i64 / 2); // Allow some buffer overflow
    val.max(-(extent as i64 / 2)).min(max)
}

fn parse_coord(val: &Value) -> Option<(f64, f64)> {
    let arr = val.as_array()?;
    let x = arr.first()?.as_f64()?;
    let y = arr.get(1)?.as_f64()?;
    Some((x, y))
}

fn parse_ring(val: &Value) -> Option<Vec<(f64, f64)>> {
    val.as_array()?.iter().filter_map(parse_coord).collect::<Vec<_>>().into()
}

fn parse_rings(val: &Value) -> Vec<Vec<(f64, f64)>> {
    val.as_array().map(|arr| arr.iter().filter_map(parse_ring).collect()).unwrap_or_default()
}

pub async fn query_sqlite_tile(
    sqlite_pool: SqlitePool,
    layer_conf: Layer,
    x: u32,
    y: u32,
    z: u32,
    where_clause: String,
    bindings: Vec<String>,
) -> AppResult<Bytes> {
    let schema = layer_conf.schema;
    let table = layer_conf.table_name;
    let fields = &layer_conf.fields;
    let geom = layer_conf.geom.as_deref().unwrap_or("geom");
    let extent = layer_conf.extent.unwrap_or(4096);
    let max_records = layer_conf.max_records.unwrap_or(0);

    // Build a single json_object(...) column so the row decodes into one
    // serde_json::Value holding all requested fields plus the geometry.
    let mut json_pairs: Vec<String> = fields
        .iter()
        .filter(|f| !f.is_empty() && f.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .map(|f| format!("'{f}', \"{f}\""))
        .collect();
    json_pairs.push(format!("'_geom_', json(\"{geom}\")"));
    let json_object_clause = json_pairs.join(", ");

    let query_placeholder = if !where_clause.is_empty() {
        validate_filter(&where_clause)?;
        Some(format!(" AND {where_clause}"))
    } else {
        None
    };

    let limit_clause = if max_records > 0 {
        format!(" LIMIT {max_records}")
    } else {
        String::new()
    };

    let (tile_x, tile_y, tile_z) = (x as f64, y as f64, z as f64);
    let (min_lon, min_lat, max_lon, max_lat) = tile_bounds(tile_x, tile_y, tile_z);

    // Tables imported by the Mapbox importer may have a sibling R*Tree virtual
    // table; use it to restrict the row scan to features whose bbox intersects
    // the requested tile. Old databases predate the R*Tree migration — probe
    // sqlite_master and skip the spatial filter if the rtree isn't there, so
    // we keep serving tiles (slowly) instead of returning 400.
    let candidate_rtree: Option<&'static str> = match table.as_str() {
        "mapbox_roads" => Some("mapbox_roads_rtree"),
        "mapbox_buildings" => Some("mapbox_buildings_rtree"),
        _ => None,
    };
    let rtree_table = if let Some(name) = candidate_rtree {
        let exists: Option<(String,)> = sqlx::query_as(
            "SELECT name FROM sqlite_master WHERE type='table' AND name = ? LIMIT 1",
        )
        .bind(name)
        .fetch_optional(&sqlite_pool)
        .await
        .ok()
        .flatten();
        exists.map(|_| name)
    } else {
        None
    };

    let spatial_clause = if let Some(name) = rtree_table {
        format!(
            " AND id IN (SELECT id FROM \"{schema}\".\"{name}\" \
             WHERE maxx >= ? AND minx <= ? AND maxy >= ? AND miny <= ?)"
        )
    } else {
        String::new()
    };

    let sql = format!(
        "SELECT json_object({json_object_clause}) FROM \"{schema}\".\"{table}\" WHERE \"{geom}\" IS NOT NULL{spatial_clause}{}{limit_clause}",
        query_placeholder.as_deref().unwrap_or("")
    );

    let mut query_builder = sqlx::query_as::<_, (serde_json::Value,)>(sqlx::AssertSqlSafe(sql));

    if rtree_table.is_some() {
        query_builder = query_builder
            .bind(min_lon)
            .bind(max_lon)
            .bind(min_lat)
            .bind(max_lat);
    }

    if !where_clause.is_empty() {
        for binding in bindings {
            query_builder = query_builder.bind(binding);
        }
    }

    let rows = query_builder.fetch_all(&sqlite_pool).await.map_err(AppError::SQLError)?;

    let mut encoder = MvtEncoder::new();
    let mut layer_encoder = encoder.add_layer(&layer_conf.name, extent);

    for row in rows {
        let row_val: Value = row.0;
        let geom_val = row_val.get("_geom_").cloned().unwrap_or(Value::Null);
        let geom_type = geom_val.get("type").and_then(|t| t.as_str()).unwrap_or("").to_string();

        let props: Vec<(String, Value)> = fields.iter()
            .filter_map(|f| {
                row_val.get(f).map(|v| (f.clone(), v.clone()))
            })
            .collect();

        match geom_type.as_str() {
            "Point" => {
                if let Some((lon, lat)) = geom_val.get("coordinates").and_then(parse_coord) {
                    let (tx, ty) = coord_to_tile(lon, lat, min_lon, min_lat, max_lon, max_lat);
                    layer_encoder.add_point_feature(tx, ty, props);
                }
            }
            "MultiPoint" => {
                let points: Vec<(f64, f64)> = geom_val.get("coordinates")
                    .and_then(|c| c.as_array())
                    .map(|arr| arr.iter().filter_map(parse_coord).collect())
                    .unwrap_or_default();
                let tpoints: Vec<(f64, f64)> = points.iter()
                    .map(|&(lon, lat)| coord_to_tile(lon, lat, min_lon, min_lat, max_lon, max_lat))
                    .collect();
                layer_encoder.add_multipoint_feature(&tpoints, props);
            }
            "LineString" => {
                let ring: Vec<(f64, f64)> = geom_val.get("coordinates")
                    .and_then(|c| parse_ring(c))
                    .unwrap_or_default();
                let tcoords: Vec<(f64, f64)> = ring.iter()
                    .map(|&(lon, lat)| coord_to_tile(lon, lat, min_lon, min_lat, max_lon, max_lat))
                    .collect();
                layer_encoder.add_linestring_feature(&tcoords, props);
            }
            "MultiLineString" => {
                for ring in parse_rings(geom_val.get("coordinates").unwrap_or(&Value::Null)) {
                    let tcoords: Vec<(f64, f64)> = ring.iter()
                        .map(|&(lon, lat)| coord_to_tile(lon, lat, min_lon, min_lat, max_lon, max_lat))
                        .collect();
                    layer_encoder.add_linestring_feature(&tcoords, props.clone());
                }
            }
            "Polygon" => {
                let rings = parse_rings(geom_val.get("coordinates").unwrap_or(&Value::Null));
                let trings: Vec<Vec<(f64, f64)>> = rings.iter().map(|ring| {
                    ring.iter()
                        .map(|&(lon, lat)| coord_to_tile(lon, lat, min_lon, min_lat, max_lon, max_lat))
                        .collect()
                }).collect();
                layer_encoder.add_polygon_feature(&trings, props);
            }
            "MultiPolygon" => {
                if let Some(polys) = geom_val.get("coordinates").and_then(|c| c.as_array()) {
                    for poly in polys {
                        let rings = parse_rings(poly);
                        let trings: Vec<Vec<(f64, f64)>> = rings.iter().map(|ring| {
                            ring.iter()
                                .map(|&(lon, lat)| coord_to_tile(lon, lat, min_lon, min_lat, max_lon, max_lat))
                                .collect()
                        }).collect();
                        layer_encoder.add_polygon_feature(&trings, props.clone());
                    }
                }
            }
            _ => {}
        }
    }

    encoder.commit_layer(layer_encoder);
    Ok(encoder.encode())
}
