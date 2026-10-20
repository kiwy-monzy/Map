use config::{categories::get_categories as get_cf_categories, settings::Settings};
use salvo::prelude::*;
use salvo::server::ServerHandle;
use sqlx::SqlitePool;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use tokio::signal;
use tokio::sync::{OnceCell, RwLock};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod api;
mod auth;
mod cache;
mod config;
mod db;
mod error;
mod filters;
mod html;
mod i18n;
mod models;
mod monitor;
mod plugins;
mod routes;
mod services;

use crate::db::connection::DbRegistry;
use crate::error::AppResult;
use auth::Auth;
use cache::cachewrapper::CacheWrapper;
use models::{catalog::Catalog, category::Category};
use monitor::start_system_monitor;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

static DB_REGISTRY: OnceLock<DbRegistry> = OnceLock::new();
#[inline]
pub fn get_db_registry() -> &'static DbRegistry {
    DB_REGISTRY.get().unwrap()
}

static SQLITE_CONF: OnceLock<SqlitePool> = OnceLock::new();
#[inline]
pub fn get_cf_pool() -> &'static SqlitePool {
    SQLITE_CONF.get().unwrap()
}

static MAP_ASSETS_DIR: OnceLock<String> = OnceLock::new();
#[inline]
pub fn get_map_assets() -> &'static String {
    MAP_ASSETS_DIR.get().unwrap()
}

static JWT_SECRET: OnceLock<String> = OnceLock::new();
#[inline]
pub fn get_jwt_secret() -> &'static String {
    JWT_SECRET.get().unwrap()
}

static CACHE_WRAPPER: OnceLock<CacheWrapper> = OnceLock::new();
#[inline]
pub fn get_cache_wrapper() -> &'static CacheWrapper {
    CACHE_WRAPPER.get().unwrap()
}

static PLUGIN_REGISTRY: OnceLock<plugins::LuaPluginRegistry> = OnceLock::new();
#[inline]
pub fn get_plugin_registry() -> &'static plugins::LuaPluginRegistry {
    PLUGIN_REGISTRY.get().unwrap()
}

static CATALOG: OnceCell<RwLock<Catalog>> = OnceCell::const_new();
#[inline]
pub async fn get_catalog() -> &'static RwLock<Catalog> {
    CATALOG.get().unwrap()
}

static CATEGORIES: OnceCell<RwLock<Vec<Category>>> = OnceCell::const_new();
#[inline]
pub async fn get_categories() -> &'static RwLock<Vec<Category>> {
    CATEGORIES.get().unwrap()
}

static AUTH: OnceCell<RwLock<Auth>> = OnceCell::const_new();
#[inline]
pub async fn get_auth() -> &'static RwLock<Auth> {
    AUTH.get().unwrap()
}

/// Mapbox API key: seeded from config.yaml, overridable at runtime from the
/// admin Settings page (persisted in system_settings).
static MAPBOX_API_KEY: OnceLock<std::sync::RwLock<String>> = OnceLock::new();
#[inline]
pub fn get_mapbox_api_key() -> String {
    MAPBOX_API_KEY
        .get()
        .map(|k| k.read().unwrap().clone())
        .unwrap_or_default()
}
pub fn set_mapbox_api_key(key: &str) {
    if let Some(lock) = MAPBOX_API_KEY.get() {
        *lock.write().unwrap() = key.to_string();
    }
}

static MAPBOX_TILESET: OnceLock<String> = OnceLock::new();
#[inline]
pub fn get_mapbox_tileset() -> &'static str {
    MAPBOX_TILESET.get().map(|s| s.as_str()).unwrap_or("mapbox.mapbox-streets-v8")
}

// ── Fleet services (live data sources: Bolt / FlightRadar24 / MarineTraffic) ──

static BOLT_SERVICE: OnceCell<RwLock<fleet_lib::BoltService>> = OnceCell::const_new();
pub async fn get_bolt_service() -> &'static RwLock<fleet_lib::BoltService> {
    BOLT_SERVICE
        .get_or_init(|| async {
            // Path comes from settings.fleet.data_dir, captured at startup.
            let dir = FLEET_DATA_DIR
                .get()
                .cloned()
                .unwrap_or_else(|| "data/fleet".to_string());
            RwLock::new(fleet_lib::BoltService::with_data_dir(std::path::PathBuf::from(dir)))
        })
        .await
}

