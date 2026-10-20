//! MarineTraffic REST JSON clients (mobile map tile + info window).
//! `.proto` files describe the JSON shape; `serde_json` parses responses.

pub mod infowindow {
    include!(concat!(env!("OUT_DIR"), "/marinetraffic.infowindow.rs"));
}

pub mod tile_mob {
    include!(concat!(env!("OUT_DIR"), "/marinetraffic.tile_mob.rs"));
}

pub mod serde_tile {
    use super::tile_mob::TileMobVessel;
    use serde::Deserialize;

    pub fn deserialize_data<'de, D>(deserializer: D) -> Result<Vec<TileMobVessel>, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let opt = Option::<Vec<TileMobVessel>>::deserialize(deserializer)?;
        Ok(opt.unwrap_or_default())
    }
}

use infowindow::{InfoWindowJson, ShipRow};
use tile_mob::{GetDataJson4MobResponse, TileMobVessel};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MarineTrafficError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Failed to parse JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Invalid coordinate: {0}")]
    BadCoordinate(String),
    /// Cloudflare blocks non-browser clients without a fresh browser cookie.
    #[error(
        "403 Forbidden (Cloudflare) for {url}\n\
        Fix: (1) Run `python scripts/marinetraffic_cookie_playwright.py` (see scripts/) and press Enter after the map loads, or (2) paste the Cookie header into app data `marinetraffic_cookie.txt` via Tauri `marinetraffic_save_cookie`, or (3) set MARINETRAFFIC_COOKIE / MARINETRAFFIC_COOKIE_FILE. Include __cf_bm (and cf_clearance if present). Cookies expire.\n\
        Optional: MARINETRAFFIC_USER_AGENT, MARINETRAFFIC_HTTP2=1 (reqwest).\n\
        Auto-cookie retry was attempted but Cloudflare still blocked the request."
    )]
    Cloudflare403 { url: String },
    #[error("HTTP {status} for {url}")]
    BadHttpStatus { status: u16, url: String },
}

const INFO_WINDOW_BASE: &str = "https://www.marinetraffic.com/en/ais/get_info_window_json";
const TILE_MOB_BASE: &str = "https://www.marinetraffic.com/getData/get_data_json_4_mob";
/// Desktop / web map tiles (same `z/X/Y` path as mobile; browser `Referer` + cookies required).
const TILE_WEB_BASE: &str = "https://www.marinetraffic.com/getData/get_data_json_4";

/// Mobile tile API (`get_data_json_4_mob` + iOS-style headers) is the default — matches what usually works without Cloudflare browser cookies.
/// Set `MARINETRAFFIC_TILE_API=web` for desktop `get_data_json_4` + browser-like headers (needs cookie / clearance more often).
pub fn tile_api_is_mob() -> bool {
    match std::env::var("MARINETRAFFIC_TILE_API") {
        Ok(v) if v.eq_ignore_ascii_case("web") => false,
        Ok(_) | Err(_) => true,
    }
}

/// `Referer` the site sends with tile XHR (must match your map view for fewer blocks).
pub fn marinetraffic_referer_from_view(lat: f64, lng: f64, zoom: f64) -> String {
    let z = zoom.round().clamp(1.0, 22.0) as i32;
    format!(
        "https://www.marinetraffic.com/en/ais/home/centerx:{:.6}/centery:{:.6}/zoom:{z}",
        lng, lat
    )
}

/// Tile URL: [`TILE_MOB_BASE`] by default; [`TILE_WEB_BASE`] when `MARINETRAFFIC_TILE_API=web`.
pub fn tile_data_url(z: u32, x: u32, y: u32, station: u32, cb_ms: u128) -> String {
    let base = if tile_api_is_mob() {
        TILE_MOB_BASE
    } else {
        TILE_WEB_BASE
    };
    format!("{base}/z:{z}/X:{x}/Y:{y}/station:{station}?cb={cb_ms}")
}

/// Default `vessel-image` header (same as MarineTraffic iOS template).
pub const DEFAULT_VESSEL_IMAGE: &str = "339f89c84a559f573636a47ff8daed0d3308";

/// Max response body stored in [`HttpProbe`] (avoids huge IPC / logs).
pub const PROBE_BODY_MAX_BYTES: usize = 512 * 1024;

/// Build a reqwest client matching curl's behaviour: HTTP/1.1 + native TLS + clean headers.
///
/// `default_headers(empty)` prevents reqwest from injecting its own `Accept: */*`.
/// We set all headers explicitly per-request in `apply_mobile_headers` /
/// `apply_browser_tile_headers` to match curl exactly.
///
/// `gzip(true)` still handles transparent response decompression; we send
/// `Accept-Encoding: gzip` explicitly in the per-request headers.
///
/// Set `MARINETRAFFIC_HTTP2=1` to opt back into HTTP/2.
pub fn build_default_client() -> reqwest::Client {
    let mut b = reqwest::Client::builder()
        .default_headers(reqwest::header::HeaderMap::new())
        .gzip(true);
    let use_h2 = std::env::var("MARINETRAFFIC_HTTP2")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if !use_h2 {
        b = b.http1_only();
    }
    b.build().expect("reqwest client")
}

