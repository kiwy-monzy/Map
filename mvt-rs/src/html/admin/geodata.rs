use askama::Template;
use salvo::prelude::*;
use serde_json::Value;

use crate::{
    config::seed::{import_geojson_into_table, sanitize_identifier, style_kind_for_geojson, build_sqlite_layer},
    error::{AppError, AppResult},
    get_db_registry,
    html::utils::{BaseTemplateData, make_base},
    models::catalog::{Layer, StateLayer},
};

#[derive(Template)]
#[template(path = "admin/geodata.html")]
struct GeodataTemplate {
    base: BaseTemplateData,
    layers: Vec<Layer>,
    message: Option<String>,
    error: Option<String>,
}

async fn sqlite_layers() -> Vec<Layer> {
    let catalog = crate::get_catalog().await.read().await;
    let mut layers: Vec<Layer> = catalog
        .layers
        .iter()
        .filter(|l| l.datasource_type == "sqlite")
        .cloned()
        .collect();
    Layer::sort_by_category_and_name(&mut layers);
    layers
}

async fn render_page(
    res: &mut Response,
    base: BaseTemplateData,
    message: Option<String>,
    error: Option<String>,
) -> AppResult<()> {
    let template = GeodataTemplate {
        base,
        layers: sqlite_layers().await,
        message,
        error,
    };
    res.render(Text::Html(template.render()?));
    Ok(())
}

#[handler]
pub async fn geodata_page(res: &mut Response, depot: &mut Depot) -> AppResult<()> {
    let (base, _) = make_base(depot).await;
    render_page(res, base, None, None).await
}

#[handler]
pub async fn upload_geojson(
    req: &mut Request,
    res: &mut Response,
    depot: &mut Depot,
) -> AppResult<()> {
    let (base, _) = make_base(depot).await;

    let Some(data_pool) = get_db_registry().get_sqlite_pool("default") else {
        return render_page(
            res,
            base,
            None,
            Some("GeoJSON upload requires the default datasource to be SQLite.".to_string()),
        )
        .await;
    };

    let name = req
        .form::<String>("name")
        .await
        .unwrap_or_default()
        .trim()
        .to_string();
    let alias = req
        .form::<String>("alias")
        .await
        .unwrap_or_default()
        .trim()
        .to_string();
    let description = req
        .form::<String>("description")
        .await
        .unwrap_or_else(|| "Uploaded GeoJSON layer".to_string());

    if name.is_empty() {
        return render_page(res, base, None, Some("Layer name is required".to_string())).await;
    }

    let Some(file) = req.file("file").await else {
        return render_page(res, base, None, Some("No GeoJSON file uploaded".to_string())).await;
    };

    let raw = match tokio::fs::read_to_string(file.path()).await {
        Ok(r) => r,
        Err(e) => {
            return render_page(res, base, None, Some(format!("Cannot read upload: {e}"))).await;
        }
    };

    let geojson: Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => {
            return render_page(res, base, None, Some(format!("Invalid GeoJSON: {e}"))).await;
        }
    };

    let table = sanitize_identifier(&name);
    let style_kind = style_kind_for_geojson(&geojson);

    let (count, columns) = match import_geojson_into_table(&data_pool, &table, &geojson, true).await
    {
        Ok(r) => r,
        Err(e) => {
            return render_page(res, base, None, Some(format!("Import failed: {e}"))).await;
        }
    };

    let alias = if alias.is_empty() { name.clone() } else { alias };
    let mut fields = vec!["id".to_string()];
    fields.extend(columns);

    // Register (or refresh) the catalog layer for this table.
    let catalog = crate::get_catalog().await;
    let mut catalog = catalog.write().await;
    let existing = catalog
        .find_layer_by_name(&table, StateLayer::Any)
        .map(|l| l.id.clone());

    let layer = {
        let mut layer = build_sqlite_layer(
            &format!("geo_{table}"),
            &table,
            &alias,
            &description,
            &table,
            style_kind,
            fields,
        );
        if let Some(id) = &existing {
            layer.id = id.clone();
        }
        layer
    };

    let result = if existing.is_some() {
        catalog.update_layer(layer).await
    } else {
        catalog.add_layer(layer).await
    };
    drop(catalog);

    if let Err(e) = result {
        return render_page(res, base, None, Some(format!("Catalog update failed: {e}"))).await;
    }

    render_page(
        res,
        base,
        Some(format!(
            "Imported {count} features into layer '{table}'. Preview it from the list below."
        )),
        None,
    )
    .await
}

#[handler]
pub async fn delete_geodata_layer(req: &mut Request, res: &mut Response) -> AppResult<()> {
    let id = req
        .param::<String>("id")
        .ok_or(AppError::RequestParamError("id".to_string()))?;

    let catalog = crate::get_catalog().await;
    let mut catalog = catalog.write().await;
    let table = catalog
        .find_layer_by_id(&id, StateLayer::Any)
        .filter(|l| l.datasource_type == "sqlite")
        .map(|l| l.table_name.clone());

    if let Some(table) = table {
        catalog.delete_layer(id).await?;
        drop(catalog);
        if let Some(pool) = get_db_registry().get_sqlite_pool("default") {
            let table = sanitize_identifier(&table);
            let _ = sqlx::query(sqlx::AssertSqlSafe(format!("DROP TABLE IF EXISTS \"{table}\"")))
                .execute(&pool)
                .await;
        }
    }

    res.render(Redirect::other("/admin/geodata"));
    Ok(())
}
