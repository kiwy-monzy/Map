use askama::Template;
use salvo::prelude::*;
use serde::Deserialize;

use crate::{
    config::system_settings::set_setting,
    error::AppResult,
    get_cf_pool, get_db_registry, get_mapbox_api_key, get_mapbox_tileset, set_mapbox_api_key,
    html::utils::{BaseTemplateData, make_base},
    services::mapbox,
};

#[derive(Template)]
#[template(path = "admin/settings.html")]
struct SettingsTemplate {
    base: BaseTemplateData,
    mapbox_api_key: String,
    mapbox_tileset: String,
    message: Option<String>,
    error: Option<String>,
}

fn mask_key(key: &str) -> String {
    if key.len() <= 12 {
        key.to_string()
    } else {
        format!("{}…{}", &key[..8], &key[key.len() - 4..])
    }
}

fn render_page(
    res: &mut Response,
    base: BaseTemplateData,
    message: Option<String>,
    error: Option<String>,
) -> AppResult<()> {
    let template = SettingsTemplate {
        base,
        mapbox_api_key: mask_key(&get_mapbox_api_key()),
        mapbox_tileset: get_mapbox_tileset().to_string(),
        message,
        error,
    };
    res.render(Text::Html(template.render()?));
    Ok(())
}

#[handler]
pub async fn settings_page(res: &mut Response, depot: &mut Depot) -> AppResult<()> {
    let (base, _) = make_base(depot).await;
    render_page(res, base, None, None)
}

#[derive(Deserialize, Extractible, Debug)]
#[salvo(extract(default_source(from = "body")))]
struct ApiKeyForm {
    api_key: String,
}

#[handler]
pub async fn save_api_key(
    res: &mut Response,
    depot: &mut Depot,
    form: ApiKeyForm,
) -> AppResult<()> {
    let (base, _) = make_base(depot).await;
    let key = form.api_key.trim().to_string();
    if key.is_empty() {
        return render_page(res, base, None, Some("API key cannot be empty".to_string()));
    }
    set_setting(get_cf_pool(), "mapbox_api_key", &key).await?;
    set_mapbox_api_key(&key);
    render_page(
        res,
        base,
        Some("Mapbox API key saved. It overrides the config.yaml value from now on.".to_string()),
        None,
    )
}

#[derive(Deserialize, Extractible, Debug)]
#[salvo(extract(default_source(from = "body")))]
struct ImportForm {
    lat: f64,
    lon: f64,
    zoom: Option<u32>,
    radius: Option<u32>,
}

#[handler]
pub async fn mapbox_import(
    res: &mut Response,
    depot: &mut Depot,
    form: ImportForm,
) -> AppResult<()> {
    let (base, _) = make_base(depot).await;

    let Some(data_pool) = get_db_registry().get_sqlite_pool("default") else {
        return render_page(
            res,
            base,
            None,
            Some("Mapbox import requires the default datasource to be SQLite.".to_string()),
        );
    };

    let zoom = form.zoom.unwrap_or(15);
    let radius = form.radius.unwrap_or(1);

    match mapbox::import_buildings_and_roads(&data_pool, form.lat, form.lon, zoom, radius).await {
        Ok(report) => {
            let created = mapbox::ensure_import_layers_registered().await?;
            let mut msg = format!(
                "Imported {} buildings and {} road segments from {} tiles ({} failed).",
                report.buildings, report.roads, report.tiles_fetched, report.tiles_failed
            );
            if !created.is_empty() {
                msg.push_str(&format!(" Created catalog layers: {}.", created.join(", ")));
            }
            render_page(res, base, Some(msg), None)
        }
        Err(e) => render_page(res, base, None, Some(format!("Import failed: {e}"))),
    }
}