/// Fetch a MarineTraffic URL via the system `curl` binary (same TLS fingerprint as the bash script).
///
/// reqwest's TLS stack (even with native-tls/SCHANNEL) produces a different JA3 fingerprint
/// than curl, so Cloudflare blocks it.  Shelling out to curl is the reliable workaround.
fn curl_fetch(url: &str, cookie: Option<&str>) -> Result<Vec<u8>, MarineTrafficError> {
    let ua = std::env::var("MARINETRAFFIC_USER_AGENT")
        .unwrap_or_else(|_| "MarineTraffic/5.1.10 (iOS)".to_string());
    let vimg = std::env::var("MARINETRAFFIC_VESSEL_IMAGE")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_VESSEL_IMAGE.to_string());

    let mut cmd = std::process::Command::new("curl");
    cmd.args(["-sS", "--compressed"])
        .args(["-H", "accept: application/json"])
        .args(["-H", "origin: https://www.marinetraffic.com"])
        .args(["-H", "is_mobile_v2: true"])
        .args(["-H", "referer: https://www.marinetraffic.com/"])
        .args(["-H", "is-mobile: true"])
        .args(["-H", &format!("user-agent: {ua}")])
        .args(["-H", "x-app-version: 5.1.10"])
        .args(["-H", "accept-encoding: gzip"])
        .args(["-H", "x-requested-with: XMLHttpRequest"])
        .args(["-H", &format!("vessel-image: {vimg}")]);

    if let Some(c) = cookie.filter(|s| !s.is_empty()) {
        cmd.args(["-H", &format!("cookie: {c}")]);
    }

    // Write HTTP status code to stderr so we can separate it from body
    cmd.args(["-w", "\n%{http_code}"])
        .arg(url);

    let output = match cmd.output() {
        Ok(o) => o,
        Err(_) => {
            // curl binary not found — fall through to original error
            return Err(MarineTrafficError::Cloudflare403 {
                url: url.to_string(),
            });
        }
    };

    let stdout = output.stdout;
    // Last line of stdout is the HTTP status code (from -w)
    let body_end = stdout.iter().rposition(|&b| b == b'\n').unwrap_or(stdout.len());
    let status_str = std::str::from_utf8(&stdout[body_end..]).unwrap_or("").trim();
    let status: u16 = status_str.parse().unwrap_or(0);
    let body = &stdout[..body_end];

    if (200..300).contains(&status) {
        Ok(body.to_vec())
    } else if status == 403 {
        Err(MarineTrafficError::Cloudflare403 {
            url: url.to_string(),
        })
    } else {
        Err(MarineTrafficError::BadHttpStatus {
            status,
            url: url.to_string(),
        })
    }
}

/// Full tile URL (matches mobile path `.../z:{z}/X:{x}/Y:{y}/station:{n}?cb=...`).
pub fn tile_mob_url(z: u32, x: u32, y: u32, station: u32, cb_ms: u128) -> String {
    format!("{TILE_MOB_BASE}/z:{z}/X:{x}/Y:{y}/station:{station}?cb={cb_ms}")
}

/// Full info-window URL with query string.
pub fn info_window_url(asset_type: &str, area_id: &str) -> Result<String, MarineTrafficError> {
    let u = reqwest::Url::parse_with_params(
        INFO_WINDOW_BASE,
        &[("asset_type", asset_type), ("id", area_id)],
    )
    .map_err(|e| MarineTrafficError::BadCoordinate(e.to_string()))?;
    Ok(u.into())
}

fn apply_mobile_headers(
    mut req: reqwest::RequestBuilder,
    cookie: Option<&str>,
    vessel_image_override: Option<&str>,
) -> reqwest::RequestBuilder {
    let vimg = vessel_image_override
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .or_else(|| std::env::var("MARINETRAFFIC_VESSEL_IMAGE").ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| DEFAULT_VESSEL_IMAGE.to_string());

    let ua = std::env::var("MARINETRAFFIC_USER_AGENT").unwrap_or_else(|_| {
        "MarineTraffic/5.1.10 (iOS)".to_string()
    });

    req = req
        .header(
            reqwest::header::ACCEPT,
            reqwest::header::HeaderValue::from_static("application/json"),
        )
        .header("origin", "https://www.marinetraffic.com")
        .header("is_mobile_v2", "true")
        .header("referer", "https://www.marinetraffic.com/")
        .header("is-mobile", "true")
        .header(reqwest::header::USER_AGENT, ua.as_str())
        .header("x-app-version", "5.1.10")
        .header("accept-encoding", "gzip")
        .header("x-requested-with", "XMLHttpRequest")
        .header("vessel-image", vimg.as_str());

    if let Some(c) = cookie.filter(|s| !s.is_empty()) {
        req = req.header(reqwest::header::COOKIE, c);
    }

    req
}

/// Browser-style headers for [`TILE_WEB_BASE`] (matches typical `get_data_json_4` XHR).
fn apply_browser_tile_headers(
    mut req: reqwest::RequestBuilder,
    cookie: Option<&str>,
    referer: &str,
) -> reqwest::RequestBuilder {
    let ua = std::env::var("MARINETRAFFIC_USER_AGENT").unwrap_or_else(|_| {
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
            .to_string()
    });

    req = req
        .header("accept", "*/*")
        .header("accept-language", "en-US,en;q=0.9")
        .header("cache-control", "no-cache")
        .header("pragma", "no-cache")
        .header("priority", "u=1, i")
        .header("referer", referer)
        .header(
            "sec-ch-ua",
            r#""Chromium";v="131", "Not_A Brand";v="24""#,
        )
        .header("sec-ch-ua-mobile", "?0")
        .header("sec-ch-ua-platform", "\"Windows\"")
        .header("sec-fetch-dest", "empty")
        .header("sec-fetch-mode", "cors")
        .header("sec-fetch-site", "same-origin")
        .header("x-requested-with", "XMLHttpRequest")
        .header(reqwest::header::USER_AGENT, ua.as_str());

    if let Some(c) = cookie.filter(|s| !s.is_empty()) {
        req = req.header(reqwest::header::COOKIE, c);
    }

    req
}

