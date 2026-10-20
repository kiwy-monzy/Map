//! Auto-generated "all layers" style.json served at
//!   GET /services/styles/auto/all.json
//!
//! The viewer (or any MapLibre client) can point its `style:` at this URL and
//! get one complete style covering: catalog vector layers + OSM extract layers
//! + raster basemap + sprite/glyph references. Roads are styled black with
//! line-width scaled by OSM `class` / `highway` so motorways read at low zoom
//! while residential streets show only when you're close in.

use salvo::prelude::*;
use serde_json::{json, Value};

use crate::services::osm_extract::get_osm_extract;

/// Per-class base widths (used at the high-zoom anchor).
/// Returns (width_at_z5, width_at_z14, width_at_z18) tuples.
fn class_widths(class: &str) -> (f64, f64, f64) {
    match class {
        "motorway" | "motorway_link" => (2.5, 8.4, 14.0),
        "trunk" | "trunk_link"       => (2.0, 6.0, 10.0),
        "primary" | "primary_link"   => (1.6, 4.8, 8.0),
        "secondary" | "secondary_link"=> (1.2, 3.6, 6.0),
        "tertiary" | "tertiary_link" => (0.9, 2.4, 4.0),
        "street"                     => (0.7, 2.1, 3.5),
        "residential"                => (0.6, 1.9, 3.2),
        "unclassified"               => (0.5, 1.7, 2.8),
        "service"                    => (0.3, 1.1, 1.8),
        "footway"                    => (0.2, 0.7, 1.2),
        "path"                       => (0.2, 0.6, 1.0),
        "track"                      => (0.3, 0.9, 1.5),
        _                            => (0.5, 1.2, 2.0),
    }
}

const ROAD_CLASSES: &[&str] = &[
    "motorway", "motorway_link", "trunk", "trunk_link",
    "primary", "primary_link", "secondary", "secondary_link",
    "tertiary", "tertiary_link", "street", "residential",
    "unclassified", "service", "footway", "path", "track",
];

/// MapLibre forbids nesting two zoom-based interpolations. So we build a
/// SINGLE outer `interpolate(zoom)` whose stop values are themselves `case`
/// expressions keyed on the road class — not the other way around.
fn road_width_expr_inner(prop_key: &str, offset: f64) -> Value {
    let build_case = |idx: usize| -> Value {
        let mut arr: Vec<Value> = vec![json!("case")];
        for cls in ROAD_CLASSES {
            let widths = class_widths(cls);
            let w = match idx { 0 => widths.0, 1 => widths.1, _ => widths.2 } + offset;
            arr.push(json!(["==", ["get", prop_key], cls]));
            arr.push(json!(w));
        }
        // fallback
        let fb = class_widths("__default__");
        let w = match idx { 0 => fb.0, 1 => fb.1, _ => fb.2 } + offset;
        arr.push(json!(w));
        Value::Array(arr)
    };
    json!([
        "interpolate", ["linear"], ["zoom"],
        5,  build_case(0),
        14, build_case(1),
        18, build_case(2)
    ])
}

#[inline]
fn road_width_expr(prop_key: &str) -> Value {
    road_width_expr_inner(prop_key, 0.0)
}

#[inline]
fn road_casing_width_expr(prop_key: &str) -> Value {
    // Casing is the underlying white "shoulder" — slightly wider than the road.
    road_width_expr_inner(prop_key, 1.2)
}

/// Minzoom hint per road class — keeps low zooms uncluttered.
fn road_minzoom_filter(prop_key: &str) -> Value {
    // step zoom thresholds: motorway/trunk visible everywhere; smaller classes
    // only above their zoom.
    json!([
        "step", ["zoom"],
        // base: motorway/trunk/primary visible
        ["in", ["get", prop_key], ["literal", ["motorway","motorway_link","trunk","trunk_link","primary","primary_link"]]],
        9, ["in", ["get", prop_key], ["literal", ["motorway","motorway_link","trunk","trunk_link","primary","primary_link","secondary","secondary_link"]]],
        11, ["in", ["get", prop_key], ["literal", ["motorway","motorway_link","trunk","trunk_link","primary","primary_link","secondary","secondary_link","tertiary","tertiary_link","street"]]],
        13, ["!=", ["get", prop_key], "__unmatched__"]   // show all from z13 up
    ])
}

