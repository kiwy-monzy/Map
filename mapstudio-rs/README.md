# MapMap Studio (Rust) — roads · bridges · railways · parcels on a real map

The integrated home of the four uploaded kits — **mapmap-area** (the
shared road/bridge/railway drawing library), the **Godot road-generator
Rust workspace** (WFC road network), the **Godot road-piece plugin**
(70+ GLB pieces) and the **mapbox-3d-builder** (building extraction from
Mapbox vector tiles) — merged into one Rust workspace and one editor.

```
crates/
  mapkit/         the shared kit (UI-framework free, serde, tested)
    model.rs      roads (lanes, medians, surfaces, arrows, node_z surveys)
                  bridges (extradosed / cable-stayed / arch / viaduct,
                  pylons, fan-harp cables, piers, approach ramps)
                  railways = ways whose lanes are rails (1.435 m SGR gauge)
    parcel.rs     property lines: cadastral parcels traced on the map
    mercator.rs   Web-Mercator tile math + lat/lon ↔ local metres
    tiles.rs      shiftable raster tiles (OSM / Mapbox streets / satellite)
                  with a disk cache
    mvt.rs        Mapbox Vector Tile decoding: buildings (+heights),
                  roads (+class/name/structure), water, land cover
    scene.rs      the map scene + GeoJSON export
    sinza.rs      the Sinza ward (Dar es Salaam) demo scene
    draw/         Render2D / Render3D traits + all road/bridge drawing
    roadgen/      the Godot road-generator node model (manager, container,
                  road point, intersection, segment, lane, WFC network)
  mapstudio/      the eframe editor: shiftable tile basemap, draw tools,
                  2D plan + 3D view, extraction buttons, save/load/GeoJSON
  mapstudio-demo/ headless demo CLI + a small software rasterizer
                  (z-buffer, perspective-correct, ear-clipping)
godot-roadkit/    the Godot 4 project + RoadKit editor plugin
```

## Build & run

```bash
cargo build --release
# the editor (needs a display):
cargo run -p mapstudio
# the demo CLI:
./target/release/mapstudio-demo sinza out --radius 1 --basemap osm
#   --basemap osm | streets | satellite    --radius 2 = 5×5 tile block
# other commands:
./target/release/mapstudio-demo layers 15 19953 17002   # dump MVT layers
./target/release/mapstudio-demo render scene.json out   # render a saved scene
```

`MAPBOX_ACCESS_TOKEN` overrides the bundled demo token;
`MAPTILE_CACHE` sets the raster/vector cache dir (default `tilecache`).

## What the Sinza demo does

`mapstudio-demo sinza out` :

1. Builds the drawn Sinza ward scene: Shekilango Road (4 lanes, median),
   New Bagamoyo Road (dual carriageway), concrete feeder streets, a
   commuter **railway** (rails a way whose lanes are rails), a collector
   crossing the Msimbazi valley on an **extradosed bridge** (two A-frame
   pylons, 9 stay cables a side, piers, approach ramps) and three
   **property lines** (cadastral parcels with registry references).
2. **Pulls the buildings and roads of the place** out of 9 Mapbox vector
   tiles around the ward: ~9,800 buildings with heights, ~1,900 OSM
   roads by class, 61 water / wood / grass / sand ground areas.
3. Fetches 25 shiftable OSM raster tiles for the map reference.
4. Saves `sinza-scene.json` (reloadable in the editor) and
   `sinza.geojson` (crs EPSG:4326 — drops straight into QGIS/Mapbox).
5. Renders: `sinza-2d-map.png` (basemap + parcels + ways),
   `sinza-2d-plan.png` (vector plan), `sinza-3d-aerial.png`,
   `sinza-3d-bridge.png` (bridge showcase), `sinza-3d-top.png`,
   `sinza-3d-street.png`.

The extraction window is centred on Sinza ward, Kinondoni
(`-6.7766, 39.2113`, z15 tile 19953/17002). Change the ward by editing
`crates/mapkit/src/sinza.rs` — every layer follows the origin.

## Editor controls

- Drag = pan (2D) / orbit (3D), Shift-drag = pan (3D), wheel = zoom.
- Tools: Select · Road · Railway · Bridge (click two stations along a
  drawn road) · Parcel · Ground · Bulldoze · Measure.
- Enter / double-click finishes a draft, Esc cancels; clicks snap to
  nearby road centrelines.
- Left panel: tile style (OSM / Mapbox Streets / Satellite), tile zoom,
  **Extract Sinza 3×3 / 5×5** building+road extraction.
- Right panel: road width / lanes / surface, parcel labels, scene stats,
  Save JSON / Load / Export GeoJSON.

## Tests

```bash
cargo test --workspace
```

covers Mercator round-trips (incl. the Sinza tile), median/carriageway
math, bridge ramp continuity (no step at the toe), survey interpolation,
parcel geometry, ear-clipping triangulation on concave rings and a
software-render integration test (roads must survive the z-buffer).

## Notes carried over from the sources

- The kit's `Bridge.approach()` keeps Egregoria's rule that a bridge
  without a ramp is a step: lifts blend 0→deck over a 6% approach.
- `mvt.rs` fixes the mapbox-3d-builder's mercator inverse (the π must be
  *inside* `sinh` — the original dropped every latitude to the equator).
- Tile pixels, extracted buildings and drawn roads share one ground
  plane via `mercator::geo_to_world`, so a satellite tile and a building
  footprint line up pixel-for-pixel.
EOF
echo "README written" && wc -l README.md