/// Raw HTTP result for debugging (does not require JSON / 2xx).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpProbe {
    pub url: String,
    pub status: u16,
    pub body: String,
    pub body_truncated: bool,
    pub body_bytes: usize,
}

/// GET with full mobile headers; returns status and body (see [`PROBE_BODY_MAX_BYTES`]).
pub async fn probe_url_mobile(
    client: &reqwest::Client,
    url: impl AsRef<str>,
    cookie: Option<&str>,
) -> Result<HttpProbe, MarineTrafficError> {
    let url_s = url.as_ref().to_string();
    let url_parsed = url_s
        .parse::<reqwest::Url>()
        .map_err(|e| MarineTrafficError::BadCoordinate(e.to_string()))?;
    let req = apply_mobile_headers(client.get(url_parsed), cookie, None);
    let resp = req.send().await?;
    let status = resp.status().as_u16();
    let bytes = resp.bytes().await?;
    let len = bytes.len();
    let (body, truncated) = if len <= PROBE_BODY_MAX_BYTES {
        (String::from_utf8_lossy(&bytes).into_owned(), false)
    } else {
        let slice = &bytes[..PROBE_BODY_MAX_BYTES];
        (
            format!(
                "{}\n\n... [{} more bytes truncated]",
                String::from_utf8_lossy(slice),
                len - PROBE_BODY_MAX_BYTES
            ),
            true,
        )
    };
    Ok(HttpProbe {
        url: url_s,
        status,
        body,
        body_truncated: truncated,
        body_bytes: len,
    })
}

/// Probe tile endpoint (uses same URL + headers as [`fetch_tile_mob`]).
pub async fn probe_tile_mob(
    client: &reqwest::Client,
    z: u32,
    x: u32,
    y: u32,
    station: u32,
    cookie: Option<&str>,
    view_lat: f64,
    view_lng: f64,
    view_zoom: f64,
) -> Result<HttpProbe, MarineTrafficError> {
    let cb = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let url = tile_data_url(z, x, y, station, cb);
    let url_parsed = url
        .parse::<reqwest::Url>()
        .map_err(|e| MarineTrafficError::BadCoordinate(e.to_string()))?;
    let referer = marinetraffic_referer_from_view(view_lat, view_lng, view_zoom);
    let req = client.get(url_parsed);
    let req = if tile_api_is_mob() {
        apply_mobile_headers(req, cookie, None)
    } else {
        apply_browser_tile_headers(req, cookie, &referer)
    };
    let resp = req.send().await?;
    let status = resp.status().as_u16();
    let bytes = resp.bytes().await?;
    let len = bytes.len();
    let (body, truncated) = if len <= PROBE_BODY_MAX_BYTES {
        (String::from_utf8_lossy(&bytes).into_owned(), false)
    } else {
        let slice = &bytes[..PROBE_BODY_MAX_BYTES];
        (
            format!(
                "{}\n\n... [{} more bytes truncated]",
                String::from_utf8_lossy(slice),
                len - PROBE_BODY_MAX_BYTES
            ),
            true,
        )
    };
    Ok(HttpProbe {
        url,
        status,
        body,
        body_truncated: truncated,
        body_bytes: len,
    })
}

/// Probe info-window endpoint.
pub async fn probe_info_window(
    client: &reqwest::Client,
    asset_type: &str,
    area_id: &str,
    cookie: Option<&str>,
) -> Result<HttpProbe, MarineTrafficError> {
    let url = info_window_url(asset_type, area_id)?;
    probe_url_mobile(client, &url, cookie).await
}

/// Parse cookie text file: skip blank lines and `#` comments (same as Python/bash helpers).
pub fn parse_marinetraffic_cookie_text(raw: &str) -> Option<String> {
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if lines.is_empty() {
        return None;
    }
    let s = if lines.len() == 1 {
        lines[0].to_string()
    } else {
        lines.join("; ")
    };
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

fn try_read_cookie_file(path: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| parse_marinetraffic_cookie_text(&raw))
}

/// After [`resolve_cookie`], try `extra_paths` (e.g. Tauri `app_data_dir/marinetraffic_cookie.txt`).
pub fn resolve_cookie_extended(
    cookie: Option<&str>,
    extra_paths: &[std::path::PathBuf],
) -> Option<String> {
    if let Some(c) = resolve_cookie(cookie) {
        return Some(c);
    }
    for p in extra_paths {
        if let Some(c) = try_read_cookie_file(p) {
            return Some(c);
        }
    }
    None
}

fn default_marinetraffic_cookie_paths() -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        out.push(cwd.join("scripts").join("marinetraffic_cookie.txt"));
        out.push(cwd.join("marinetraffic_cookie.txt"));
        // `tauri dev` / `cargo run` cwd is often `src-tauri`
        out.push(cwd.join("..").join("scripts").join("marinetraffic_cookie.txt"));
    }
    out
}