static FLIGHT_SERVICE: OnceLock<fleet_lib::FlightService> = OnceLock::new();
pub fn get_flight_service() -> &'static fleet_lib::FlightService {
    FLIGHT_SERVICE.get_or_init(fleet_lib::FlightService::new)
}

static MARINE_SERVICE: OnceLock<fleet_lib::MarineService> = OnceLock::new();
pub fn get_marine_service() -> &'static fleet_lib::MarineService {
    MARINE_SERVICE.get_or_init(fleet_lib::MarineService::new)
}

static FLEET_DATA_DIR: OnceLock<String> = OnceLock::new();
pub fn get_fleet_data_dir() -> String {
    FLEET_DATA_DIR.get().cloned().unwrap_or_else(|| "data/fleet".to_string())
}
static FLEET_TILE_TTL: OnceLock<u64> = OnceLock::new();
pub fn get_fleet_tile_ttl() -> u64 { *FLEET_TILE_TTL.get().unwrap_or(&10) }

/// In-memory TTL cache of rendered live-fleet MVT tiles, keyed by
/// (tile z, x, y, render zoom). The render zoom lets clients re-render
/// ship hull marker geometry when the visible map zoom changes.
type FleetTileCache = std::sync::Mutex<
    std::collections::HashMap<(u32, u32, u32, u32), (bytes::Bytes, std::time::Instant)>,
>;
static FLEET_TILE_CACHE: OnceLock<FleetTileCache> = OnceLock::new();
pub fn get_fleet_tile_cache() -> &'static FleetTileCache {
    FLEET_TILE_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// Apple Wallet pass engine (generator + signer + update web service + APNs).
/// `None` when the signing material in the priv dir is missing/invalid, so the
/// rest of the server still runs.
static WALLET_KIT: OnceLock<Option<Arc<applewallet::PassKit>>> = OnceLock::new();
pub fn get_wallet_kit() -> Option<&'static Arc<applewallet::PassKit>> {
    WALLET_KIT.get().and_then(|o| o.as_ref())
}

/// Best-effort detection of the primary LAN IP, so the QR/`webServiceURL` point
/// at an address the iPhone can actually reach (not 127.0.0.1). Works by opening
/// a UDP socket "towards" a public IP and reading back the chosen local address
/// — no packets are sent.
pub fn detect_lan_ip() -> Option<std::net::IpAddr> {
    let sock = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    sock.local_addr().ok().map(|a| a.ip())
}

async fn initialize_auth(config_dir: &str, pool: &SqlitePool) -> AppResult<Auth> {
    let auth = Auth::new(config_dir, pool).await?;
    Ok(auth)
}

async fn initialize_catalog(pool: &SqlitePool) -> AppResult<Catalog> {
    let catalog = Catalog::new(pool).await?;
    Ok(catalog)
}

