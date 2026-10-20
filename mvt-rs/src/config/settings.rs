use clap::Parser;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Parser, Debug)]
#[command(author, version, about)]
pub struct CliArgs {
    #[arg(short, long)]
    pub config: Option<String>,
    #[arg(long)]
    pub host: Option<String>,
    #[arg(long)]
    pub port: Option<u16>,
    /// One-shot mode: bulk-import Mapbox vector tiles for a bbox into the
    /// default SQLite datasource, then exit. Used for pre-warming the country.
    #[arg(long, default_value_t = false)]
    pub import_mapbox_bbox: bool,
    #[arg(long)]
    pub zoom: Option<u32>,
    #[arg(long)]
    pub bbox: Option<String>,
    #[arg(long)]
    pub concurrency: Option<usize>,
}

#[derive(Debug, Deserialize, Default)]
pub struct ServerConfig {
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
}

fn default_host() -> String { "0.0.0.0".to_string() }
fn default_port() -> u16 { 5887 }

#[derive(Debug, Deserialize, Default)]
pub struct DatabaseConfig {
    #[serde(default = "default_sqlite")]
    pub sqlite_path: String,
    pub redis_url: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct PostgresDatabasesConfig {
    #[serde(default = "default_pool_min")]
    pub pool_min: u32,
    #[serde(default = "default_pool_max")]
    pub pool_max: u32,
    #[serde(flatten)]
    pub connections: HashMap<String, String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct SqliteDatabasesConfig {
    #[serde(default)]
    pub pool_max: u32,
    #[serde(flatten)]
    pub connections: HashMap<String, String>,
}

fn default_sqlite() -> String { "mvtrs.db".to_string() }
fn default_pool_min() -> u32 { 2 }
fn default_pool_max() -> u32 { 5 }

fn default_session_duration() -> u64 { 20 }

#[derive(Debug, Deserialize, Default)]
pub struct SecurityConfig {
    #[serde(default)] pub jwt_secret: String,
    #[serde(default)] pub session_secret: String,
    #[serde(default = "default_session_duration")] pub session_duration_minutes: u64,
}

#[derive(Debug, Deserialize, Default)]
pub struct PathConfig {
    #[serde(default = "default_config_path")]  pub config: String,
    #[serde(default = "default_cache_path")]   pub cache: String,
    #[serde(default = "default_assets_path")]  pub assets: String,
    #[serde(default = "default_plugins_path")] pub plugins: String,
    /// Directory containing the tz-extract output (admin.sqlite, roads.sqlite,
    /// buildings.sqlite, bundle.bin, bundle.safetensors). If unset or missing,
    /// the /osm/* endpoints respond 503.
    #[serde(default)] pub osm_extract: String,
}

fn default_config_path() -> String { "config".to_string() }
fn default_cache_path() -> String { "cache".to_string() }
fn default_assets_path() -> String { "map_assets".to_string() }
fn default_plugins_path() -> String { "plugins".to_string() }

#[derive(Debug, Deserialize, Default)]
pub struct MapboxConfig {
    /// Mapbox public access token (pk.*). Can be overridden at runtime from
    /// the admin Settings page (stored in system_settings).
    #[serde(default)] pub api_key: String,
    /// Vector tileset used for building/road imports.
    #[serde(default = "default_mapbox_tileset")] pub tileset: String,
}

fn default_mapbox_tileset() -> String { "mapbox.mapbox-streets-v8".to_string() }

#[derive(Debug, Deserialize)]
pub struct FleetConfig {
    /// How long to cache a rendered live-fleet MVT tile (seconds). Live data
    /// from Bolt / FlightRadar24 / MarineTraffic is fetched once per tile and
    /// re-used for this many seconds before refetching.
    #[serde(default = "default_fleet_tile_ttl")] pub tile_ttl_secs: u64,
    /// Directory where the Bolt session and icon registry are persisted so the
    /// admin stays logged in across restarts.
    #[serde(default = "default_fleet_data_dir")] pub data_dir: String,
}

impl Default for FleetConfig {
    fn default() -> Self {
        Self {
            tile_ttl_secs: default_fleet_tile_ttl(),
            data_dir: default_fleet_data_dir(),
        }
    }
}

fn default_fleet_tile_ttl() -> u64 { 3 }
fn default_fleet_data_dir() -> String { "data/fleet".to_string() }

#[derive(Debug, Deserialize, Default)]
pub struct Settings {
    #[serde(default)] pub server: ServerConfig,
    #[serde(default)] pub database: DatabaseConfig,
    #[serde(default)] pub postgres_databases: PostgresDatabasesConfig,
    #[serde(default)] pub sqlite_databases: SqliteDatabasesConfig,
    #[serde(default)] pub security: SecurityConfig,
    #[serde(default)] pub paths: PathConfig,
    #[serde(default)] pub mapbox: MapboxConfig,
    #[serde(default)] pub fleet: FleetConfig,
    /// Upstream raster tile providers proxied + cached by
    /// `/services/raster/<name>/{z}/{x}/{y}.png`. Keys are provider names;
    /// values are URL templates with `{z}`, `{x}`, `{y}` (and optional `{r}`)
    /// placeholders.
    #[serde(default)] pub raster_providers: HashMap<String, String>,
}

impl Settings {
    pub fn new() -> Result<Self, config::ConfigError> {
        let args = CliArgs::parse();
        let config_path = args
            .config
            .unwrap_or_else(|| "config/config.yaml".to_string());

        let mut builder = config::Config::builder()
            .set_default("server.host", "0.0.0.0")?
            .set_default("server.port", 5887)?
            .set_default("database.sqlite_path", "mvtrs.db")?
            .set_default("postgres_databases.pool_min", 2)?
            .set_default("postgres_databases.pool_max", 5)?
            .set_default("paths.config", "config")?
            .set_default("paths.cache", "cache")?
            .set_default("paths.assets", "map_assets")?
            .set_default("paths.plugins", "plugins")?
            .set_default("sqlite_databases.pool_max", 5)?
            .add_source(
                config::File::new(&config_path, config::FileFormat::Yaml).required(false),
            )
            .add_source(
                config::Environment::with_prefix("MVT")
                    .prefix_separator("_")
                    .separator("__")
                    .try_parsing(true),
            );

        // CLI overrides — máxima prioridad
        if let Some(host) = args.host {
            builder = builder.set_override("server.host", host)?;
        }
        if let Some(port) = args.port {
            builder = builder.set_override("server.port", port)?;
        }

        let s = builder.build().map_err(|e| {
            tracing::error!("Error loading configuration: {}", e);
            e
        })?;

        let settings: Settings = s.try_deserialize().map_err(|e| {
            tracing::error!("Error deserializing configuration: {}", e);
            e
        })?;

        tracing::debug!("Loaded settings: {:?}", settings);

        Ok(settings)
    }

    pub fn validate(&self) -> Result<(), String> {
        let has_postgres = !self.postgres_databases.connections.is_empty();
        let has_sqlite = !self.sqlite_databases.connections.is_empty();
        if !has_postgres && !has_sqlite {
            return Err(
                "Configuration error: At least one datasource must be configured. \
                Add a 'default' entry under 'postgres_databases', or add entries under 'sqlite_databases'. \
                Set via config.yaml or MVT_POSTGRES_DATABASES__DEFAULT / MVT_SQLITE_DATABASES__DEFAULT env vars."
                    .to_string(),
            );
        }

        if self.security.jwt_secret.len() < 32 {
            return Err(format!(
                "Configuration error: 'security.jwt_secret' must be at least 32 characters \
                (current: {}). Set it in config.yaml or via MVT_SECURITY__JWT_SECRET.",
                self.security.jwt_secret.len()
            ));
        }

        if self.security.session_secret.len() < 32 {
            return Err(format!(
                "Configuration error: 'security.session_secret' must be at least 32 characters \
                (current: {}). Set it in config.yaml or via MVT_SECURITY__SESSION_SECRET.",
                self.security.session_secret.len()
            ));
        }

        if self.server.port == 0 {
            return Err(
                "Configuration error: 'server.port' must be between 1 and 65535.".to_string(),
            );
        }

        if self.database.redis_url.as_deref().is_some_and(|url| url.is_empty()) {
            return Err(
                "Configuration error: 'database.redis_url' is set but empty. \
                Either provide a valid Redis URL or remove the key entirely."
                    .to_string(),
            );
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_settings() -> Settings {
        let mut connections = std::collections::HashMap::new();
        connections.insert(
            "default".to_string(),
            "postgres://user:pass@localhost/db".to_string(),
        );
        Settings {
            server: ServerConfig { host: "0.0.0.0".to_string(), port: 5887 },
            database: DatabaseConfig {
                sqlite_path: "mvtrs.db".to_string(),
                redis_url: None,
            },
            postgres_databases: PostgresDatabasesConfig {
                pool_min: 2,
                pool_max: 5,
                connections,
            },
            sqlite_databases: SqliteDatabasesConfig {
                pool_max: 5,
                connections: std::collections::HashMap::new(),
            },
            security: SecurityConfig {
                jwt_secret: "a-secret-that-is-at-least-32-chars-long-here".to_string(),
                session_secret: "a-session-secret-at-least-32-chars-long-here".to_string(),
                session_duration_minutes: 20,
            },
            paths: PathConfig {
                config: "config".to_string(),
                cache: "cache".to_string(),
                assets: "map_assets".to_string(),
                plugins: "plugins".to_string(),
                osm_extract: String::new(),
            },
            mapbox: MapboxConfig::default(),
            fleet: FleetConfig::default(),
            raster_providers: HashMap::new(),
        }
    }

    #[test]
    fn valid_settings_passes() {
        assert!(valid_settings().validate().is_ok());
    }

    #[test]
    fn missing_all_datasources_fails() {
        let mut s = valid_settings();
        s.postgres_databases.connections.clear();
        s.sqlite_databases.connections.clear();
        let err = s.validate().unwrap_err();
        assert!(err.contains("At least one datasource"));
    }

    #[test]
    fn sqlite_only_passes() {
        let mut s = valid_settings();
        s.postgres_databases.connections.clear();
        s.sqlite_databases.connections = {
            let mut m = std::collections::HashMap::new();
            m.insert("default".to_string(), "data.db".to_string());
            m
        };
        assert!(s.validate().is_ok());
    }

    #[test]
    fn short_jwt_secret_fails() {
        let mut s = valid_settings();
        s.security.jwt_secret = "short".to_string();
        let err = s.validate().unwrap_err();
        assert!(err.contains("jwt_secret"));
    }

    #[test]
    fn short_session_secret_fails() {
        let mut s = valid_settings();
        s.security.session_secret = "short".to_string();
        let err = s.validate().unwrap_err();
        assert!(err.contains("session_secret"));
    }

    #[test]
    fn zero_port_fails() {
        let mut s = valid_settings();
        s.server.port = 0;
        assert!(s.validate().is_err());
    }

    #[test]
    fn empty_redis_url_fails() {
        let mut s = valid_settings();
        s.database.redis_url = Some("".to_string());
        let err = s.validate().unwrap_err();
        assert!(err.contains("redis_url"));
    }
}
