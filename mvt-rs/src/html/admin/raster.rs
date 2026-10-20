//! Admin page for managing custom raster tile providers stored in the DB.
//! Live at /admin/raster — list + add form + delete button.

use askama::Template;
use salvo::prelude::*;
use serde::Deserialize;

use crate::{
    error::AppResult,
    get_cf_pool,
    html::utils::{BaseTemplateData, make_base},
    services::{
        custom_raster::{self, CreateProvider, CustomRasterProvider},
        raster as raster_svc,
    },
};

/// A flat view-model the template can iterate without union types.
pub struct ProviderRow {
    pub id: Option<i64>,
    pub name: String,
    pub label: String,
    pub tile_url: String,
    pub min_zoom: i64,
    pub max_zoom: i64,
    pub is_overlay: bool,
    pub attribution: String,
    pub source: &'static str, // "config" or "db"
}

#[derive(Template)]
#[template(path = "admin/raster.html")]
struct RasterTemplate {
    base: BaseTemplateData,
    /// DB-managed providers (deletable, editable here).
    providers: Vec<CustomRasterProvider>,
    /// Read-only providers from config.yaml + DB combined, for visibility.
    all_providers: Vec<ProviderRow>,
    message: Option<String>,
    error: Option<String>,
}

fn render_page(
    res: &mut Response,
    base: BaseTemplateData,
    providers: Vec<CustomRasterProvider>,
    message: Option<String>,
    error: Option<String>,
) -> AppResult<()> {
    let all_providers = build_combined_list(&providers);
    let t = RasterTemplate { base, providers, all_providers, message, error };
    res.render(Text::Html(t.render()?));
    Ok(())
}

/// Merge YAML-defined providers (from the static registry) with DB ones for a
/// complete admin view. YAML wins on name collisions.
fn build_combined_list(db: &[CustomRasterProvider]) -> Vec<ProviderRow> {
    let mut rows: Vec<ProviderRow> = Vec::new();
    let overlay_yaml: &[&str] = &["openseamap", "gebco_depth"];
    if let Some(reg) = raster_svc::registry() {
        let mut yaml: Vec<(String, String)> =
            reg.providers.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        yaml.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, upstream) in yaml {
            let is_overlay = overlay_yaml.contains(&name.as_str());
            rows.push(ProviderRow {
                id: None,
                name: name.clone(),
                label: name.clone(),
                tile_url: upstream,
                min_zoom: 0,
                max_zoom: 19,
                is_overlay,
                attribution: String::new(),
                source: "config",
            });
        }
    }
    let known: std::collections::HashSet<String> = rows.iter().map(|r| r.name.clone()).collect();
    for c in db {
        if known.contains(&c.name) { continue; }
        rows.push(ProviderRow {
            id: Some(c.id),
            name: c.name.clone(),
            label: c.label.clone().unwrap_or_else(|| c.name.clone()),
            tile_url: c.tile_url.clone(),
            min_zoom: c.min_zoom,
            max_zoom: c.max_zoom,
            is_overlay: c.is_overlay != 0,
            attribution: c.attribution.clone().unwrap_or_default(),
            source: "db",
        });
    }
    rows
}

#[handler]
pub async fn raster_page(res: &mut Response, depot: &mut Depot) -> AppResult<()> {
    let (base, _) = make_base(depot).await;
    let providers = custom_raster::list_all(get_cf_pool()).await.unwrap_or_default();
    render_page(res, base, providers, None, None)
}

#[derive(Deserialize, Extractible, Debug)]
#[salvo(extract(default_source(from = "body")))]
struct AddForm {
    name: String,
    label: Option<String>,
    tile_url: String,
    min_zoom: Option<i64>,
    max_zoom: Option<i64>,
    is_overlay: Option<String>, // checkbox "on" / unset
    attribution: Option<String>,
}

#[handler]
pub async fn create_provider(
    res: &mut Response,
    depot: &mut Depot,
    form: AddForm,
) -> AppResult<()> {
    let (base, _) = make_base(depot).await;
    let input = CreateProvider {
        name: form.name.trim().to_string(),
        label: form.label.filter(|s| !s.trim().is_empty()),
        tile_url: form.tile_url.trim().to_string(),
        min_zoom: form.min_zoom,
        max_zoom: form.max_zoom,
        is_overlay: Some(form.is_overlay.is_some()),
        attribution: form.attribution.filter(|s| !s.trim().is_empty()),
    };
    match custom_raster::create(get_cf_pool(), input).await {
        Ok(p) => {
            let providers = custom_raster::list_all(get_cf_pool()).await.unwrap_or_default();
            render_page(
                res,
                base,
                providers,
                Some(format!(
                    "Added '{}' ({} provider). Viewers will see it on next catalog reload.",
                    p.name,
                    if p.is_overlay != 0 { "overlay" } else { "basemap" }
                )),
                None,
            )
        }
        Err(e) => {
            let providers = custom_raster::list_all(get_cf_pool()).await.unwrap_or_default();
            render_page(res, base, providers, None, Some(format!("Failed: {e}")))
        }
    }
}

#[handler]
pub async fn delete_provider(req: &mut Request, res: &mut Response, depot: &mut Depot) -> AppResult<()> {
    let (base, _) = make_base(depot).await;
    let id: i64 = req.param("id").unwrap_or(0);
    if id > 0 {
        let _ = custom_raster::delete(get_cf_pool(), id).await;
    }
    let providers = custom_raster::list_all(get_cf_pool()).await.unwrap_or_default();
    render_page(res, base, providers, Some(format!("Deleted #{id}")), None)
}
