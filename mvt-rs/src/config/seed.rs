use serde_json::Value;
use sqlx::{Row, SqlitePool};
use std::path::Path;

use crate::config::layers::create_layer;
use crate::config::system_settings::{get_setting, set_setting};
use crate::error::{AppError, AppResult};
use crate::models::{catalog::Layer, category::Category};

/// Bump this when the bundled default datasets change so existing servers
/// pick up the new data on restart.
const SEED_VERSION: i64 = 1;

const PUBLIC_CATEGORY_ID: &str = "cf8cdae0-78e8-490e-84bc-b75a5d1fa625";

struct SeedDataset {
    file: &'static str,
    table: &'static str,
    layer_id: &'static str,
    name: &'static str,
    alias: &'static str,
    description: &'static str,
    /// maplibre style kind used by the catalog: circle | line | fill
    style_kind: &'static str,
}

const SEED_DATASETS: &[SeedDataset] = &[
    SeedDataset {
        file: "data/seed/airports.geojson",
        table: "airports",
        layer_id: "default_airports",
        name: "airports",
        alias: "Airports Tanzania",
        description: "Default dataset: Tanzanian international and domestic airports",
        style_kind: "circle",
    },
    SeedDataset {
        file: "data/seed/seaports.geojson",
        table: "seaports",
        layer_id: "default_seaports",
        name: "seaports",
        alias: "Seaports & Lake Ports Tanzania",
        description: "Default dataset: ocean and lake ports of Tanzania",
        style_kind: "circle",
    },
    SeedDataset {
        file: "data/seed/railway_stations.geojson",
        table: "railway_stations",
        layer_id: "default_railway_stations",
        name: "railway_stations",
        alias: "Railway Stations Tanzania",
        description: "Default dataset: TRC, TAZARA and SGR railway stations",
        style_kind: "circle",
    },
    SeedDataset {
        file: "data/seed/ferry_routes.geojson",
        table: "ferry_routes",
        layer_id: "default_ferry_routes",
        name: "ferry_routes",
        alias: "Ferry Routes Tanzania",
        description: "Default dataset: coastal and lake ferry routes",
        style_kind: "line",
    },
    SeedDataset {
        file: "data/seed/railways.geojson",
        table: "railways",
        layer_id: "default_railways",
        name: "railways",
        alias: "Railways Tanzania (OSM)",
        description: "Default dataset: OpenStreetMap railway lines for Tanzania",
        style_kind: "line",
    },
];

/// Sanitize an identifier for use as a SQLite table/column name.
pub fn sanitize_identifier(raw: &str) -> String {
    let mut out: String = raw
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    if out.is_empty() || out.chars().next().is_some_and(|c| c.is_numeric()) {
        out = format!("t_{out}");
    }
    out
}

