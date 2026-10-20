use crate::error::{AppError, AppResult};
use sqlx::ConnectOptions;
use sqlx::postgres::{PgConnectOptions, PgPool, PgPoolOptions};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use std::collections::HashMap;
use std::time::Duration;

#[derive(Debug, Clone)]
pub enum AnyPool {
    Pg(PgPool),
    Sqlite(SqlitePool),
}

#[derive(Debug)]
pub struct DbRegistry {
    pools: HashMap<String, AnyPool>,
}

impl DbRegistry {
    pub async fn new(
        postgres_connections: &HashMap<String, String>,
        sqlite_connections: &HashMap<String, String>,
        pg_min: u32,
        pg_max: u32,
        sqlite_max: u32,
    ) -> AppResult<Self> {
        let mut db_pools: HashMap<String, AnyPool> = HashMap::new();

        for (name, conn_str) in postgres_connections {
            let pool = make_pg_pool(conn_str, pg_min, pg_max).await?;
            db_pools.insert(name.clone(), AnyPool::Pg(pool));
        }

        for (name, path) in sqlite_connections {
            let pool = make_sqlite_pool(path, sqlite_max).await?;
            db_pools.insert(name.clone(), AnyPool::Sqlite(pool));
        }

        if db_pools.is_empty() {
            return Err(AppError::DatabaseError("No database connections configured.".to_string()));
        }

        Ok(Self { pools: db_pools })
    }

    pub fn get_pool(&self, name: &str) -> Option<&AnyPool> {
        self.pools.get(name)
    }

    pub fn get_default_pool(&self) -> AppResult<&AnyPool> {
        self.pools.get("default").ok_or_else(|| {
            AppError::ConfigurationError(
                "No 'default' database pool configured. Add a 'default' entry under postgres_databases or sqlite_databases.".to_string(),
            )
        })
    }

    pub fn list_databases(&self) -> Vec<(String, String)> {
        let mut keys: Vec<(String, String)> = self
            .pools
            .keys()
            .map(|s| {
                let label = {
                    let mut c = s.chars();
                    match c.next() {
                        None => String::new(),
                        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                    }
                };
                (s.clone(), label)
            })
            .collect();
        keys.sort_by(|a, b| a.0.cmp(&b.0));
        keys
    }

    pub fn is_postgres(&self, name: &str) -> bool {
        self.pools.get(name).is_some_and(|p| matches!(p, AnyPool::Pg(_)))
    }

    pub fn is_sqlite(&self, name: &str) -> bool {
        self.pools.get(name).is_some_and(|p| matches!(p, AnyPool::Sqlite(_)))
    }

    pub fn get_pg_pool(&self, name: &str) -> Option<PgPool> {
        match self.pools.get(name) {
            Some(AnyPool::Pg(pool)) => Some(pool.clone()),
            _ => None,
        }
    }

    pub fn get_sqlite_pool(&self, name: &str) -> Option<SqlitePool> {
        match self.pools.get(name) {
            Some(AnyPool::Sqlite(pool)) => Some(pool.clone()),
            _ => None,
        }
    }
}

pub async fn make_pg_pool(
    db_conn: &str,
    min_connections: u32,
    max_connections: u32,
) -> AppResult<PgPool> {
    let mut opts: PgConnectOptions = db_conn.parse()?;

    opts = opts
        .log_statements(tracing::log::LevelFilter::Off)
        .log_slow_statements(tracing::log::LevelFilter::Warn, Duration::from_secs(3));

    let pool = PgPoolOptions::new()
        .min_connections(min_connections)
        .max_connections(max_connections)
        .connect_with(opts)
        .await?;

    Ok(pool)
}

pub async fn make_sqlite_pool(
    path: &str,
    max_connections: u32,
) -> AppResult<SqlitePool> {
    let db_url = format!("sqlite:{path}");

    if !std::path::Path::new(path).exists() {
        tracing::info!("SQLite database file not found, creating: {path}");
        if let Some(parent) = std::path::Path::new(path).parent() {
            std::fs::create_dir_all(parent).ok();
        }
        std::fs::File::create(path).map_err(|e| {
            AppError::DatabaseError(format!("Failed to create SQLite database file {path}: {e}"))
        })?;
    }

    let opts: SqliteConnectOptions = db_url.parse()?;
    let pool = SqlitePoolOptions::new()
        .max_connections(max_connections.max(1))
        .connect_with(opts)
        .await?;

    Ok(pool)
}