async fn listen_shutdown_signal(handle: ServerHandle) {
    // Wait Shutdown Signal
    let ctrl_c = async {
        // Handle Ctrl+C signal
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        // Handle SIGTERM on Unix systems
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(windows)]
    let terminate = async {
        // Handle Ctrl+C on Windows (alternative implementation)
        signal::windows::ctrl_c()
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    // Wait for either signal to be received
    tokio::select! {
        _ = ctrl_c => println!("ctrl_c signal received"),
        _ = terminate => println!("terminate signal received"),
    };

    // Graceful Shutdown Server
    handle.stop_graceful(None);
}

/// Tanzania mainland + Zanzibar bbox.
const TZ_BBOX: (f64, f64, f64, f64) = (29.3, -11.8, 40.5, -0.9);

fn parse_bbox(s: &str) -> Option<(f64, f64, f64, f64)> {
    let parts: Vec<f64> = s.split(',').filter_map(|p| p.trim().parse::<f64>().ok()).collect();
    if parts.len() == 4 { Some((parts[0], parts[1], parts[2], parts[3])) } else { None }
}

#[tokio::main]
async fn main() -> AppResult<()> {
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "mvt_server=info,warn".into()),
        )
        .init();

    // Panic hook that writes directly to stderr (unbuffered) AND to a side
    // file, so silent exits in the bbox importer can be diagnosed.
    std::panic::set_hook(Box::new(|info| {
        let msg = format!(
            "\n[PANIC] {info}\nbacktrace:\n{}\n",
            std::backtrace::Backtrace::force_capture()
        );
        eprintln!("{msg}");
        let _ = std::fs::write("panic.log", &msg);
    }));

    // Optional one-shot subcommand: bulk-import Mapbox tiles for a bbox and exit.
    //   mvt-server --import-mapbox-bbox [--zoom N] [--bbox lon1,lat1,lon2,lat2] [--concurrency N]
    use clap::Parser as _;
    let cli = crate::config::settings::CliArgs::parse();
    let is_import = cli.import_mapbox_bbox;

    tokio::spawn(async {
        start_system_monitor().await;
    });

    let settings = Settings::new()
        .map_err(|e| crate::error::AppError::ConfigurationError(e.to_string()))?;

    // Strict validation
    if settings.security.session_secret.len() < 32 {
        tracing::error!("CRITICAL: Session secret must be at least 32 bytes. Found: {}", settings.security.session_secret.len());
        std::process::exit(1);
    }

    if let Err(e) = settings.validate() {
        tracing::error!("CRITICAL: {}", e);
        std::process::exit(1);
    }

    let config_path = Path::new(&settings.paths.config).join(&settings.database.sqlite_path);
    let db_conn = config_path.to_str().expect("Invalid configuration path");
    let cf_pool = config::db::init_sqlite(db_conn).await?;

    let auth = initialize_auth(&settings.paths.config, &cf_pool).await?;

    let db_registry = DbRegistry::new(
        &settings.postgres_databases.connections,
        &settings.sqlite_databases.connections,
        settings.postgres_databases.pool_min,
        settings.postgres_databases.pool_max,
        settings.sqlite_databases.pool_max.max(1),
    )
    .await?;
    DB_REGISTRY.set(db_registry).unwrap();

    // Load bundled default datasets (airports, seaports, railways, ...) into
    // the default datasource and register their catalog layers, so a fresh
    // server already has data the admin group can see and manage.
    if let Err(e) = config::seed::seed_default_geodata(&cf_pool).await {
        tracing::error!("Default geodata seeding failed: {e}");
    }

    let catalog = initialize_catalog(&cf_pool).await?;

    let categories = get_cf_categories(Some(&cf_pool)).await?;
    let cache_wrapper = CacheWrapper::initialize_cache(
        settings.database.redis_url.clone(),
        settings.paths.cache.clone().into(),
        catalog.clone(),
    )
    .await?;

    let plugin_registry = plugins::LuaPluginRegistry::new(&settings.paths.plugins);

    // Mapbox API key: a runtime override saved from the admin Settings page
    // (system_settings) wins over the config.yaml value.
    let mapbox_key = match config::system_settings::get_setting(&cf_pool, "mapbox_api_key").await {
        Ok(Some(stored)) if !stored.trim().is_empty() => stored,
        _ => settings.mapbox.api_key.clone(),
    };
    MAPBOX_API_KEY.set(std::sync::RwLock::new(mapbox_key)).unwrap();
    MAPBOX_TILESET.set(settings.mapbox.tileset.clone()).unwrap();

    // Fleet live-data services (Bolt session + tile TTL cache).
    FLEET_DATA_DIR.set(settings.fleet.data_dir.clone()).unwrap();
    FLEET_TILE_TTL.set(settings.fleet.tile_ttl_secs).unwrap();

    SQLITE_CONF.set(cf_pool).unwrap();
    MAP_ASSETS_DIR
        .set(settings.paths.assets.clone())
        .unwrap();
    JWT_SECRET.set(settings.security.jwt_secret.clone()).unwrap();
    CACHE_WRAPPER.set(cache_wrapper).unwrap();
    PLUGIN_REGISTRY.set(plugin_registry).unwrap();

    // Raster tile proxy: registers providers from config.yaml and prepares the
    // disk cache (<paths.cache>/raster/<provider>/<z>/<x>/<y>.bin).
    services::raster::init(
        settings.raster_providers.clone(),
        settings.paths.cache.clone(),
    );

    // OSM extract bundle (admin tree + roads + buildings) — optional. If the
    // configured path doesn't exist, /osm/* endpoints return 503.
    let osm_dir = if settings.paths.osm_extract.is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(&settings.paths.osm_extract))
    };
    services::osm_extract::init_osm_extract(osm_dir).await;

    // Apple Wallet pass engine. Base URL uses the detected LAN IP so the QR codes
    // / webServiceURL resolve from an iPhone on the same network (falls back to
    // the configured host). Signing material loads from ./priv; if it's missing
    // the kit is None and the wallet endpoints report 503 instead of crashing.
    {
        let host_for_url = match detect_lan_ip() {
            Some(ip) => ip.to_string(),
            None => settings.server.host.clone(),
        };
        let base_url = format!("http://{}:{}", host_for_url, settings.server.port);
        let wallet_cfg = applewallet::WalletConfig {
            base_url,
            assets_dir: Some(std::path::PathBuf::from(&settings.paths.assets).join("wallet")),
            ..applewallet::WalletConfig::default()
        };
        let kit = match applewallet::PassKit::new(wallet_cfg) {
            Ok(k) => {
                tracing::info!(
                    "Apple Wallet ready — base {} · APNs {}",
                    k.config.web_service_url(),
                    if k.apns_ready() { "on" } else { "off" }
                );
                Some(Arc::new(k))
            }
            Err(e) => {
                tracing::warn!("Apple Wallet disabled (no signing material): {e}");
                None
            }
        };
        WALLET_KIT.set(kit).ok();
    }

    // WebRTC: a tiny in-process STUN responder (udp/3478) so a fully-local LAN
    // still gets reflexive ICE candidates. Signaling itself rides the main port.
    services::rtc::spawn_stun_server();

    CATALOG.set(RwLock::new(catalog)).unwrap();
    CATEGORIES.set(RwLock::new(categories)).unwrap();
    AUTH.set(RwLock::new(auth)).unwrap();

    // One-shot Mapbox bbox import mode: bypass server startup, run importer, exit.
    if is_import {
        let zoom: u32 = cli.zoom.unwrap_or(13);
        let concurrency: usize = cli.concurrency.unwrap_or(12);
        let bbox = cli.bbox.as_deref().and_then(parse_bbox).unwrap_or(TZ_BBOX);

        let Some(data_pool) = get_db_registry().get_sqlite_pool("default") else {
            tracing::error!("Mapbox import requires the default datasource to be SQLite.");
            std::process::exit(2);
        };
        let api_key = MAPBOX_API_KEY
            .get()
            .map(|l| l.read().unwrap().clone())
            .unwrap_or_default();
        let tileset = MAPBOX_TILESET.get().cloned().unwrap_or_default();
        tracing::info!(
            "Mapbox bbox import mode: bbox=[{}, {}, {}, {}], zoom={}, concurrency={}",
            bbox.0, bbox.1, bbox.2, bbox.3, zoom, concurrency
        );
        let started = std::time::Instant::now();
        match services::mapbox::import_bbox(
            &data_pool, &api_key, &tileset,
            bbox.0, bbox.1, bbox.2, bbox.3, zoom, concurrency,
        ).await {
            Ok(report) => {
                if let Err(e) = services::mapbox::ensure_import_layers_registered().await {
                    tracing::warn!("Could not register catalog layers: {e}");
                }
                tracing::info!(
                    "DONE in {:.0}s: {} tiles fetched, {} failed, {} buildings, {} roads",
                    started.elapsed().as_secs_f64(),
                    report.tiles_fetched, report.tiles_failed,
                    report.buildings, report.roads,
                );
                std::process::exit(0);
            }
            Err(e) => {
                tracing::error!("Mapbox bbox import failed: {e}");
                // Belt-and-braces: eprintln bypasses tracing's buffer.
                eprintln!("[IMPORT ERROR] {e}");
                let _ = std::fs::write("import-error.log", format!("Mapbox bbox import failed: {e}\n"));
                std::process::exit(1);
            }
        }
    }

    let i18n_service = Arc::new(i18n::I18n::new());

    let acceptor = TcpListener::new(format!("{}:{}", settings.server.host, settings.server.port))
        .bind()
        .await;
    let server = Server::new(acceptor);
    let handle = server.handle();

    tokio::spawn(listen_shutdown_signal(handle));

    // Note: routes need to be updated to use Settings instead of AppConfig
    server
        .serve(routes::app_router(&settings, i18n_service))
        .await;

    Ok(())
}
