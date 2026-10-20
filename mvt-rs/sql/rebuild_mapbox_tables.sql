-- Drop the old mapbox import tables so the importer recreates them with the
-- spatial-index schema (z/x/y + bbox columns + R*Tree virtual tables).
--
-- Run against the default SQLite datasource (see config.yaml → sqlite_databases.default):
--   sqlite3 data/tiles.db < sql/rebuild_mapbox_tables.sql
--
-- After running this, restart mvt-server and re-import from admin > Geodata >
-- Mapbox (BBox import). The new tables include indexes and an R*Tree so the
-- tile handler can spatially filter rows instead of scanning every feature.

DROP TABLE IF EXISTS mapbox_roads_rtree;
DROP TABLE IF EXISTS mapbox_buildings_rtree;
DROP TABLE IF EXISTS mapbox_roads;
DROP TABLE IF EXISTS mapbox_buildings;

VACUUM;
