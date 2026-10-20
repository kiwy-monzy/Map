use bytes::Bytes;
use reqwest::Client;
use salvo::http::{StatusCode, header::HeaderValue};
use salvo::prelude::*;
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::OnceLock;
use tokio::fs;
use tracing::{debug, info, warn};

/// Initialized once at startup from `settings.raster_providers` + `settings.paths.cache`.
pub struct RasterRegistry {
    pub providers: HashMap<String, String>,
    pub cache_dir: PathBuf,
    pub client: Client,
}

static REGISTRY: OnceLock<RasterRegistry> = OnceLock::new();

pub fn init(providers: HashMap<String, String>, cache_dir: impl Into<PathBuf>) {
    info!("raster proxy: {} provider(s): {:?}", providers.len(), providers.keys().collect::<Vec<_>>());
    let cache_dir = cache_dir.into().join("raster");
    if let Err(e) = std::fs::create_dir_all(&cache_dir) {
        warn!("could not create raster cache dir {cache_dir:?}: {e}");
    }
    let client = Client::builder()
        .user_agent(concat!("mvt-server/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .expect("reqwest client");
    let _ = REGISTRY.set(RasterRegistry { providers, cache_dir, client });
}

pub fn registry() -> Option<&'static RasterRegistry> {
    REGISTRY.get()
}

#[derive(Serialize)]
pub struct ProviderEntry {
    pub name: String,
    /// Display label (defaults to name).
    pub label: String,
    /// Tile URL served by this proxy, with `{z}/{x}/{y}` placeholders.
    pub tile_url: String,
    /// Original upstream URL template (for transparency/debugging).
    pub upstream: String,
    /// True if the viewer should treat this as a transparent overlay on top of
    /// the basemap, rather than as a candidate basemap itself.
    pub is_overlay: bool,
    /// Source of the provider config: "config" (config.yaml) or "db" (admin).
    pub source: &'static str,
    pub attribution: Option<String>,
    pub min_zoom: i64,
    pub max_zoom: i64,
}

fn looks_like_image(bytes: &[u8]) -> bool {
    // PNG, JPEG, WebP, GIF magic numbers — guards against caching upstream HTML errors.
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(b"\xff\xd8\xff")
        || (bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a")
}

fn content_type_for(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") { "image/png" }
    else if bytes.starts_with(b"\xff\xd8\xff") { "image/jpeg" }
    else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" { "image/webp" }
    else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") { "image/gif" }
    else { "application/octet-stream" }
}

/// Web-Mercator (EPSG:3857) extent of one tile, in meters, suitable for use as
/// a WMS `BBOX=minx,miny,maxx,maxy` value.
fn merc_bbox(z: u32, x: u32, y: u32) -> (f64, f64, f64, f64) {
    const HALF_EXT: f64 = 20037508.342789244;
    let n = (1u64 << z) as f64;
    let tile_size = (HALF_EXT * 2.0) / n;
    let min_x = x as f64 * tile_size - HALF_EXT;
    let max_x = min_x + tile_size;
    let max_y = HALF_EXT - y as f64 * tile_size;
    let min_y = max_y - tile_size;
    (min_x, min_y, max_x, max_y)
}

/// Replace template placeholders. Supports XYZ (`{z}/{x}/{y}`, optional `{r}`)
/// and WMS-over-tiles (`{bbox-epsg3857}`, `{width}`, `{height}`).
fn expand_template(template: &str, z: u32, x: u32, y: u32) -> String {
    let mut out = template
        .replace("{z}", &z.to_string())
        .replace("{x}", &x.to_string())
        .replace("{y}", &y.to_string())
        .replace("{r}", "");
    if out.contains("{bbox-epsg3857}") || out.contains("{width}") || out.contains("{height}") {
        let (minx, miny, maxx, maxy) = merc_bbox(z, x, y);
        out = out
            .replace("{bbox-epsg3857}", &format!("{minx},{miny},{maxx},{maxy}"))
            .replace("{width}", "256")
            .replace("{height}", "256");
    }
    out
}

fn set_image_headers(res: &mut Response, ct: &'static str) {
    if let Ok(v) = HeaderValue::from_str(ct) {
        res.headers_mut().insert("Content-Type", v);
    }
    res.headers_mut().insert(
        "Cache-Control",
        HeaderValue::from_static("public, max-age=604800, immutable"),
    );
    // Don't hardcode Access-Control-Allow-Origin here — the global CORS
    // middleware mirrors the request origin so it works with credentialed
    // requests. A wildcard "*" is rejected by browsers when the fetch uses
    // `credentials: 'include'` (Tauri viewer / authed sessions).
}

#[handler]
pub async fn serve_tile(req: &mut Request, res: &mut Response) {
    let provider = req.param::<String>("provider").unwrap_or_default();
    let z = req.param::<u32>("z").unwrap_or(0);
    let x = req.param::<u32>("x").unwrap_or(0);
    let y_raw = req.param::<String>("y").unwrap_or_default();
    let y_trim = y_raw.trim_end_matches(".png")
        .trim_end_matches(".jpg")
        .trim_end_matches(".jpeg")
        .trim_end_matches(".webp");
    let y: u32 = match y_trim.parse() {
        Ok(v) => v,
        Err(_) => { res.status_code(StatusCode::BAD_REQUEST); return; }
    };

    let Some(reg) = registry() else {
        res.status_code(StatusCode::INTERNAL_SERVER_ERROR);
        res.render(Text::Plain("raster registry not initialized"));
        return;
    };

    // Resolve provider template from YAML registry first, then fall back to
    // the admin-managed DB table. This lets ops define long-lived providers in
    // config.yaml and lets admins add ad-hoc overlays at runtime.
    let template_owned: String;
    let template: &str = if let Some(t) = reg.providers.get(&provider) {
        t.as_str()
    } else {
        match crate::services::custom_raster::lookup_upstream(crate::get_cf_pool(), &provider).await {
            Ok(Some(t)) => { template_owned = t; template_owned.as_str() }
            _ => {
                res.status_code(StatusCode::NOT_FOUND);
                let known: Vec<&String> = reg.providers.keys().collect();
                res.render(Text::Plain(format!(
                    "unknown raster provider '{provider}'. known (config): {known:?}"
                )));
                return;
            }
        }
    };

    let cache_path = reg.cache_dir.join(&provider).join(z.to_string()).join(x.to_string()).join(format!("{y}.bin"));

    if cache_path.exists() {
        match fs::read(&cache_path).await {
            Ok(bytes) => {
                if !bytes.is_empty() {
                    let ct = content_type_for(&bytes);
                    set_image_headers(res, ct);
                    res.body(salvo::http::ResBody::Once(Bytes::from(bytes)));
                    return;
                }
            }
            Err(e) => warn!("raster cache read {cache_path:?}: {e}"),
        }
    }

    let url = expand_template(template, z, x, y);

    debug!("raster fetch {provider} z{z}/x{x}/y{y} -> {url}");

    let upstream = match reg.client.get(&url).send().await {
        Ok(r) => r,
        Err(e) => {
            warn!("raster upstream {provider} {url}: {e}");
            res.status_code(StatusCode::BAD_GATEWAY);
            return;
        }
    };

    let status = upstream.status();
    if !status.is_success() {
        warn!("raster upstream {provider} returned {status}");
        res.status_code(StatusCode::BAD_GATEWAY);
        return;
    }

    let bytes = match upstream.bytes().await {
        Ok(b) => b,
        Err(e) => {
            warn!("raster upstream body {provider}: {e}");
            res.status_code(StatusCode::BAD_GATEWAY);
            return;
        }
    };

    if looks_like_image(&bytes) {
        if let Some(parent) = cache_path.parent() {
            let _ = fs::create_dir_all(parent).await;
        }
        let _ = fs::write(&cache_path, &bytes).await;
    } else {
        warn!("raster upstream {provider} returned non-image body ({} bytes); not caching", bytes.len());
    }

    let ct = content_type_for(&bytes);
    set_image_headers(res, ct);
    res.body(salvo::http::ResBody::Once(bytes));
}

/// Names hard-coded as overlays (transparent layers, not basemap candidates).
/// Anything else from config.yaml is treated as a basemap; DB-defined providers
/// carry their own `is_overlay` flag.
const CONFIG_OVERLAY_NAMES: &[&str] = &["openseamap", "gebco_depth"];

#[handler]
pub async fn list_providers(req: &mut Request, res: &mut Response) {
    let host = req
        .headers()
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("127.0.0.1:5887");
    let scheme = req.uri().scheme_str().unwrap_or("http");
    let base = format!("{scheme}://{host}");

    let mut entries: Vec<ProviderEntry> = Vec::new();

    // YAML providers
    if let Some(reg) = registry() {
        for (name, upstream) in &reg.providers {
            entries.push(ProviderEntry {
                name: name.clone(),
                label: name.clone(),
                tile_url: format!("{base}/services/raster/{name}/{{z}}/{{x}}/{{y}}.png"),
                upstream: upstream.clone(),
                is_overlay: CONFIG_OVERLAY_NAMES.contains(&name.as_str()),
                source: "config",
                attribution: None,
                min_zoom: 0,
                max_zoom: 19,
            });
        }
    }

    // DB-managed providers (skip any whose name collides with a YAML one — YAML wins)
    let known_names: std::collections::HashSet<String> =
        entries.iter().map(|e| e.name.clone()).collect();
    if let Ok(rows) = crate::services::custom_raster::list_all(crate::get_cf_pool()).await {
        for r in rows {
            if known_names.contains(&r.name) { continue; }
            entries.push(ProviderEntry {
                name: r.name.clone(),
                label: r.label.clone().unwrap_or_else(|| r.name.clone()),
                tile_url: format!("{base}/services/raster/{}/{{z}}/{{x}}/{{y}}.png", r.name),
                upstream: r.tile_url.clone(),
                is_overlay: r.is_overlay != 0,
                source: "db",
                attribution: r.attribution.clone(),
                min_zoom: r.min_zoom,
                max_zoom: r.max_zoom,
            });
        }
    }

    entries.sort_by(|a, b| a.name.cmp(&b.name));
    res.render(Json(entries));
}

