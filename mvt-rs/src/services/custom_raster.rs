//! Admin-managed raster tile providers stored in the config DB.
//!
//! Wire-up:
//! * Schema lives in `migrations/20260612000001_custom_raster_providers.sql`.
//! * CRUD functions here are called from the API handlers in `api/raster.rs`.
//! * The public `list_all()` is called by `services::raster::list_providers`
//!   so /api/raster/providers returns YAML + DB entries merged.
//! * The public `lookup_upstream()` is called by `services::raster::serve_tile`
//!   when a provider name isn't in the YAML registry, so /services/raster/{name}
//!   resolves DB-defined providers too.

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct CustomRasterProvider {
    pub id: i64,
    pub name: String,
    pub label: Option<String>,
    pub tile_url: String,
    pub min_zoom: i64,
    pub max_zoom: i64,
    /// 0=basemap, 1=overlay. Stored as INTEGER in SQLite, exposed as bool.
    #[sqlx(rename = "is_overlay")]
    pub is_overlay: i64,
    pub attribution: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateProvider {
    pub name: String,
    pub label: Option<String>,
    pub tile_url: String,
    pub min_zoom: Option<i64>,
    pub max_zoom: Option<i64>,
    pub is_overlay: Option<bool>,
    pub attribution: Option<String>,
}

pub async fn list_all(pool: &SqlitePool) -> AppResult<Vec<CustomRasterProvider>> {
    let rows = sqlx::query_as::<_, CustomRasterProvider>(
        "SELECT id, name, label, tile_url, min_zoom, max_zoom, is_overlay, attribution,
                created_at, updated_at
         FROM custom_raster_providers
         ORDER BY is_overlay ASC, name ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(AppError::SQLError)?;
    Ok(rows)
}

pub async fn lookup_upstream(pool: &SqlitePool, name: &str) -> AppResult<Option<String>> {
    let row: Option<(String,)> = sqlx::query_as(
        "SELECT tile_url FROM custom_raster_providers WHERE name = ?1",
    )
    .bind(name)
    .fetch_optional(pool)
    .await
    .map_err(AppError::SQLError)?;
    Ok(row.map(|r| r.0))
}

pub async fn create(pool: &SqlitePool, input: CreateProvider) -> AppResult<CustomRasterProvider> {
    if input.name.trim().is_empty() {
        return Err(AppError::ValidationError("name is required".into()));
    }
    if input.tile_url.trim().is_empty() {
        return Err(AppError::ValidationError("tile_url is required".into()));
    }
    if !input.tile_url.contains("{z}") || !input.tile_url.contains("{x}") || !input.tile_url.contains("{y}") {
        return Err(AppError::ValidationError(
            "tile_url must contain {z}, {x}, and {y} placeholders".into(),
        ));
    }
    sqlx::query(
        "INSERT INTO custom_raster_providers (name, label, tile_url, min_zoom, max_zoom, is_overlay, attribution)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )
    .bind(&input.name)
    .bind(&input.label)
    .bind(&input.tile_url)
    .bind(input.min_zoom.unwrap_or(0))
    .bind(input.max_zoom.unwrap_or(19))
    .bind(if input.is_overlay.unwrap_or(false) { 1i64 } else { 0i64 })
    .bind(&input.attribution)
    .execute(pool)
    .await
    .map_err(AppError::SQLError)?;

    let row = sqlx::query_as::<_, CustomRasterProvider>(
        "SELECT id, name, label, tile_url, min_zoom, max_zoom, is_overlay, attribution,
                created_at, updated_at
         FROM custom_raster_providers WHERE name = ?1",
    )
    .bind(&input.name)
    .fetch_one(pool)
    .await
    .map_err(AppError::SQLError)?;
    Ok(row)
}

pub async fn delete(pool: &SqlitePool, id: i64) -> AppResult<()> {
    sqlx::query("DELETE FROM custom_raster_providers WHERE id = ?1")
        .bind(id)
        .execute(pool)
        .await
        .map_err(AppError::SQLError)?;
    Ok(())
}