/// Resolve cookie: explicit arg, then `MARINETRAFFIC_COOKIE`, then `MARINETRAFFIC_COOKIE_FILE`,
/// then the first existing file among [`default_marinetraffic_cookie_paths`] (Python helper layout).
pub fn resolve_cookie(cookie: Option<&str>) -> Option<String> {
    if let Some(s) = cookie {
        let t = s.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    if let Ok(s) = std::env::var("MARINETRAFFIC_COOKIE") {
        let t = s.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    if let Ok(path) = std::env::var("MARINETRAFFIC_COOKIE_FILE") {
        let path = path.trim();
        if !path.is_empty() {
            if let Some(c) = try_read_cookie_file(std::path::Path::new(path)) {
                return Some(c);
            }
        }
    }
    for p in default_marinetraffic_cookie_paths() {
        if p.is_file() {
            if let Some(c) = try_read_cookie_file(&p) {
                return Some(c);
            }
        }
    }
    None
}

async fn send_get_expect_ok(
    req: reqwest::RequestBuilder,
) -> Result<Vec<u8>, MarineTrafficError> {
    let resp = req.send().await?;
    let status = resp.status();
    let url = resp.url().to_string();
    let body = resp.bytes().await.map_err(MarineTrafficError::Http)?;
    if status.is_success() {
        return Ok(body.to_vec());
    }
    if status == reqwest::StatusCode::FORBIDDEN {
        return Err(MarineTrafficError::Cloudflare403 { url });
    }
    Err(MarineTrafficError::BadHttpStatus {
        status: status.as_u16(),
        url,
    })
}

/// Optional `vessel-image` header (mobile app fingerprint).
pub fn resolve_vessel_image() -> Option<String> {
    std::env::var("MARINETRAFFIC_VESSEL_IMAGE").ok().filter(|s| !s.is_empty())
}

/// GET get_info_window_json — detailed rows for a cluster / area id.
/// On 403, retries via the system `curl` binary (different TLS fingerprint bypasses Cloudflare).
pub async fn fetch_info_window(
    client: &reqwest::Client,
    asset_type: &str,
    area_id: &str,
    cookie: Option<&str>,
) -> Result<InfoWindowJson, MarineTrafficError> {
    let url_s = info_window_url(asset_type, area_id)?;
    let url = url_s
        .parse::<reqwest::Url>()
        .map_err(|e| MarineTrafficError::BadCoordinate(e.to_string()))?;

    let req = apply_mobile_headers(client.get(url), cookie, None);
    match send_get_expect_ok(req).await {
        Ok(bytes) => {
            let parsed: InfoWindowJson = serde_json::from_slice(&bytes)?;
            Ok(parsed)
        }
        Err(MarineTrafficError::Cloudflare403 { .. }) => {
            // reqwest blocked by Cloudflare TLS fingerprint — fall back to system curl
            let bytes = curl_fetch(&url_s, cookie)?;
            let parsed: InfoWindowJson = serde_json::from_slice(&bytes)?;
            Ok(parsed)
        }
        Err(e) => Err(e),
    }
}

/// GET `get_info_window_json?asset_type=ship&id={ship_id}` — returns **raw JSON**
/// so the UI can consume all fields (photos, voyage, ports, draught, etc.) without proto mapping.
pub async fn fetch_vessel_detail_raw(
    client: &reqwest::Client,
    ship_id: &str,
    cookie: Option<&str>,
) -> Result<serde_json::Value, MarineTrafficError> {
    let url_s = info_window_url("ship", ship_id)?;
    let url = url_s
        .parse::<reqwest::Url>()
        .map_err(|e| MarineTrafficError::BadCoordinate(e.to_string()))?;

    let req = apply_mobile_headers(client.get(url), cookie, None);
    match send_get_expect_ok(req).await {
        Ok(bytes) => {
            let v: serde_json::Value = serde_json::from_slice(&bytes)?;
            Ok(v)
        }
        Err(MarineTrafficError::Cloudflare403 { .. }) => {
            let bytes = curl_fetch(&url_s, cookie)?;
            let v: serde_json::Value = serde_json::from_slice(&bytes)?;
            Ok(v)
        }
        Err(e) => Err(e),
    }
}

/// MarineTraffic track URLs use path segments like `stdate:2026-04-03%2002:08` (space → `%20`).
fn encode_track_path_segment(s: &str) -> String {
    s.replace(' ', "%20")
}

/// GET `gettrackjson/shipid:{id}/stdate:{start}/endate:{end}/trackorigin:livetrack`
/// Returns raw JSON array of position points.
pub async fn fetch_vessel_track(
    client: &reqwest::Client,
    ship_id: &str,
    start_date: &str,
    end_date: &str,
    cookie: Option<&str>,
) -> Result<serde_json::Value, MarineTrafficError> {
    let start_enc = encode_track_path_segment(start_date);
    let end_enc = encode_track_path_segment(end_date);
    let url_s = format!(
        "https://www.marinetraffic.com/map/gettrackjson/shipid:{ship_id}/stdate:{start}/endate:{end}/trackorigin:livetrack",
        ship_id = ship_id,
        start = start_enc,
        end = end_enc,
    );
    let url = url_s
        .parse::<reqwest::Url>()
        .map_err(|e| MarineTrafficError::BadCoordinate(e.to_string()))?;

    // `gettrackjson` is loaded from the web map UI; browser-like headers + cookie match DevTools/curl.
    let req = apply_map_track_headers(client.get(url.clone()), cookie);
    match send_get_expect_ok(req).await {
        Ok(bytes) => {
            let v: serde_json::Value = serde_json::from_slice(&bytes)?;
            Ok(v)
        }
        Err(MarineTrafficError::Cloudflare403 { .. }) => {
            let bytes = curl_fetch(&url_s, cookie)?;
            let v: serde_json::Value = serde_json::from_slice(&bytes)?;
            Ok(v)
        }
        Err(e) => Err(e),
    }
}

/// Headers for `/map/gettrackjson/...` (same-origin XHR from the map page).
fn apply_map_track_headers(
    mut req: reqwest::RequestBuilder,
    cookie: Option<&str>,
) -> reqwest::RequestBuilder {
    let ua = std::env::var("MARINETRAFFIC_USER_AGENT").unwrap_or_else(|_| {
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
            .to_string()
    });
    let referer = std::env::var("MARINETRAFFIC_TRACK_REFERER").unwrap_or_else(|_| {
        "https://www.marinetraffic.com/en/ais/home/centerx:12.0/centery:42.0/zoom:6".to_string()
    });
    req = req
        .header("accept", "application/json, text/javascript, */*; q=0.01")
        .header("accept-language", "en-US,en;q=0.9")
        .header("cache-control", "no-cache")
        .header("pragma", "no-cache")
        .header("referer", referer.as_str())
        .header("sec-ch-ua", r#""Chromium";v="131", "Not_A Brand";v="24""#)
        .header("sec-ch-ua-mobile", "?0")
        .header("sec-ch-ua-platform", "\"Windows\"")
        .header("sec-fetch-dest", "empty")
        .header("sec-fetch-mode", "cors")
        .header("sec-fetch-site", "same-origin")
        .header("x-requested-with", "XMLHttpRequest")
        .header(reqwest::header::USER_AGENT, ua.as_str());
    if let Some(c) = cookie.filter(|s| !s.is_empty()) {
        req = req.header(reqwest::header::COOKIE, c);
    }
    req
}

/// GET map tile (`get_data_json_4` or `get_data_json_4_mob`) — ships in XYZ cell.
/// On 403, retries via the system `curl` binary (different TLS fingerprint bypasses Cloudflare).
pub async fn fetch_tile_mob(
    client: &reqwest::Client,
    z: u32,
    x: u32,
    y: u32,
    station: u32,
    cookie: Option<&str>,
    map_referer: &str,
) -> Result<TileMobParsed, MarineTrafficError> {
    let cb = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let url_s = tile_data_url(z, x, y, station, cb);
    let url = url_s
        .parse::<reqwest::Url>()
        .map_err(|e| MarineTrafficError::BadCoordinate(e.to_string()))?;

    let build_req = |ck: Option<&str>| {
        let req = client.get(url.clone());
        if tile_api_is_mob() {
            apply_mobile_headers(req, ck, None)
        } else {
            apply_browser_tile_headers(req, ck, map_referer)
        }
    };

    match send_get_expect_ok(build_req(cookie)).await {
        Ok(bytes) => parse_tile_mob_response(&bytes),
        Err(MarineTrafficError::Cloudflare403 { .. }) => {
            // reqwest blocked by Cloudflare TLS fingerprint — fall back to system curl
            let bytes = curl_fetch(&url_s, cookie)?;
            parse_tile_mob_response(&bytes)
        }
        Err(e) => Err(e),
    }
}

/// Live `get_data_json_4_mob` often returns the same JSON shape as [`InfoWindowJson`] (`type` + `data.rows`);
/// some builds use [`GetDataJson4MobResponse`] (`DATA` array).
#[derive(Debug, Clone)]
pub enum TileMobParsed {
    LegacyMob(GetDataJson4MobResponse),
    InfoWindowStyle(InfoWindowJson),
}

impl TileMobParsed {
    pub fn markers(&self) -> Result<Vec<ShipMarker>, MarineTrafficError> {
        match self {
            Self::LegacyMob(m) => markers_from_tile_mob(m),
            Self::InfoWindowStyle(i) => markers_from_info_window(i),
        }
    }

    pub fn cluster(&self) -> Option<String> {
        match self {
            Self::LegacyMob(m) => m.cluster.clone(),
            Self::InfoWindowStyle(_) => None,
        }
    }

    pub fn timestamp(&self) -> Option<String> {
        match self {
            Self::LegacyMob(m) => m.timestamp.clone(),
            Self::InfoWindowStyle(_) => None,
        }
    }

    pub fn station_json(&self) -> Option<String> {
        match self {
            Self::LegacyMob(m) => m.station.clone(),
            Self::InfoWindowStyle(_) => None,
        }
    }

    pub fn area_ships(&self) -> Option<i32> {
        match self {
            Self::LegacyMob(_) => None,
            Self::InfoWindowStyle(i) => i.data.as_ref().map(|d| d.area_ships),
        }
    }
}

/// Detect tile JSON variant (checks for top-level `DATA` vs `data` / `type`).
pub fn parse_tile_mob_response(bytes: &[u8]) -> Result<TileMobParsed, MarineTrafficError> {
    let v: serde_json::Value = serde_json::from_slice(bytes)?;
    if v.get("DATA").is_some() {
        Ok(TileMobParsed::LegacyMob(
            serde_json::from_value(v).map_err(MarineTrafficError::Json)?,
        ))
    } else {
        Ok(TileMobParsed::InfoWindowStyle(
            serde_json::from_value(v).map_err(MarineTrafficError::Json)?,
        ))
    }
}

/// Web Mercator tile (same scheme as Mapbox/Slippy map); `z` clamped internally.
pub fn lng_lat_to_tile_xy(lng: f64, lat: f64, z: u32) -> (u32, u32) {
    let z = z.min(22);
    let n = (1u64 << z) as f64;
    let x = (((lng + 180.0) / 360.0) * n).floor() as i64;
    let lat_rad = lat.to_radians();
    let y = ((1.0 - ((lat_rad.tan() + 1.0 / lat_rad.cos()).ln()) / std::f64::consts::PI) / 2.0
        * n)
        .floor() as i64;
    let mask = (1i64 << z) - 1;
    let x = (x & mask) as u32;
    let y = (y & mask) as u32;
    (x, y)
}

/// WGS84 center of tile `(x, y, z)` — `(longitude, latitude)` in degrees.
pub fn lng_lat_at_tile_center(x: u32, y: u32, z: u32) -> (f64, f64) {
    let z = z.min(22);
    let n = (1u64 << z) as f64;
    let lng = ((x as f64 + 0.5) / n) * 360.0 - 180.0;
    let lat = (std::f64::consts::PI * (1.0 - 2.0 * (y as f64 + 0.5) / n))
        .sinh()
        .atan()
        .to_degrees();
    (lng, lat)
}

pub fn zoom_to_z(zoom: f64) -> u32 {
    let z = zoom.floor() as i32;
    z.clamp(1, 18) as u32
}

/// Stable DTO for the UI / Tauri.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShipMarker {
    pub ship_id: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    /// AIS ship type code (1,3,4,6,7,8,…).
    pub shiptype: i32,
    pub speed_kn: Option<f64>,
    pub course_deg: Option<f64>,
    pub heading_deg: Option<f64>,
    pub destination: String,
    pub flag: String,
    pub length_m: Option<f64>,
    pub width_m: Option<f64>,
    /// GT ship-type sub-code (info-window only: 11=container, 21=oil tanker, 88=unknown tanker …).
    pub gt_shiptype: Option<i32>,
    /// Distance from bow to AIS antenna reference point (metres).
    pub l_fore: Option<f64>,
    /// Distance from port side to AIS antenna reference point (metres).
    pub w_left: Option<f64>,
    /// Rate of turn (degrees / minute).
    pub rot: Option<f64>,
    /// Deadweight tonnage.
    pub dwt: Option<f64>,
}

fn parse_f64(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    t.parse().ok()
}

impl ShipMarker {
    pub fn try_from_info_row(row: &ShipRow) -> Result<Self, MarineTrafficError> {
        let lat = parse_f64(&row.lat).ok_or_else(|| {
            MarineTrafficError::BadCoordinate(format!("LAT {:?}", row.lat))
        })?;
        let lon = parse_f64(&row.lon).ok_or_else(|| {
            MarineTrafficError::BadCoordinate(format!("LON {:?}", row.lon))
        })?;
        let shiptype = row.shiptype.trim().parse().unwrap_or(1);

        Ok(ShipMarker {
            ship_id: row.ship_id.clone(),
            name: row.shipname.clone(),
            lat,
            lon,
            shiptype,
            speed_kn: row.speed.as_deref().and_then(parse_f64),
            course_deg: row.course.as_deref().and_then(parse_f64),
            heading_deg: row.heading.as_deref().and_then(parse_f64),
            destination: row.destination.clone().unwrap_or_default(),
            flag: row.flag.clone().unwrap_or_default(),
            length_m: row.length.as_deref().and_then(parse_f64),
            width_m: row.width.as_deref().and_then(parse_f64),
            gt_shiptype: row.gt_shiptype.as_deref().and_then(|s| s.trim().parse().ok()),
            l_fore: row.l_fore.as_deref().and_then(parse_f64),
            w_left: row.w_left.as_deref().and_then(parse_f64),
            rot: row.rot.as_deref().and_then(parse_f64),
            dwt: row.dwt.as_deref().and_then(parse_f64),
        })
    }

    pub fn try_from_tile_vessel(v: &TileMobVessel) -> Result<Self, MarineTrafficError> {
        let lat = parse_f64(&v.lat).ok_or_else(|| {
            MarineTrafficError::BadCoordinate(format!("LAT {:?}", v.lat))
        })?;
        let lon = parse_f64(&v.lon).ok_or_else(|| {
            MarineTrafficError::BadCoordinate(format!("LON {:?}", v.lon))
        })?;
        // Missing SHIPTYPE in tile JSON must not default to AIS "1" — the map UI maps type 1 to
        // navigation aids (red diamonds). Use 0 (not available / unknown) when absent.
        let shiptype = v
            .shiptype
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);

        Ok(ShipMarker {
            ship_id: v.ship_id.clone(),
            name: v
                .shipname
                .clone()
                .unwrap_or_else(|| format!("Ship {}", v.ship_id)),
            lat,
            lon,
            shiptype,
            speed_kn: v.speed.as_deref().and_then(parse_f64),
            course_deg: v.course.as_deref().and_then(parse_f64),
            heading_deg: v.heading.as_deref().and_then(parse_f64),
            destination: v.destination.clone().unwrap_or_default(),
            flag: v.flag.clone().unwrap_or_default(),
            length_m: v.length.as_deref().and_then(parse_f64),
            width_m: v.width.as_deref().and_then(parse_f64),
            gt_shiptype: None, // tile API does not provide GT_SHIPTYPE
            l_fore: None,
            w_left: None,
            rot: v.rot.as_deref().and_then(parse_f64),
            dwt: None,
        })
    }
}

pub fn markers_from_info_window(
    resp: &InfoWindowJson,
) -> Result<Vec<ShipMarker>, MarineTrafficError> {
    let Some(data) = resp.data.as_ref() else {
        return Ok(Vec::new());
    };
    data.rows
        .iter()
        .map(ShipMarker::try_from_info_row)
        .collect()
}

pub fn markers_from_tile_mob(
    resp: &GetDataJson4MobResponse,
) -> Result<Vec<ShipMarker>, MarineTrafficError> {
    resp.data.iter().map(ShipMarker::try_from_tile_vessel).collect()
}

/// MarineTraffic tile XY from lat/lng.
///
/// MarineTraffic's tile scheme is offset by 1: their `z:13/X:…/Y:…` URL uses
/// tile coordinates from standard Web Mercator zoom `z-1`.
/// Example: Dar es Salaam at z=13 → standard XY = (4990,4252), MarineTraffic XY = (2495,2125).
pub fn mt_tile_xy(lng: f64, lat: f64, z: u32) -> (u32, u32) {
    lng_lat_to_tile_xy(lng, lat, z.saturating_sub(1))
}

/// Fetch tile for current map center (single XYZ cell).
pub async fn fetch_ships_for_viewport(
    client: &reqwest::Client,
    lat: f64,
    lng: f64,
    zoom: f64,
    station: u32,
    cookie: Option<&str>,
) -> Result<TileMobParsed, MarineTrafficError> {
    let z = zoom_to_z(zoom);
    let (x, y) = mt_tile_xy(lng, lat, z);
    let referer = marinetraffic_referer_from_view(lat, lng, zoom);
    fetch_tile_mob(client, z, x, y, station, cookie, &referer).await
}

// --- MarineTraffic AIS Data API (40-char API key from account → API Services; not browser cookie) ---

/// Base URL for fleet endpoints, e.g. `https://services.marinetraffic.com/api`.
pub fn ais_api_base() -> String {
    std::env::var("MARINETRAFFIC_AIS_API_BASE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "https://services.marinetraffic.com/api".to_string())
}

/// `GET …/getfleets/{api_key}?protocol=json`
pub async fn ais_fetch_fleets_list(
    client: &reqwest::Client,
    api_key: &str,
) -> Result<serde_json::Value, MarineTrafficError> {
    let base = ais_api_base().trim_end_matches('/').to_string();
    let url_s = format!("{base}/getfleets/{api_key}?protocol=json");
    let url = url_s
        .parse::<reqwest::Url>()
        .map_err(|e| MarineTrafficError::BadCoordinate(e.to_string()))?;
    let resp = client.get(url).send().await?;
    let status = resp.status();
    let final_url = resp.url().to_string();
    let body = resp.text().await?;
    if status.is_success() {
        serde_json::from_str(&body).map_err(MarineTrafficError::Json)
    } else {
        Err(MarineTrafficError::BadHttpStatus {
            status: status.as_u16(),
            url: final_url,
        })
    }
}

/// `GET …/setfleet/{api_key}?…` — add/update/remove a vessel in your fleet ([docs](https://servicedocs.marinetraffic.com/tag/Fleets/)).
pub async fn ais_fleet_set_ship(
    client: &reqwest::Client,
    api_key: &str,
    ship_id: Option<&str>,
    mmsi: Option<&str>,
    imo: Option<&str>,
    fleet_id: Option<&str>,
    active: i32,
    delete_entry: bool,
) -> Result<String, MarineTrafficError> {
    let base = ais_api_base().trim_end_matches('/').to_string();
    let path = format!("{base}/setfleet/{api_key}");
    let mut url = reqwest::Url::parse(&path)
        .map_err(|e| MarineTrafficError::BadCoordinate(e.to_string()))?;
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("active", &active.to_string());
        if delete_entry {
            q.append_pair("delete", "1");
        }
        if let Some(s) = ship_id.filter(|s| !s.is_empty()) {
            q.append_pair("shipid", s);
        }
        if let Some(s) = mmsi.filter(|s| !s.is_empty()) {
            q.append_pair("mmsi", s);
        }
        if let Some(s) = imo.filter(|s| !s.is_empty()) {
            q.append_pair("imo", s);
        }
        if let Some(s) = fleet_id.filter(|s| !s.is_empty()) {
            q.append_pair("fleet_id", s);
        }
    }
    let resp = client.get(url.clone()).send().await?;
    let status = resp.status();
    let body = resp.text().await?;
    if status.is_success() {
        Ok(body)
    } else {
        Err(MarineTrafficError::BadHttpStatus {
            status: status.as_u16(),
            url: url.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_info_window_json() {
        let j = r#"{"type":1,"data":{"rows":[{"LAT":"-6.82","LON":"39.28","SPEED":"0","COURSE":null,"HEADING":null,"ELAPSED":"1","DESTINATION":"X","FLAG":"TZ","LENGTH":"10","SHIPNAME":"TEST","SHIPTYPE":"7","SHIP_ID":"1","WIDTH":"2","L_FORE":"0","W_LEFT":"0","INVALID_DIMENSIONS":"0"}],"areaShips":1}}"#;
        let v: InfoWindowJson = serde_json::from_str(j).unwrap();
        assert_eq!(v.result_type, 1);
        assert_eq!(v.data.as_ref().map(|d| d.area_ships), Some(1));
        let m = markers_from_info_window(&v).unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].shiptype, 7);
    }

    #[test]
    fn parses_tile_mob_json() {
        let j = r#"{"DATA":[{"SHIP_ID":"42","LAT":"-6.82","LON":"39.28","SHIPTYPE":"7","SPEED":"5","SHIPNAME":"TILE"}],"TS":"123"}"#;
        let v: GetDataJson4MobResponse = serde_json::from_str(j).unwrap();
        assert_eq!(v.data.len(), 1);
        let m = markers_from_tile_mob(&v).unwrap();
        assert_eq!(m[0].ship_id, "42");
        assert_eq!(m[0].shiptype, 7);
    }

    #[test]
    fn tile_mob_null_data() {
        let j = r#"{"DATA":null}"#;
        let v: GetDataJson4MobResponse = serde_json::from_str(j).unwrap();
        assert!(v.data.is_empty());
    }

    #[test]
    fn lng_lat_tile_in_range() {
        let z = 8u32;
        let (x, y) = lng_lat_to_tile_xy(39.28, -6.82, z);
        let n = 1u32 << z;
        assert!(x < n && y < n);
    }

    #[test]
    fn tile_mob_url_shape() {
        let u = tile_mob_url(8, 78, 67, 0, 123456789);
        assert!(u.contains("/z:8/X:78/Y:67/station:0"));
        assert!(u.ends_with("cb=123456789"));
    }

    #[test]
    fn track_path_encodes_space_in_dates() {
        assert_eq!(
            encode_track_path_segment("2026-04-03 02:08"),
            "2026-04-03%2002:08"
        );
    }

    #[test]
    fn tile_data_url_uses_mob_base_by_default() {
        std::env::remove_var("MARINETRAFFIC_TILE_API");
        let u = tile_data_url(13, 2495, 2125, 0, 1);
        assert!(u.starts_with("https://www.marinetraffic.com/getData/get_data_json_4_mob/"));
        assert!(u.contains("/z:13/X:2495/Y:2125/station:0"));
    }

    #[test]
    fn parses_web_tile_type_and_data_rows() {
        let j = r#"{"type":1,"data":{"rows":[{"LAT":"-6.82","LON":"39.28","SPEED":null,"COURSE":null,"HEADING":null,"ELAPSED":"1","DESTINATION":"","FLAG":"TZ","LENGTH":"100","ROT":"0","SHIPNAME":"T","SHIPTYPE":"7","SHIP_ID":"1","WIDTH":"20","L_FORE":"0","W_LEFT":"0"}],"areaShips":1}}"#;
        let p = parse_tile_mob_response(j.as_bytes()).unwrap();
        let m = p.markers().unwrap();
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].shiptype, 7);
        assert_eq!(p.area_ships(), Some(1));
    }

    #[test]
    fn tile_center_roundtrip_near_origin_tile() {
        let z = 10u32;
        let lng = 39.28_f64;
        let lat = -6.82_f64;
        let (x, y) = lng_lat_to_tile_xy(lng, lat, z);
        let (clng, clat) = lng_lat_at_tile_center(x, y, z);
        // Center can be up to ~½ tile from the original point.
        assert!((clng - lng).abs() < 0.2);
        assert!((clat - lat).abs() < 0.2);
    }

    #[test]
    fn cookie_file_skips_comment_lines() {
        assert_eq!(
            super::parse_marinetraffic_cookie_text("# template\na=b; c=d\n"),
            Some("a=b; c=d".into())
        );
    }

    /// Live smoke-test: same tile as `scripts/marinetraffic_api_curl.sh` (Dar es Salaam z13 X:2495 Y:2125).
    /// Uses `fetch_tile_mob` which falls back to curl on Cloudflare 403.
    /// Run with: cargo test -p marinetraffic live_tile_mob_no_cookie -- --ignored --nocapture
    #[tokio::test]
    #[ignore] // needs network
    async fn live_tile_mob_no_cookie() {
        let client = build_default_client();
        let referer = marinetraffic_referer_from_view(-6.82, 39.28, 13.0);
        let result = fetch_tile_mob(&client, 13, 2495, 2125, 0, None, &referer)
            .await
            .expect("fetch failed (reqwest + curl fallback both blocked)");
        let markers = result.markers().expect("marker parse failed");
        eprintln!("Got {} markers, area_ships={:?}", markers.len(), result.area_ships());
        if let Some(m) = markers.first() {
            eprintln!("First ship: {} at ({}, {})", m.name, m.lat, m.lon);
        }
        assert!(!markers.is_empty(), "expected ships in Dar es Salaam port tile");
    }
}
