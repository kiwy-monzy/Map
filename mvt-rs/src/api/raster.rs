//! Admin CRUD over custom raster tile providers.
//! Mounted under /api/admin/raster/providers (JWT-protected).

use salvo::prelude::*;
use serde_json::json;

use crate::error::{AppError, AppResult};
use crate::services::custom_raster::{self, CreateProvider};

#[handler]
pub async fn list_all(_req: &mut Request, res: &mut Response) -> AppResult<()> {
    let pool = crate::get_cf_pool();
    let rows = custom_raster::list_all(pool).await?;
    res.render(Json(rows));
    Ok(())
}

#[handler]
pub async fn create(req: &mut Request, res: &mut Response) -> AppResult<()> {
    let body: CreateProvider = req
        .parse_json()
        .await
        .map_err(|e| AppError::ValidationError(format!("invalid JSON: {e}")))?;
    let pool = crate::get_cf_pool();
    let row = custom_raster::create(pool, body).await?;
    res.render(Json(row));
    Ok(())
}

#[handler]
pub async fn delete(req: &mut Request, res: &mut Response) -> AppResult<()> {
    let id: i64 = req.param("id").unwrap_or(0);
    if id <= 0 {
        res.status_code(StatusCode::BAD_REQUEST);
        res.render(Json(json!({"error": "invalid id"})));
        return Ok(());
    }
    let pool = crate::get_cf_pool();
    custom_raster::delete(pool, id).await?;
    res.render(Json(json!({"deleted": id})));
    Ok(())
}