/// Query knobs the viewer can pass to tweak the style without rebuilding.
///   /services/styles/auto/all.json?theme=light&basemap=land
/// theme   = light | dark (controls land/water/road palette)
/// basemap = land | satellite | none
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Theme { Light, Dark }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BasemapMode { Land, Satellite, None }

struct Palette {
    land: &'static str,
    water: &'static str,
    park: &'static str,
    admin_fill: &'static str,
    admin_line: &'static str,
    road: &'static str,
    road_casing: &'static str,
    building: &'static str,
    text: &'static str,
    text_halo: &'static str,
}

const LIGHT: Palette = Palette {
    land:        "#f4f1ea",
    water:       "#a8d6e0",
    park:        "#d6ecc6",
    admin_fill:  "#3b82f6",
    admin_line:  "#1e3a8a",
    road:        "#1a1a1a",
    road_casing: "#ffffff",
    building:    "#d4ccc0",
    text:        "#14181f",
    text_halo:   "#ffffff",
};

const DARK: Palette = Palette {
    land:        "#1d2128",
    water:       "#0f3a4a",
    park:        "#1e3a2a",
    admin_fill:  "#60a5fa",
    admin_line:  "#bfdbfe",
    road:        "#000000",
    road_casing: "#9ca3af",
    building:    "#a78bfa",
    text:        "#f1f5f9",
    text_halo:   "#0b1320",
};