/// Import a GeoJSON FeatureCollection into a SQLite table.
///
/// Property columns are inferred from the union of feature properties and
/// stored as TEXT; the geometry is stored as GeoJSON text in `geom`.
/// Returns (inserted feature count, property column names).
pub async fn import_geojson_into_table(
    pool: &SqlitePool,
    table: &str,
    geojson: &Value,
    replace: bool,
) -> AppResult<(usize, Vec<String>)> {
    let table = sanitize_identifier(table);

    let features = geojson
        .get("features")
        .and_then(|f| f.as_array())
        .ok_or_else(|| {
            AppError::ValidationError(
                "GeoJSON must be a FeatureCollection with a 'features' array".to_string(),
            )
        })?;

    // Union of property names across features (sanitized, order preserved).
    let mut columns: Vec<String> = Vec::new();
    for feature in features {
        if let Some(props) = feature.get("properties").and_then(|p| p.as_object()) {
            for key in props.keys() {
                let col = sanitize_identifier(key);
                if col != "geom" && col != "id" && !columns.contains(&col) {
                    columns.push(col);
                }
            }
        }
    }

    if replace {
        sqlx::query(sqlx::AssertSqlSafe(format!("DROP TABLE IF EXISTS \"{table}\"")))
            .execute(pool)
            .await?;
    }

    let cols_ddl = columns
        .iter()
        .map(|c| format!("\"{c}\" TEXT"))
        .collect::<Vec<_>>()
        .join(", ");
    let ddl = if columns.is_empty() {
        format!("CREATE TABLE IF NOT EXISTS \"{table}\" (id INTEGER PRIMARY KEY AUTOINCREMENT, geom TEXT NOT NULL)")
    } else {
        format!("CREATE TABLE IF NOT EXISTS \"{table}\" (id INTEGER PRIMARY KEY AUTOINCREMENT, {cols_ddl}, geom TEXT NOT NULL)")
    };
    sqlx::query(sqlx::AssertSqlSafe(ddl)).execute(pool).await?;

    let placeholders = vec!["?"; columns.len() + 1].join(", ");
    let col_list = columns
        .iter()
        .map(|c| format!("\"{c}\""))
        .chain(std::iter::once("\"geom\"".to_string()))
        .collect::<Vec<_>>()
        .join(", ");
    let insert_sql = format!("INSERT INTO \"{table}\" ({col_list}) VALUES ({placeholders})");

    let mut inserted = 0usize;
    let mut tx = pool.begin().await?;
    for feature in features {
        let Some(geometry) = feature.get("geometry").filter(|g| g.is_object()) else {
            continue;
        };
        let props = feature.get("properties").and_then(|p| p.as_object());

        let mut query = sqlx::query(sqlx::AssertSqlSafe(insert_sql.clone()));
        for col in &columns {
            // Find the original (unsanitized) property whose sanitized name matches.
            let value = props.and_then(|p| {
                p.iter()
                    .find(|(k, _)| sanitize_identifier(k) == *col)
                    .map(|(_, v)| v)
            });
            let text = match value {
                None | Some(Value::Null) => None,
                Some(Value::String(s)) => Some(s.clone()),
                Some(other) => Some(other.to_string()),
            };
            query = query.bind(text);
        }
        query = query.bind(geometry.to_string());
        query.execute(&mut *tx).await?;
        inserted += 1;
    }
    tx.commit().await?;

    Ok((inserted, columns))
}

/// Pick the catalog style kind for the dominant geometry type of a collection.
pub fn style_kind_for_geojson(geojson: &Value) -> &'static str {
    let geom_type = geojson
        .get("features")
        .and_then(|f| f.as_array())
        .and_then(|arr| arr.first())
        .and_then(|f| f.get("geometry"))
        .and_then(|g| g.get("type"))
        .and_then(|t| t.as_str())
        .unwrap_or("");
    match geom_type {
        "Point" | "MultiPoint" => "circle",
        "LineString" | "MultiLineString" => "line",
        "Polygon" | "MultiPolygon" => "fill",
        _ => "circle",
    }
}

/// Build a catalog Layer entry for a sqlite-backed table, owned by the admin
/// group and published so every admin sees the default data right away.
pub fn build_sqlite_layer(
    layer_id: &str,
    name: &str,
    alias: &str,
    description: &str,
    table: &str,
    style_kind: &str,
    fields: Vec<String>,
) -> Layer {
    Layer {
        id: layer_id.to_string(),
        category: Category {
            id: PUBLIC_CATEGORY_ID.to_string(),
            name: "public".to_string(),
            description: "public category".to_string(),
        },
        geometry: style_kind.to_string(),
        name: name.to_string(),
        alias: alias.to_string(),
        description: description.to_string(),
        database_id: "default".to_string(),
        datasource_type: "sqlite".to_string(),
        schema: "main".to_string(),
        table_name: table.to_string(),
        fields,
        filter: None,
        srid: Some(4326),
        geom: Some("geom".to_string()),
        sql_mode: None,
        buffer: Some(256),
        extent: Some(4096),
        zmin: Some(0),
        zmax: Some(22),
        zmax_do_not_simplify: Some(16),
        buffer_do_not_simplify: Some(256),
        extent_do_not_simplify: Some(4096),
        clip_geom: Some(true),
        delete_cache_on_start: Some(false),
        max_cache_age: Some(0),
        max_records: Some(0),
        published: true,
        url: None,
        // No group restriction: tiles are publicly readable. Management stays
        // admin-only via the admin routes; the admin group sees the layers in
        // the catalog like any other.
        groups: None,
    }
}

