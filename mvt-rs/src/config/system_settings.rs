use sqlx::SqlitePool;

use crate::error::AppResult;

pub async fn get_setting(pool: &SqlitePool, key: &str) -> AppResult<Option<String>> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT value FROM system_settings WHERE key = ?")
            .bind(key)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|r| r.0))
}

pub async fn set_setting(pool: &SqlitePool, key: &str, value: &str) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO system_settings (key, value) VALUES (?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_plugins_version(pool: &SqlitePool) -> AppResult<i64> {
    let row: (String,) =
        sqlx::query_as("SELECT value FROM system_settings WHERE key = 'plugins_version'")
            .fetch_one(pool)
            .await?;
    Ok(row.0.parse().unwrap_or(0))
}

pub async fn bump_plugins_version(pool: &SqlitePool) -> AppResult<i64> {
    let new_version: (i64,) = sqlx::query_as(
        "UPDATE system_settings SET value = CAST(value AS INTEGER) + 1
         WHERE key = 'plugins_version'
         RETURNING CAST(value AS INTEGER)",
    )
    .fetch_one(pool)
    .await?;
    Ok(new_version.0)
}