#[handler]
pub async fn auto_all(req: &mut Request, _res: &mut Response) -> Json<Value> {
    // Server base URL — derive from the request's Host header so it works
    // regardless of where the server is reverse-proxied.
    let host = req.header::<String>("host").unwrap_or_else(|| "127.0.0.1:5887".into());
    let scheme = if host.contains("443") || host.starts_with("https") { "https" } else { "http" };
    let base = format!("{scheme}://{host}");

    // ── query knobs
    let theme = match req.query::<String>("theme").as_deref() {
        Some("dark") => Theme::Dark,
        _ => Theme::Light,
    };
    let basemap_mode = match req.query::<String>("basemap").as_deref() {
        Some("satellite") => BasemapMode::Satellite,
        Some("none") => BasemapMode::None,
        _ => BasemapMode::Land,
    };
    let p = match theme { Theme::Light => &LIGHT, Theme::Dark => &DARK };

    let osm_loaded = get_osm_extract().is_some();

    // ── sources ─────────────────────────────────────────────────────────────
    let mut sources = serde_json::Map::new();
    let basemap_url = match basemap_mode {
        BasemapMode::Satellite => format!("{base}/services/raster/esri_satellite/{{z}}/{{x}}/{{y}}"),
        // "Land" mode uses a light/dark-mode OSM tile (carto) — its colors blend with our palette
        BasemapMode::Land => match theme {
            Theme::Light => format!("{base}/services/raster/carto_light/{{z}}/{{x}}/{{y}}"),
            Theme::Dark  => format!("{base}/services/raster/carto_dark/{{z}}/{{x}}/{{y}}"),
        },
        BasemapMode::None => format!("{base}/services/raster/osm/{{z}}/{{x}}/{{y}}"),
    };
    sources.insert("basemap".into(), json!({
        "type": "raster",
        "tiles": [basemap_url],
        "tileSize": 256, "maxzoom": 19,
    }));
    sources.insert("mapbox_roads".into(), json!({
        "type": "vector",
        "tiles": [format!("{base}/services/tiles/public:mapbox_roads/{{z}}/{{x}}/{{y}}.pbf")],
        "minzoom": 0, "maxzoom": 14,
    }));
    sources.insert("mapbox_buildings".into(), json!({
        "type": "vector",
        "tiles": [format!("{base}/services/tiles/public:mapbox_buildings/{{z}}/{{x}}/{{y}}.pbf")],
        "minzoom": 0, "maxzoom": 16,
    }));
    sources.insert("airports".into(), json!({
        "type": "vector",
        "tiles": [format!("{base}/services/tiles/public:airports/{{z}}/{{x}}/{{y}}.pbf")],
        "minzoom": 0, "maxzoom": 14,
    }));
    sources.insert("seaports".into(), json!({
        "type": "vector",
        "tiles": [format!("{base}/services/tiles/public:seaports/{{z}}/{{x}}/{{y}}.pbf")],
        "minzoom": 0, "maxzoom": 14,
    }));
    sources.insert("railway_stations".into(), json!({
        "type": "vector",
        "tiles": [format!("{base}/services/tiles/public:railway_stations/{{z}}/{{x}}/{{y}}.pbf")],
        "minzoom": 0, "maxzoom": 14,
    }));
    sources.insert("railways".into(), json!({
        "type": "vector",
        "tiles": [format!("{base}/services/tiles/public:railways/{{z}}/{{x}}/{{y}}.pbf")],
        "minzoom": 0, "maxzoom": 14,
    }));
    sources.insert("ferry_routes".into(), json!({
        "type": "vector",
        "tiles": [format!("{base}/services/tiles/public:ferry_routes/{{z}}/{{x}}/{{y}}.pbf")],
        "minzoom": 0, "maxzoom": 14,
    }));
    if osm_loaded {
        sources.insert("osm_admin".into(), json!({
            "type": "vector",
            "tiles": [format!("{base}/osm/admin/{{z}}/{{x}}/{{y}}.pbf")],
            "minzoom": 0, "maxzoom": 16,
        }));
        sources.insert("osm_roads".into(), json!({
            "type": "vector",
            "tiles": [format!("{base}/osm/roads/{{z}}/{{x}}/{{y}}.pbf")],
            "minzoom": 5, "maxzoom": 16,
        }));
        sources.insert("osm_buildings".into(), json!({
            "type": "vector",
            "tiles": [format!("{base}/osm/buildings/{{z}}/{{x}}/{{y}}.pbf")],
            "minzoom": 12, "maxzoom": 16,
        }));
    }

    // ── layers ──────────────────────────────────────────────────────────────
    // The very bottom layer is the "land" — a solid fill colored by the active
    // palette. This lets land/water colors come from the SERVER style even if
    // no basemap is selected. If a basemap is enabled, it paints on top of the
    // land block.
    let mut layers: Vec<Value> = vec![
        json!({
            "id": "background-land",
            "type": "background",
            "paint": { "background-color": p.land }
        }),
    ];
    if basemap_mode != BasemapMode::None {
        // For Land mode we lower the basemap opacity slightly so the palette
        // breathes through; for Satellite, render at full opacity.
        let opacity = if basemap_mode == BasemapMode::Satellite { 1.0 } else { 0.85 };
        layers.push(json!({
            "id": "basemap",
            "type": "raster",
            "source": "basemap",
            "paint": { "raster-opacity": opacity }
        }));
    }

    // OSM admin polygons — bottom of vector stack, faint
    if osm_loaded {
        layers.push(json!({
            "id": "osm-admin-fill",
            "type": "fill",
            "source": "osm_admin",
            "source-layer": "admin",
            "paint": {
                "fill-color": p.admin_fill,
                "fill-opacity": 0.05,
                "fill-outline-color": p.admin_line
            }
        }));
        layers.push(json!({
            "id": "osm-admin-line",
            "type": "line",
            "source": "osm_admin",
            "source-layer": "admin",
            "paint": {
                "line-color": p.admin_line,
                "line-width": ["interpolate", ["linear"], ["zoom"], 5, 0.4, 12, 1.2],
                "line-opacity": 0.5
            }
        }));
    }

    // Mapbox buildings (whatever we got at z13)
    layers.push(json!({
        "id": "mapbox-buildings",
        "type": "fill",
        "source": "mapbox_buildings",
        "source-layer": "mapbox_buildings",
        "minzoom": 13,
        "paint": {
            "fill-color": p.building,
            "fill-opacity": 0.6,
            "fill-outline-color": p.building
        }
    }));

    // OSM buildings — preferred at higher zoom
    if osm_loaded {
        layers.push(json!({
            "id": "osm-buildings",
            "type": "fill",
            "source": "osm_buildings",
            "source-layer": "buildings",
            "minzoom": 14,
            "paint": {
                "fill-color": p.building,
                "fill-opacity": 0.55,
                "fill-outline-color": p.building
            }
        }));
    }

    // ── Roads (BLACK, width by class) ──
    // Mapbox roads (z0-13)
    layers.push(json!({
        "id": "mapbox-roads-casing",
        "type": "line",
        "source": "mapbox_roads",
        "source-layer": "mapbox_roads",
        "layout": { "line-cap": "round", "line-join": "round" },
        "paint": {
            "line-color": p.road_casing,
            "line-opacity": 0.6,
            "line-width": road_casing_width_expr("class"),
        }
    }));
    layers.push(json!({
        "id": "mapbox-roads",
        "type": "line",
        "source": "mapbox_roads",
        "source-layer": "mapbox_roads",
        "filter": road_minzoom_filter("class"),
        "layout": { "line-cap": "round", "line-join": "round" },
        "paint": {
            "line-color": p.road,
            "line-width": road_width_expr("class"),
        }
    }));

    // OSM roads (z5+ — preferred at higher zoom since they have all minor roads)
    if osm_loaded {
        layers.push(json!({
            "id": "osm-roads-casing",
            "type": "line",
            "source": "osm_roads",
            "source-layer": "roads",
            "minzoom": 12,
            "layout": { "line-cap": "round", "line-join": "round" },
            "paint": {
                "line-color": p.road_casing,
                "line-opacity": 0.55,
                "line-width": road_casing_width_expr("highway"),
            }
        }));
        layers.push(json!({
            "id": "osm-roads",
            "type": "line",
            "source": "osm_roads",
            "source-layer": "roads",
            "minzoom": 5,
            "filter": road_minzoom_filter("highway"),
            "layout": { "line-cap": "round", "line-join": "round" },
            "paint": {
                "line-color": p.road,
                "line-width": road_width_expr("highway"),
            }
        }));
    }

    // ── 3D building extrusion (Dar es Salaam visible at z14+)
    // Mapbox-imported buildings carry a `height` attribute. We use it for the
    // extruded fill; tag-only buildings get a default 6m height so they aren't
    // invisible.
    layers.push(json!({
        "id": "mapbox-buildings-3d",
        "type": "fill-extrusion",
        "source": "mapbox_buildings",
        "source-layer": "mapbox_buildings",
        "minzoom": 14,
        "paint": {
            "fill-extrusion-color": p.building,
            "fill-extrusion-height": ["coalesce", ["get", "height"], 6.0],
            "fill-extrusion-base": ["coalesce", ["get", "min_height"], 0.0],
            "fill-extrusion-opacity": 0.85,
        }
    }));
    if osm_loaded {
        // OSM buildings — flatter, fixed default height. Tag-level `building:levels`
        // gives a coarser estimate; we keep it cheap.
        layers.push(json!({
            "id": "osm-buildings-3d",
            "type": "fill-extrusion",
            "source": "osm_buildings",
            "source-layer": "buildings",
            "minzoom": 15,
            "paint": {
                "fill-extrusion-color": p.building,
                "fill-extrusion-height": 4.5,
                "fill-extrusion-base": 0.0,
                "fill-extrusion-opacity": 0.7,
            }
        }));
    }

    // Railways (track style, kept from existing viewer)
    layers.push(json!({
        "id": "railways-base",
        "type": "line",
        "source": "railways",
        "source-layer": "railways",
        "layout": { "line-cap": "round" },
        "paint": {
            "line-color": "#444444",
            "line-width": ["interpolate", ["linear"], ["zoom"], 5, 1.5, 14, 4]
        }
    }));
    layers.push(json!({
        "id": "railways-ties",
        "type": "line",
        "source": "railways",
        "source-layer": "railways",
        "paint": {
            "line-color": "#dddddd",
            "line-width": ["interpolate", ["linear"], ["zoom"], 5, 0.5, 14, 1.5],
            "line-dasharray": [2, 1]
        }
    }));

    // Ferry routes — dashed blue
    layers.push(json!({
        "id": "ferry-routes",
        "type": "line",
        "source": "ferry_routes",
        "source-layer": "ferry_routes",
        "paint": {
            "line-color": "#2c7fb8",
            "line-width": 2,
            "line-dasharray": [2, 2]
        }
    }));

    // Symbol layers using the sprite atlas
    layers.push(json!({
        "id": "seaports-icon",
        "type": "symbol",
        "source": "seaports",
        "source-layer": "seaports",
        "layout": {
            "icon-image": "seaport",
            "icon-size": ["interpolate", ["linear"], ["zoom"], 4, 0.5, 14, 1.0],
            "icon-allow-overlap": true,
            "text-field": ["get", "name"],
            "text-font": ["Noto Sans Regular"],
            "text-size": ["interpolate", ["linear"], ["zoom"], 7, 10, 14, 13],
            "text-anchor": "top",
            "text-offset": [0, 0.9],
            "text-optional": true
        },
        "paint": {
            "text-color": p.text,
            "text-halo-color": p.text_halo,
            "text-halo-width": 1.5
        }
    }));
    layers.push(json!({
        "id": "railway-stations-icon",
        "type": "symbol",
        "source": "railway_stations",
        "source-layer": "railway_stations",
        "layout": {
            "icon-image": "railway",
            "icon-size": ["interpolate", ["linear"], ["zoom"], 6, 0.5, 14, 1.0],
            "icon-allow-overlap": true,
            "text-field": ["get", "name"],
            "text-font": ["Noto Sans Regular"],
            "text-size": ["interpolate", ["linear"], ["zoom"], 9, 10, 14, 13],
            "text-anchor": "top",
            "text-offset": [0, 0.9],
            "text-optional": true
        },
        "paint": {
            "text-color": p.text,
            "text-halo-color": p.text_halo,
            "text-halo-width": 1.5
        }
    }));
    layers.push(json!({
        "id": "airports-icon",
        "type": "symbol",
        "source": "airports",
        "source-layer": "airports",
        "layout": {
            "icon-image": "airport",
            "icon-size": ["interpolate", ["linear"], ["zoom"], 4, 0.55, 10, 0.85, 16, 1.1],
            "icon-allow-overlap": true,
            "icon-ignore-placement": true,
            "text-field": ["coalesce", ["get", "iata"], ["get", "name"]],
            "text-font": ["Noto Sans Regular"],
            "text-size": ["interpolate", ["linear"], ["zoom"], 6, 11, 12, 14],
            "text-anchor": "top",
            "text-offset": [0, 1.0],
            "text-optional": true
        },
        "paint": {
            "text-color": p.text,
            "text-halo-color": p.text_halo,
            "text-halo-width": 1.8
        }
    }));

    // Tanzania flag landmark in Dar es Salaam.
    // The extrusions use small square footprints for the base, pole, and cap;
    // the wide flag sprite is anchored at the top of the pole.
    let dar_lon = 39.2880_f64;
    let dar_lat = -6.8160_f64;
    let pole_d = 0.000006_f64;
    let base_d = 0.000018_f64;
    let cap_d = 0.000010_f64;
    let landmark_geojson = json!({
        "type": "FeatureCollection",
        "features": [
            {
                "type": "Feature",
                "properties": {
                    "kind": "pole",
                    "part": "base",
                    "height": 5.0,
                    "base": 0.0,
                    "color": "#6f7378"
                },
                "geometry": {
                    "type": "Polygon",
                    "coordinates": [[
                        [dar_lon - base_d, dar_lat - base_d],
                        [dar_lon + base_d, dar_lat - base_d],
                        [dar_lon + base_d, dar_lat + base_d],
                        [dar_lon - base_d, dar_lat + base_d],
                        [dar_lon - base_d, dar_lat - base_d],
                    ]]
                }
            },
            {
                "type": "Feature",
                "properties": {
                    "kind": "pole",
                    "part": "shaft",
                    "height": 62.0,
                    "base": 4.0,
                    "color": "#aeb4ba"
                },
                "geometry": {
                    "type": "Polygon",
                    "coordinates": [[
                        [dar_lon - pole_d, dar_lat - pole_d],
                        [dar_lon + pole_d, dar_lat - pole_d],
                        [dar_lon + pole_d, dar_lat + pole_d],
                        [dar_lon - pole_d, dar_lat + pole_d],
                        [dar_lon - pole_d, dar_lat - pole_d],
                    ]]
                }
            },
            {
                "type": "Feature",
                "properties": {
                    "kind": "pole",
                    "part": "cap",
                    "height": 66.0,
                    "base": 61.0,
                    "color": "#d8dde2"
                },
                "geometry": {
                    "type": "Polygon",
                    "coordinates": [[
                        [dar_lon - cap_d, dar_lat - cap_d],
                        [dar_lon + cap_d, dar_lat - cap_d],
                        [dar_lon + cap_d, dar_lat + cap_d],
                        [dar_lon - cap_d, dar_lat + cap_d],
                        [dar_lon - cap_d, dar_lat - cap_d],
                    ]]
                }
            },
            {
                "type": "Feature",
                "properties": { "kind": "flag", "name": "Tanzania" },
                "geometry": {
                    "type": "Point",
                    "coordinates": [dar_lon, dar_lat]
                }
            }
        ]
    });
    sources.insert("landmarks".into(), json!({
        "type": "geojson",
        "data": landmark_geojson
    }));
    layers.push(json!({
        "id": "landmark-flagpole",
        "type": "fill-extrusion",
        "source": "landmarks",
        "filter": ["==", ["get", "kind"], "pole"],
        "minzoom": 11,
        "paint": {
            "fill-extrusion-color": ["to-color", ["get", "color"]],
            "fill-extrusion-height": ["to-number", ["get", "height"]],
            "fill-extrusion-base": ["to-number", ["get", "base"]],
            "fill-extrusion-opacity": 1.0,
        }
    }));
    layers.push(json!({
        "id": "landmark-flag",
        "type": "symbol",
        "source": "landmarks",
        "filter": ["==", ["get", "kind"], "flag"],
        "minzoom": 11,
        "layout": {
            "icon-image": "tanzania_flag",
            "icon-size": ["interpolate", ["linear"], ["zoom"], 11, 0.58, 14, 1.15, 18, 2.2],
            "icon-anchor": "bottom-left",
            "icon-offset": [2, -58],
            "icon-allow-overlap": true,
            "icon-ignore-placement": true,
            "text-field": "Tanzania",
            "text-font": ["Noto Sans Regular"],
            "text-size": ["interpolate", ["linear"], ["zoom"], 11, 12, 14, 16, 18, 20],
            "text-anchor": "top",
            "text-offset": [0, 0.9],
            "text-optional": true,
        },
        "paint": {
            "text-color": p.text,
            "text-halo-color": p.text_halo,
            "text-halo-width": 2.4,
        }
    }));

    let style = json!({
        "version": 8,
        "name": "Tanzania — all layers",
        "glyphs": format!("{base}/services/map_assets/glyphs/{{fontstack}}/{{range}}.pbf"),
        "sprite": format!("{base}/services/map_assets/sprites/default/sprite"),
        "sources": sources,
        "layers": layers,
        "center": [35.5, -6.5],
        "zoom": 5.6,
        // Default pitch so 3D building extrusions + flagpole read as 3D
        "pitch": 45,
        "bearing": -15
    });

    Json(style)
}