async fn layer_exists(cf_pool: &SqlitePool, layer_id: &str) -> AppResult<bool> {
    let row = sqlx::query("SELECT id FROM layers WHERE id = ? OR name = ?")
        .bind(layer_id)
        .bind(layer_id)
        .fetch_optional(cf_pool)
        .await?;
    Ok(row.is_some())
}

async fn table_has_rows(pool: &SqlitePool, table: &str) -> AppResult<bool> {
    let exists = sqlx::query(
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?",
    )
    .bind(table)
    .fetch_optional(pool)
    .await?;
    if exists.is_none() {
        return Ok(false);
    }
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT COUNT(*) AS n FROM \"{table}\""
    )))
    .fetch_one(pool)
    .await?;
    let n: i64 = row.get("n");
    Ok(n > 0)
}

/// Load the bundled default datasets (airports, seaports, railway stations,
/// ferry routes, railways) into the default SQLite datasource and register
/// published catalog layers for them. Idempotent: guarded by the
/// `default_geodata_version` system setting and per-table emptiness checks.
pub async fn seed_default_geodata(cf_pool: &SqlitePool) -> AppResult<()> {
    let current: i64 = get_setting(cf_pool, "default_geodata_version")
        .await?
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if current >= SEED_VERSION {
        return Ok(());
    }

    let Some(data_pool) = crate::get_db_registry().get_sqlite_pool("default") else {
        tracing::info!(
            "Default datasource is not SQLite; skipping bundled geodata seeding. \
             Load data/seed/*.geojson into PostGIS manually if desired."
        );
        return Ok(());
    };

    for dataset in SEED_DATASETS {
        if !Path::new(dataset.file).exists() {
            tracing::warn!("Seed file missing, skipping: {}", dataset.file);
            continue;
        }

        let mut fields: Vec<String> = Vec::new();
        if table_has_rows(&data_pool, dataset.table).await? {
            tracing::info!("Seed table '{}' already has data; leaving as is", dataset.table);
        } else {
            let raw = tokio::fs::read_to_string(dataset.file).await?;
            let geojson: Value = serde_json::from_str(&raw).map_err(|e| {
                AppError::ValidationError(format!("Invalid GeoJSON in {}: {e}", dataset.file))
            })?;
            let (count, cols) =
                import_geojson_into_table(&data_pool, dataset.table, &geojson, false).await?;
            fields = cols;
            tracing::info!("Seeded {} features into '{}'", count, dataset.table);
        }

        if !layer_exists(cf_pool, dataset.layer_id).await?
            && !layer_exists(cf_pool, dataset.name).await?
        {
            if fields.is_empty() {
                fields = table_columns(&data_pool, dataset.table).await?;
            }
            let mut layer_fields = vec!["id".to_string()];
            layer_fields.extend(fields);
            let layer = build_sqlite_layer(
                dataset.layer_id,
                dataset.name,
                dataset.alias,
                dataset.description,
                dataset.table,
                dataset.style_kind,
                layer_fields,
            );
            create_layer(Some(cf_pool), layer).await?;
            tracing::info!("Registered default catalog layer '{}'", dataset.name);
        }
    }

    set_setting(cf_pool, "default_geodata_version", &SEED_VERSION.to_string()).await?;
    tracing::info!("Default geodata seeding complete (version {SEED_VERSION})");
    Ok(())
}

/// Property columns of a seeded table (everything except id and geom).
pub async fn table_columns(pool: &SqlitePool, table: &str) -> AppResult<Vec<String>> {
    let table = sanitize_identifier(table);
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!("PRAGMA table_info(\"{table}\")")))
        .fetch_all(pool)
        .await?;
    Ok(rows
        .iter()
        .map(|r| r.get::<String, _>("name"))
        .filter(|n| n != "geom" && n != "id")
        .collect())
}
