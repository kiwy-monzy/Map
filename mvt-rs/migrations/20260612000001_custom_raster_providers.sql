-- Admin-managed custom raster tile providers.
-- These live alongside the static `raster_providers` block in config.yaml and
-- are merged into the same /api/raster/providers + /services/raster/<name>/...
-- surfaces. Name conflicts: the YAML-configured ones win (they're loaded into
-- the static REGISTRY at startup).
CREATE TABLE IF NOT EXISTS custom_raster_providers (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT UNIQUE NOT NULL,
    label       TEXT,
    tile_url    TEXT NOT NULL,
    min_zoom    INTEGER NOT NULL DEFAULT 0,
    max_zoom    INTEGER NOT NULL DEFAULT 19,
    is_overlay  INTEGER NOT NULL DEFAULT 0,  -- 0=basemap, 1=overlay
    attribution TEXT,
    created_at  TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at  TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_custom_raster_providers_name ON custom_raster_providers(name);
