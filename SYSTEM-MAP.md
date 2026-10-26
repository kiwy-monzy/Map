# System Map — `G:\Github2026\Map`

Generated: 2026-10-20 · Updated: 2026-10-22 (added `faras-rs\`, §3.13) · Method: recursive scan of all manifests (Cargo.toml / package.json / requirements.txt), READMEs, git remotes and folder trees.

This workspace is a **Tanzania transport & mapping workshop**: live vehicle tracking (Bolt taxis, ships, flights), the SGR railway ticketing stack, and a map-rendering toolchain (vector tiles, 3D buildings, carto styling, Mapillary imagery).

---

## 1. TL;DR — how many things

| Metric | Count |
|---|---|
| Top-level folders | **13** |
| Buildable project manifests found (Cargo.toml / package.json) | **36** |
| Real project units (mvt-rs root `package.json` is Tailwind tooling only → 35) | **35** |
| **Unique systems** after removing vendored/duplicate copies | **29** |
| Vendored duplicate copies (kept for reference, risk of drift) | 6 (see §5) |
| External map/data providers | **15** — 7 basemap + 1 imagery + 6 transport/road + NAPA address/postcode (see §8) |
| Planned systems | 0 (`waze-rs` has since landed on disk — see §3.11) |
| Empty folders | 1 (`SGR2026\sgr-coach-api`) |

The two you asked about: **Bolt** = `BoltRust\` (app) + `fleet\bolt\` (client crate), **Mapillary** = `mapillary-rs\`.

### Tech mix
- **Rust**: 26 crates (tracking clients, tile servers, renderers)
- **Node/TypeScript**: 4 apps (React tracker UI, WhatsApp bots, seat-layout module, MapLibre viewer)
- **Python**: 2 apps (SGR ticketing middleware, FastAPI + Qt + WhatsApp)

---

## 2. Big picture — how the systems relate

```
                    ┌─────────────────────────────────────────────┐
                    │  mvt-rs  ⭐ HUB (vector tile server, fork)  │
                    │  serves everything as MapLibre/Mapbox tiles │
                    └──────┬───────────┬───────────┬──────────────┘
       vendored copies →   │           │           │
   ┌───────────────────────┘           │           └────────────────┐
   │   fleet/ (tracking client crates) │  mapbox-3d-builder/        │
   │   ├─ bolt (Bolt taxis)            │  (MVT → 3D buildings)      │
   │   ├─ marinetraffic / marineradar  │                            │
   │   ├─ flightradar24-rust           │  SGR2026/ (railway         │
   │   ├─ fleet-lib (façade)           │  ticketing: Python/Node)   │
   │   └─ sgrtz-rs (SGR tickets)       │  mvt-rs::crates::fleet::sgr│
   │                                   │  (Rust SGR schedules+seats)│
   │                                   │                            │
   ├── BoltRust/        standalone Bolt ride tracker (Rocket+gRPC+React)
   ├── Mapkit/          mapkit server + web picker (tile streaming)
   ├── mapstudio-rs/    map drawing studio (roads/bridges/railways/parcels)
   ├── osm-carto-preview/  OSM carto style renderer over Tanzania
   ├── grass-rendering/    GPU grass experiment (wgpu)
    ├── mapillary-rs/    Mapillary API v4 client (street imagery)
    ├── faras-rs/        Faras ride-hailing API client (fares, drivers, trips) (§3.13)
    └── waze-rs/         (planned) Waze roads per tile + Waze styling (§3.11)
```

- **mvt-rs** embeds copies of `fleet/*` crates and `mapbox-3d-builder` inside its own workspace, and adds Tanzania-specific layers (`tz-extract`, railways geojson, fleet/wallet admin pages).
- **SGR** (Tanzania Standard Gauge Railway) exists in **4 variants**: Rust clients (`fleet\sgrtz-rs`, `mvt-rs\crates\fleet\sgr`) and Python/Node apps (`SGR2026\*`).
- Recurring geography: Dar es Salaam (`-6.77, 39.22`), Dodoma — all test tiles and assets are Tanzania.

---

## 3. Per-folder maps

### 3.1 `BoltRust\` — Bolt taxi ride tracker (standalone app)
Git: local only (branch `main`, no origin). Stack: Rust (Rocket + tonic gRPC + Diesel/PostgreSQL) + React.

```
BoltRust\
├── Cargo.toml              crate "bolt_rust" — bins: bolt_rust (src/main.rs), grpc_client (src/grpc_client.rs)
├── build.rs                tonic-build (gRPC codegen)
├── .env / .env.example     DATABASE_URL=postgres://…/bolt_rust, BOLT_DEVICE_UUID, BOLT_AUTH_USERNAME
├── diesel.toml             Diesel migration config (PostgreSQL)
├── POSTGRES_SETUP.md       DB creation guide
├── REASME.md               run notes (pickup_service / pickup_client on :50052) — typo of README
├── taxi.db                 SQLite file (older/legacy DB)
├── test_body.json          manual request body
├── test_curl.rs            builds Bolt API curl (user.live.boltsvc.net, country=tz, Dar coords)
├── test_request*.bat       request test scripts
├── src\                    ⚠ MISSING — Cargo.toml expects src/main.rs + src/grpc_client.rs
└── bolt-tracker-frontend\  React + TypeScript + Vite + Leaflet map UI
    ├── package.json        deps: react, react-leaflet, leaflet
    └── index.html, vite.config.ts, tsconfig*, src\
```
**Does:** polls Bolt's user API for active rides (pickup tracking) and shows vehicles on a Leaflet map. **Status:** backend source folder `src\` is absent → does not compile as-is.

### 3.2 `fleet\` — live-vehicle tracking client crates (toolbox)
No `.git` (plain folder). 6 crates, no workspace manifest at root.

```
fleet\
├── bolt\                       Bolt Taxi user API client
│   ├── Cargo.toml              crate "bolt" (outer copy)
│   ├── src\                    outer copy sources
│   ├── assets\                 (in bolt\bolt) vehicle icons
│   └── bolt\                   ← REAL crate, the one fleet-lib depends on
│       ├── Cargo.toml          "bolt" 0.1.0 — "Stateless Bolt Taxi user API client", AGPL-3.0
│       ├── src\                client.rs, types.rs, categories.rs, country_infer.rs,
│       │                       icons.rs, map_view.rs, vehicle.rs, lib.rs
│       └── assets\             bolt, boda (moto), bajaji (tuk-tuk), xl, electric, airport icons
├── fleet-lib\                  "fleet-lib" — unified façade: bolt + marinetraffic + flightradar24-rust
│   └── src\                    airport_service.rs, bolt_service.rs, flight_service.rs,
│                               marine_service.rs, radar.rs, ship_types.rs, lib.rs
├── flightradar24-rust\         "flightradar24-rust" — FlightRadar24 client (async, protobuf) + Axum REST server
│   ├── protos\                 12 protos: live_feed, live_trail, live_flight_status, nearest_flights,
│   │                           top_flights, playback_flight, historic_trail, follow_flight, search…
│   └── src\                    client.rs, airport_client.rs, airport_db.rs, airport_models.rs,
│                               airport_service.rs, models.rs, search.rs, lib.rs
├── marineradar\                "marineradar" — vessel marker geometry/styling for AIS displays (MIT)
│   └── src\lib.rs              arrow (underway small), true-scale hull pentagon (large), dot (anchored)
├── marinetraffic\              "marinetraffic" — MarineTraffic get_info_window_json client
│   ├── proto\                  info_window.proto, tile_mob.proto
│   └── src\lib.rs
└── sgrtz-rs\                   "sgrtz-rs" — Tanzania SGR ticketing client
    ├── assets\                 train/seat assets
    └── src\                    client.rs, models.rs, seat_layout.rs, lib.rs
                                schedules, coaches, SVG seat layout, full booking flow
```

### 3.3 `grass-rendering\` — GPU grass rendering experiment
Git: fork of `Umatriz/grass-rendering`, branch `abstraction`. Stack: Rust 2024 + wgpu.

```
grass-rendering\
├── Cargo.toml              crate "grass-rendering"
├── shaders\                triangle.slang → triangle.spv (SPIR-V)
├── src\
│   ├── main.rs, windowing.rs, transform.rs, dense_storage.rs
│   └── rendering\          asset\, pipelines\, camera.rs, depth.rs, mesh.rs,
│                           render_context.rs, descriptor_management.rs, utils.rs
└── log.txt                 run log
```
**Does:** renders instanced grass with wgpu pipelines — graphics experiment, not map-specific.

### 3.4 `mapbox-3d-builder\` — Mapbox MVT → 3D buildings
No `.git`. Stack: Rust + protobuf + wgpu renderer.

```
mapbox-3d-builder\
├── Cargo.toml              crate "mapbox_3d_buildings"
├── build.rs                protobuf codegen
├── proto\vector_tile.proto Mapbox Vector Tile schema
├── models\                 downloaded tiles: tile_15_1995x_1700x.mvt (z15, Dar es Salaam) + models.zip
├── download_tiles.ps1      tile fetch script
└── src\                    main.rs, mapbox.rs (tile source), mvt.rs + mvt\decode.rs (MVT decode),
                            buildings.rs (building meshes), renderer.rs, bin\
```
**Does:** downloads Mapbox vector tiles, decodes buildings (+heights), builds 3D meshes and renders them. **Vendored copy** exists at `mvt-rs\crates\mapbox-3d-builder`.

### 3.5 `mapillary-rs\` — Mapillary API v4 client  *(your "mapilary")*
No `.git`. Stack: Rust (ureq transport).

```
mapillary-rs\
├── Cargo.toml              crate "mapillary-rs" — "vendored into ArchCraft (ureq transport)"
├── config.yaml / config.example.yaml   API token + options
└── src\                    lib.rs, client.rs, auth.rs, http.rs, config.rs,
                            model.rs, tiles.rs, terrain.rs, error.rs
```
**Does:** client for Mapillary API v4 — street-level imagery: image metadata, tiles, terrain. Consumed by other map tooling (ArchCraft).

### 3.6 `Mapkit\` — mapkit tile server + web zone picker
Git: `kiwy-monzy/Mapkit`, branch `main`.

```
Mapkit\
├── mapkit\                 crate "mapkit" 0.8.0 — the map data kit for the Egregoria map editor
│   ├── src\
│   │   ├── boundaries.rs, mercator.rs, mvt.rs, pbf.rs, terrain.rs (Mapbox terrain-RGB DEM),
│   │   │   tiles.rs, style.rs, layers.rs, formats.rs, grab.rs, bundle.rs (.mapbin), cli.rs
│   │   ├── bin\mapkit_server_standalone.rs
│   │   └── server\         Rocket + Diesel (SQLite) tile service: tiles.rs (XYZ raster/MVT/DEM),
│   │                       admin.rs, collections.rs, layers.rs, prefetch.rs, preview.rs,
│   │                       upstream.rs, state.rs, schema.rs, launch.rs, swagger.html
│   └── migrations\sqlite\
└── mapkit-web\             npm "mapkit-web" 0.8.1 — Vite + Leaflet zone picker UI
    └── src\main.ts, style.css
```
**Does:** pipeline boundaries → zone polygons → Mapbox tiles (streets-v8 + terrain DEM) → one Mercator → road graph + DEM; streams XYZ tiles from a shared `tilecache/`; can boot embedded in the Egregoria game process (`mapkit::server::spawn_embedded`) or standalone binary.

### 3.7 `mapstudio-rs\` — MapMap Studio (draw on real maps)
No `.git`. Rust workspace (3 crates). License MIT.

```
mapstudio-rs\
├── Cargo.toml              workspace: crates/mapkit, crates/mapstudio, crates/mapstudio-demo
├── README.md               merges 4 kits: mapmap-area, Godot road-generator (WFC),
│                           Godot road-piece plugin (70+ GLB), mapbox-3d-builder
├── crates\
│   ├── mapkit\             "mapkit" (MapMap area kit — DIFFERENT from Mapkit\mapkit!):
│   │                       model.rs (roads/bridges/railways 1.435 m SGR gauge), parcel.rs
│   │                       (cadastral parcels), mercator.rs, tiles.rs (raster + disk cache),
│   │                       mvt.rs (buildings+heights, roads, water), scene.rs, proto\, build.rs
│   ├── mapstudio\          "mapstudio" — the editor: roads, bridges, railways + property lines
│   │                       on shiftable Mercator tiles, building extraction
│   └── mapstudio-demo\     "mapstudio-demo" — headless: extract buildings+roads of a place,
│                           place drawn roads/bridges/railways/parcels, render PNGs
├── out\                    render output
└── tilecache\              raster tile cache
```

### 3.8 `mvt-rs\` — ⭐ the hub: MVT Server + fleet/wallet/TZ extensions
Git: fork of `mvt-proj/mvt-rs` (MVT Server v0.19.1 by Jose Jachuf), branch `main`. Stack: Rust (Salvo + PostGIS `ST_AsMVT`) + Tera templates + Lua plugins + Node (Tauri viewer).

```
mvt-rs\
├── Cargo.toml              "mvt-server" 0.19.1 + workspace:
│                           members: applewallet, mapbox-3d-builder, tauri-viewer/src-tauri,
│                           tz-extract, fleet/{bolt,fleet-lib,flightradar24-rust,marinetraffic}
│                           EXCLUDED: fleet/sgr
├── package.json            Tailwind css build only (not a system)
├── src\                    main.rs, routes.rs, error.rs, i18n.rs
│   ├── api\                catalog, database, plugins, raster, users (REST API)
│   ├── auth\               handlers, models, tests, utils (Basic Auth / JWT)
│   ├── config\             yaml/env config
│   ├── db\                 categories, groups, layers, settings, styles, users,
│   │                       system_settings, seed
│   ├── filters\            connection, metadata, parser, builder, types
│   ├── html\               admin pages, maps, styles, catalog, assets, pages
│   ├── models\ monitor\    Prometheus collector, metrics, watcher
│   ├── plugins\            Lua plugin engine (builder, parser, types)
│   └── services\           tiles\ + custom_raster, fleet, health, legends, mapbox,
│                           osm_extract, raster, rtc, styles, style_auto, wallet
├── crates\
│   ├── applewallet\        "applewallet" — Apple Wallet .pkpass generator/signer +
│   │                       pass-update web service with APNs push (MIT)
│   ├── tauri-viewer\       "mvt-rs-viewer" — desktop viewer: MapLibre GL + three.js (Vite,
│   │                       package.json) + Rust Tauri shell (src-tauri\Cargo.toml)
│   ├── tz-extract\         "tz-extract" — Tanzania OSM admin tree/roads/buildings → bundled model
│   ├── mapbox-3d-builder\  COPY of top-level mapbox-3d-builder
│   └── fleet\              COPIES of top-level fleet: bolt, fleet-lib,
│       │                   flightradar24-rust, marinetraffic
│       └── sgr\            "sgr" — TRC schedules + coach seat-layout models/renderer +
│                           real API client + optional HTTP server (bin\server.rs);
│                           assets: train_sample.json, seat PNGs
├── templates\              Tera: admin (fleet.html, wallet.html, rooms.html, geodata.html…),
│                           catalog, mapview, styles, glyphs, sprites
├── static\ plugins\        compiled assets; Lua plugins: marine.lua, public_airports.lua,
├── plugin-examples\        public_mapbox_roads.lua + 8 examples (area_threshold, user_access,
│                           zoom_density, time_window, status_filter…)
├── migrations\ sql\        7 DB migrations (users, layers, system_settings, datasource types,
│                           custom raster providers) + add_railway_layer.sql,
│                           rebuild_mapbox_tables.sql, sample_data.sql
├── config\                 config.yaml, config.db, mvtrs.db
├── data\                   fleet\ geojson (airports, ferry_routes, railways, railway_stations,
│                           seaports), osm-extract SQLite bundles (admin/buildings/roads +
│                           bundle.bin + bundle.safetensors), seed\, tiles.db
├── docs\ examples\ tests\ scripts\ freebsd\ (rc.d) locales\ (en-US, es-AR, it-IT)
├── TUTORIAL.md README.md AGENTS.md CLAUDE.md
└── server.log server.err.log panic.log mapbox-import.log tz-railways.geojson
```
**Does:** publishes any PostGIS table/view as vector tiles; multi-DB, admin web UI (users, groups, layers, styles, categories), disk/Redis caching, glyphs/sprites servers, JWT/Basic auth, Prometheus metrics, Lua per-layer filters. **This fork adds:** fleet tracking layers (Bolt/marine/flight), Apple Wallet passes, Tanzania OSM extract + railway layers, desktop viewer.

### 3.9 `osm-carto-preview\` — OSM carto style preview renderer
No `.git`. Stack: pure Rust (GPU render).

```
osm-carto-preview\
├── Cargo.toml              "osm-carto-preview" — "Pure-Rust OSM tile server previewing
│                           openstreetmap-carto styling over Tanzania"
├── src\                    main.rs, osm.rs, mercator.rs, style.rs, palette.rs, render.rs, gpu.rs
├── assets\                 palette\, NotoSans-Regular/Bold.ttf, carto.toml
├── openstreetmap-carto\    vendored upstream openstreetmap-carto style repo
├── render-check\           verification renders v2-z6…z13
└── (root)                  test tiles: z6-dodoma.png, z7-central.png, z12-dar.png,
                            z8/z11/z12/z13 PNGs, server.log, render-verify.log
```
**Does:** renders OSM tiles in Rust following the openstreetmap-carto style, verified against Tanzania tiles (Dodoma z6, Dar es Salaam z12).

### 3.10 `SGR2026\` — Tanzania SGR railway ticketing stack
No `.git`. Mixed Python + Node. 5 folders (one empty).

```
SGR2026\
├── SGR\                        Python FastAPI middleware (original)
│   ├── app.py, README.md       "sgr-ticketing-middleware — connects SGR ticketing
│   │                            system and Sarufi Platform"
│   ├── requirements.txt        fastapi, httpx, uvicorn…
│   ├── database.db, logger.py, media.py, seats.py
│   ├── medula\ models\ sgrapi\ utilities\   (python packages)
│   └── seat-*.png, train_seat_map_*.png     rendered seat maps
├── sgr-ticketing-middleware-2025\   NEWER Python middleware (superset of SGR\)
│   ├── app.py + same medula/models/sgrapi/utilities packages
│   ├── form.ui, ui_form.py, SGR_qt.pyproject — PySide6 desktop UI
│   ├── webhook.py, whatsapp.py, whatsapp_bot.py, whatsapp_bot.js, logger.js,
│   │   models.js, utilities.js — WhatsApp bot (Sarufi) in py & js
│   ├── cache.py, session_cache.db, sgr_api_client.py, rc_data.py
│   ├── postman_curls.md, test_api.py, flow.html
│   └── requirements.txt        PySide6, fastapi, sqlmodel, python-jose, passlib…
├── SGR-BOT-2025\               Node AWS Lambda chatbot
│   ├── package.json            "Sample Lambda for WhatsApp and Amazon Lex chatbot
│   │                            integration" — aws-serverless-express, Lex v2,
│   │                           sqlite3, canvas, axios
│   ├── app.js, chatbot.js, sgrApi.js, messageHelper.js, webHook.js, deepseek_ai.py
│   ├── src\states\             otpRequest.js, seatLayout.js
│   └── tests\ (integration, unit), uploads\, whatsapp.db
├── SGR-seat-layout-2025\       Node seat-layout module + service
│   ├── package.json            "seat-layout" — generate/manage train seat layouts
│   │                           (canvas, express, whatsapp-cloud-api)
│   └── server.js, index.js, src\seatLayout.js, build\, images\ (seat icons)
└── sgr-coach-api\              ⚠ EMPTY — no files at all
```

### 3.11 `waze-rs\` — PLANNED: Waze roads per tile + Waze road styling

Status: **designed 2026-10-20, no code on disk yet.** Rust crate (ureq + serde, same pattern as `mapillary-rs`), to live at workspace root. Fetches Waze road features **per XYZ tile** and styles them the Waze way.

**Endpoint (verified live 2026-10-20 — HTTP 200, ~502 KB, anonymous, read-only):**
```
GET https://www.waze.com/row-Descartes/app/Features
    ?bbox={w},{s},{e},{n}          ← Web-Mercator tile bounds (same math as mapkit/mapstudio mercator.rs)
    &roadTypes=1,2,3,4,5,6,7,8,9,10,15,16,17,18,19,20,22
    &zoomLevel={z}                  ← tile z, WME caps display at ~17 → clamp
    &language=en&v=2&apiV2=true&mapComments=true
    &venueLevel=4&venueFilter=1,1,1,0&sandbox=true&requestUUID={uuid}
```
No API key, no cookies needed for small reads (verified with and without cookies). **Writes need a logged-in WME session → out of scope** (Waze ToS; keep it read-only and politely paced).

**Planned layout:**
```
waze-rs\
├── Cargo.toml        crate "waze-rs" — ureq + serde
├── config.yaml       pacing/rate-limit, roadTypes filter, cache dir
└── src\
    ├── lib.rs, client.rs      Features fetch per tile
    ├── model.rs               Segment/Node/Venue/Street/City (serde)
    ├── geo.rs                 tile ↔ bbox Web-Mercator (reuse osm-carto-preview math)
    ├── style.rs               ROAD_TYPE → color/width/dash (below) + OSM highway mapping
    ├── cache.rs               per-tile disk cache (tilecache/ compatible)
    └── bin\server.rs          optional: serve tiles as GeoJSON/MVT into mvt-rs
```

**Response shape (verified):** top-level `users, segments, nodes, connections, streets, cities, states, countries, venues, junctions, bigJunctions, permanentHazards, userAreas, restrictedEditingAreas, mapComments, signTypes`; features under `<group>.objects`. Sample 1.4 km box @ z17: 430 segments, 308 nodes, 6 venues. Segment carries: `id, roadType, geometry (lon/lat pairs), primaryStreetID, streetIDs, fwd/revMaxSpeed, length, lockRank, restrictions, lanesInfo, tolls, createdBy/updatedBy…`

**Official roadType enum — extracted from Waze's own WME bundle (v2.374), cross-checked vs community scripts; matches the API's `roadTypes` filter exactly:**

| # | SDK name | Road | # | SDK name | Road |
|---|---|---|---|---|---|
| 1 | STREET | Street | 8 | OFF_ROAD | Off-road trail |
| 2 | PRIMARY_STREET | Primary Street | 9 | WALKWAY | Walkway |
| 3 | FREEWAY | Freeway | 10 | PEDESTRIAN_BOARDWALK | Pedestrian boardwalk |
| 4 | RAMP | Ramp | 15 | FERRY | Ferry |
| 5 | WALKING_TRAIL | Walking trail | 16 | STAIRWAY | Stairway |
| 6 | MAJOR_HIGHWAY | Major Highway | 17 | PRIVATE_ROAD | Private road |
| 7 | MINOR_HIGHWAY | Minor Highway | 18 | RAILROAD | Railroad |
| | | | 19 | RUNWAY_TAXIWAY | Runway/taxiway |
| | | | 20 | PARKING_LOT_ROAD | Parking lot road |
| | | | 22 | ALLEY | Alley |

(11–14 and 21 do not exist — the URL's list is every valid type.)

**Waze road styling (documented palettes):**
- In-app *Map Editors* display (per BGR): **purple** = interstates/freeways, **blue** = major highways, **green** = minor highways, **yellow** = primary streets & county highways, **greys** = standard streets, ramps, parking lots.
- Browser *Live Map* (per Pocket-lint): blue major, green minor, yellow main streets, **white** private streets, **gray** ramps.
- Default driving view = **traffic ladder** (not road class): dark yellow/orange = light–medium, red = slowed/stopped, dark red = bumper-to-bumper.
- **Exact official hexes are not published** — colors live in Waze's WebGL renderer chunk (not statically extractable; bundle v2.374 checked). Baseline hex palette below is an **approximation to tune against screenshots**.

**Baseline palette (approx — for `waze-rs/src/style.rs`):**

| roadType | Hex | Width | Style |
|---|---|---|---|
| 3 Freeway | `#6C4EA1` (purple) | 8 px | casing darker |
| 6 Major Highway | `#3F6FB5` (blue) | 7 px | |
| 7 Minor Highway | `#3D9B6B` (green) | 6 px | |
| 2 Primary Street | `#E8B733` (yellow) | 5 px | |
| 1 Street | `#D9D5CF` (light grey) | 3 px | |
| 4 Ramp | `#9A968F` (grey) | 3 px | |
| 17 Private Road | `#EFEDE9` (white) | 2 px | |
| 20 Parking Lot Road | `#B5B1AA` | 2 px | |
| 22 Alley | `#C9C4BD` | 2 px | |
| 8 Off-road | `#B49B78` | 2 px | dashed |
| 5/9/10/16 Walking/Walkway/Boardwalk/Stairway | `#8FA98F` | 2 px | dashed |
| 15 Ferry | `#5B9BD5` | 3 px | dashed |
| 18 Railroad | `#6E6E6E` | 2 px | dashed |
| 19 Runway/Taxiway | `#5E5E5E` | 6 px | |

Traffic ladder (approx): free `#34B34B` → dark yellow `#F2C037` → orange `#F2984A` → red `#E4443C` → dark red `#7E1E1E`.

**OSM highway → Waze roadType mapping** (to style OSM data the Waze way): motorway→3 · trunk→6 · primary→7 · secondary/tertiary→2 · residential/unclassified/living_street→1 · service(parking)→20 · service(private)/track→17 · footway/steps/pedestrian→5/9/16 · railway→18 · ferry→15.

---

### 3.12 `napa-rs\` — Tanzania NAPA address/postcode client + full-country dumper

Status: **on disk, live-verified 2026-10-20.** Rust crate (ureq + serde + ratatui), at workspace root. Client for **NaPA** (National Address Postcode Authority, `napa.mawasiliano.go.tz`) — the official Tanzanian postcode and address-code authority.

**Level chain (numeric `level.id`):** `Country(1) → Zone(2) → Region(3) → District(4) → Council(5) → Ward(6) → Street/Mtaa(7) → Road/Barabara(8) → Address/Anwani(9)`

- the **5-digit POSTCODE** lives on the **Ward** (level 6) — e.g. `12102`
- the **ADDRESS CODE** lives on the **Address** (level 9) — e.g. `12102-01-030-0001`

**Endpoints (verified live 2026-10-20 — HTTP 200 with only the public `X-NAPA-API-KEY` header, no login):**
```
GET  https://napa.mawasiliano.go.tz/frontend_api/api/pub/regions
GET  …/api/pub/districts/{region_id}
GET  …/api/pub/skip_councils/{district_id}      ← wards (Kata) + postcode
GET  …/api/pub/wards/{ward_id}                  ← mtaa
POST …/api/pub/drill_locations {"location_id":…,"skip":n}   ← roads (Barabara)
GET  …/api/pub/skip_addresses/{road_id}         ← houses (Anwani) + address code
```
Session-gated editor API (only for writes): `GET …/api/location_roads/{street_id}`, `POST …/api/address_by_road {"road_id":…}`.

**Key finding:** the whole tree **including the address code** is public — the earlier assumption that the road/anwani levels needed a logged-in session was wrong; `drill_locations` (public) serves roads and `skip_addresses` (public) serves the address codes.

**Layout:**
```
napa-rs\
├── Cargo.toml          crate "napa-rs" — ureq + serde + ratatui
├── README.md
├── src\
│   ├── lib.rs, client.rs      public API client (retry + rate limit)
│   ├── model.rs               NapaItem / Road / Address / level enum
│   ├── error.rs
│   └── bin\ napa_tui.rs        ratatui picker: Region→…→Address, shows POSTCODE + ADDRESS CODE
│       napa_dump.rs           full-country crawler → JSONL/CSV
├── examples\ postcode.rs      end-to-end smoke walk
│            validate.rs       dump integrity + NAPA-gap report
└── tests\ live.rs             live API tests (ignored by default)
```

**Full Tanzania crawl (2026-10-20):** 31 regions · 156 districts · 4,081 wards · 18,628 mtaa · 441,522 roads · ~13 M addresses. Dump verified: referential integrity clean; 2 wards (`MARANGW`, `DOMINIKI`) 500 on NAPA's own endpoint because their parent council has a null postcode (both genuinely empty).

---

### 3.13 `faras-rs\` — Faras ride-hailing API client (Tanzania)

Status: **on disk, offline-verified 2026-10-22** (built from the QUANT EXPORT capture of `0faras.com`, 2026-10-16). Rust crate (ureq + serde + thiserror), at workspace root. Client for **Faras** (`faras.com`) — the East-African ride-hailing app (Boda / Bajaj / Faras / Faras XL).

**Coverage: 5 countries / 14 cities** (per `faras.com`, verified 2026-10-22) — Kenya (Nairobi, Mombasa, Nakuru, Eldoret), Tanzania (Dar es Salaam, Arusha, Dodoma, Mwanza), Uganda (Kampala, Mbarara), Ethiopia (Addis Ababa), Sudan (Khartoum, Wad Madani, Port Sudan). The API is country-agnostic (`country` + `city` + `city_id` in the body); the capture is Dar es Salaam only (`city_id 62d3c16fd39b259429b67607`).

**API shape:** JSON over `https://tma.faras.com`, images on `https://images.faras.com/ride/…` (CloudFront + S3). **No cookie and no `Authorization` header** — a session is a **token + user id** pair that travels in the JSON body of every authenticated call.

**Endpoints (all 14 captured ones implemented):**
```
POST /userslogin                      ← token + user_id (the OTP goes into `number`)
POST /verification                    ← send an OTP
POST /check_user_otp
POST /typelist_selectedcountrycity    ← city rules, enabled services, service types + price rules
POST /calculate_trip_fares            ← one quote per service type + the VALHALLA route
POST /get_nearby_providers            ← drivers around a point
POST /get_payment_method              ← options + wallet balance
POST /get_recent_locations
POST /usergettripstatus               ← error_code "453" = no active trip
POST /userhistory
POST /getuserpromotions
POST /getsettingdetailuser            ← server-side feature flags
POST /get_delivery_types              ← public
GET  /get_all_gif_ads                 ← public
GET  images.faras.com/ride/…          ← service images, map pins, profile pictures
```

**Key finding — the fare formula is reproducible.** All four quotes of the capture (Sinza → Mlimani City, 1.64 km / 4 min) are reproduced to the shilling by
`max(base + per_km·km + per_min·min, min_fare)` — Boda 1500, Faras 4000, Faras XL 6000, Bajaj 3000 TSh. `tax_fee: 2` is **not** part of `total`.

**Layout:**
```
faras-rs\
├── Cargo.toml          crate "faras-rs" — ureq + serde + thiserror
├── README.md
├── src\
│   ├── lib.rs, client.rs      FarasClient — every endpoint, retry + rate limit (250 ms)
│   ├── model.rs               typed request/response models (unknown fields kept in `extra`)
│   ├── fare.rs                the local fare formula
│   ├── session.rs             credentials from the env / ~/.faras-rs/session.json (0600)
│   ├── error.rs
│   └── bin\ faras.rs           CLI: login, services, fares, nearby, payment, history,
│                               trip-status, promotions, settings, gifs, delivery-types, raw
├── examples\ fares.rs          live quote walk
│            offline.rs         pretty-print the captured answers (no network)
└── tests\ parse.rs             14 offline tests over the captured answers
         live.rs               live API tests (ignored by default)
         fixtures\             captured answers, personal data replaced by placeholders
```

**Dar es Salaam price rules (captured 2026-10-16):** Boda 0 + 400/km + 70/min, min 1500 · Faras 1100 + 1100/km + 100/min, min 4000 · Faras XL 1000 + 1300/km + 100/min, min 6000 · Bajaj 500 + 700/km + 80/min, min 3000 (all TSh; waiting 30–120/min after 5 min). Toll: Nyerere Bridge 300 (Boda) / 600 (Bajaj) / 1500 (Faras, XL).

**Live check 2026-10-22:** all 8 service/map-pin image paths + the 3 captured image URLs → **200 OK** (7–123 kB, served as `image/jpeg` despite the `.png` name) · `GET /get_all_gif_ads` → 200 · `POST /get_delivery_types` → 200 · **the captured session token is expired** (`error_code 451`, same answer as a garbage token) → the authenticated endpoints need a fresh login. Two bugs found and fixed by this check: `/get_all_gif_ads` is **GET-only** (the client used to POST → 500), and Faras' error text is in `error_description`, not `message`. `tests/wire.rs` now pins the method/path/body of every call.

---

## 4. Full project registry (every manifest)

| # | Path | Kind | Name | What it is |
|---|---|---|---|---|
| 1 | `BoltRust\Cargo.toml` | Rust bin | `bolt_rust` | Bolt ride tracker backend (Rocket+gRPC) — ⚠ src missing |
| 2 | `BoltRust\bolt-tracker-frontend\package.json` | Node | `bolt-tracker-frontend` | React+Leaflet tracker UI |
| 3 | `fleet\bolt\Cargo.toml` | Rust lib | `bolt` | Bolt API client (outer copy) |
| 4 | `fleet\bolt\bolt\Cargo.toml` | Rust lib | `bolt` | Bolt API client (real one; AGPL-3.0) |
| 5 | `fleet\fleet-lib\Cargo.toml` | Rust lib | `fleet-lib` | Façade: Bolt+Marine+Flight |
| 6 | `fleet\flightradar24-rust\Cargo.toml` | Rust lib | `flightradar24-rust` | FR24 protobuf client |
| 7 | `fleet\marineradar\Cargo.toml` | Rust lib | `marineradar` | AIS vessel marker geometry (MIT) |
| 8 | `fleet\marinetraffic\Cargo.toml` | Rust lib | `marinetraffic` | MarineTraffic client |
| 9 | `fleet\sgrtz-rs\Cargo.toml` | Rust lib | `sgrtz-rs` | Tanzania SGR ticketing client |
| 10 | `grass-rendering\Cargo.toml` | Rust bin | `grass-rendering` | wgpu grass demo (fork) |
| 11 | `mapbox-3d-builder\Cargo.toml` | Rust bin | `mapbox_3d_buildings` | MVT → 3D buildings |
| 12 | `mapillary-rs\Cargo.toml` | Rust lib | `mapillary-rs` | Mapillary API v4 client |
| 13 | `Mapkit\mapkit\Cargo.toml` | Rust lib+bin | `mapkit` 0.8.0 | Egregoria map data kit + Rocket tile server |
| 14 | `Mapkit\mapkit-web\package.json` | Node | `mapkit-web` 0.8.1 | Vite+Leaflet zone picker |
| 15 | `mapstudio-rs\Cargo.toml` | Rust workspace | — | MapMap Studio root |
| 16 | `mapstudio-rs\crates\mapkit\Cargo.toml` | Rust lib | `mapkit` (MapMap kit) | Roads/bridges/railways/parcels kit |
| 17 | `mapstudio-rs\crates\mapstudio\Cargo.toml` | Rust bin | `mapstudio` | The studio editor |
| 18 | `mapstudio-rs\crates\mapstudio-demo\Cargo.toml` | Rust bin | `mapstudio-demo` | Headless renderer |
| 19 | `mvt-rs\Cargo.toml` | Rust bin+workspace | `mvt-server` 0.19.1 | MVT vector tile server (hub) |
| 20 | `mvt-rs\package.json` | Node (tooling) | — | Tailwind build only — not a system |
| 21 | `mvt-rs\crates\applewallet\Cargo.toml` | Rust lib | `applewallet` | Apple Wallet .pkpass service |
| 22 | `mvt-rs\crates\fleet\bolt\Cargo.toml` | Rust lib | `bolt` | ⧉ vendored copy |
| 23 | `mvt-rs\crates\fleet\fleet-lib\Cargo.toml` | Rust lib | `fleet-lib` | ⧉ vendored copy |
| 24 | `mvt-rs\crates\fleet\flightradar24-rust\Cargo.toml` | Rust lib | `flightradar24-rust` | ⧉ vendored copy |
| 25 | `mvt-rs\crates\fleet\marinetraffic\Cargo.toml` | Rust lib | `marinetraffic` | ⧉ vendored copy |
| 26 | `mvt-rs\crates\fleet\sgr\Cargo.toml` | Rust lib+bin | `sgr` | SGR schedules/seatmaps (excluded from workspace) |
| 27 | `mvt-rs\crates\mapbox-3d-builder\Cargo.toml` | Rust lib | `mapbox_3d_buildings` | ⧉ vendored copy |
| 28 | `mvt-rs\crates\tauri-viewer\src-tauri\Cargo.toml` | Rust bin | `mvt-rs-viewer` | Desktop viewer shell (Tauri) |
| 29 | `mvt-rs\crates\tauri-viewer\package.json` | Node | `mvt-rs-viewer` | MapLibre+three.js viewer UI |
| 30 | `mvt-rs\crates\tz-extract\Cargo.toml` | Rust bin | `tz-extract` | Tanzania OSM extractor |
| 31 | `osm-carto-preview\Cargo.toml` | Rust bin | `osm-carto-preview` | OSM carto preview renderer |
| 32 | `SGR2026\SGR-BOT-2025\package.json` | Node | `hello_world` | WhatsApp+Lex Lambda chatbot |
| 33 | `SGR2026\SGR-seat-layout-2025\package.json` | Node | `seat-layout` | Train seat layout generator |
| 34 | `napa-rs\Cargo.toml` | Rust lib+2bins | `napa-rs` | Tanzania NAPA postcode/address-code client + TUI + full-country dumper (§3.12) |
| 35 | `waze-rs\Cargo.toml` | Rust lib | `waze-rs` | Waze per-tile road features client (§3.11) |
| 36 | `faras-rs\Cargo.toml` | Rust lib+bin | `faras-rs` | Faras ride-hailing API client (Tanzania) — fares, drivers, trips (§3.13) |

Manifest-less code systems (Python, tracked via `requirements.txt` / files):
`SGR2026\SGR` (FastAPI middleware), `SGR2026\sgr-ticketing-middleware-2025` (FastAPI+Qt+WhatsApp), plus vendored upstream `osm-carto-preview\openstreetmap-carto` (style repo). **Planned (not on disk):** `waze-rs\` — Waze per-tile road fetcher + style module (§3.11).

---

## 5. Duplicates & name collisions (important for later work)

| Name | Copies | Where | Note |
|---|---|---|---|
| `bolt` | 3 | `fleet\bolt` (outer), `fleet\bolt\bolt` (real), `mvt-rs\crates\fleet\bolt` | outer folder is a wrapper duplicate; mvt-rs copy is vendored |
| `mapkit` | 2 **different** crates | `Mapkit\mapkit` (Egregoria kit+server, v0.8.0) vs `mapstudio-rs\crates\mapkit` (MapMap area kit) | Same name, different code — don't confuse them |
| `fleet-lib` | 2 | `fleet\fleet-lib`, `mvt-rs\crates\fleet\fleet-lib` | vendored copy |
| `flightradar24-rust` | 2 | `fleet\…`, `mvt-rs\crates\fleet\…` | vendored copy |
| `marinetraffic` | 2 | `fleet\…`, `mvt-rs\crates\fleet\…` | vendored copy |
| `mapbox_3d_buildings` | 2 | `mapbox-3d-builder\`, `mvt-rs\crates\mapbox-3d-builder` | vendored copy |
| SGR family | 4+ | `fleet\sgrtz-rs`, `mvt-rs\crates\fleet\sgr`, `SGR2026\SGR`, `SGR2026\sgr-ticketing-middleware-2025`, `SGR2026\SGR-BOT-2025`, `SGR2026\SGR-seat-layout-2025` | Rust clients vs Python/Node apps |
| `sgr-ticketing-middleware` | 2 | `SGR2026\SGR` (original) and `sgr-ticketing-middleware-2025` (newer superset) | 2025 version adds Qt UI + WhatsApp bot |

**Drift risk:** the vendored copies inside `mvt-rs` will silently diverge from the originals in `fleet\` and `mapbox-3d-builder\`. Decide a single source of truth (e.g. git submodules or path dependencies) before editing either side.

---

## 6. Gaps & warnings found

1. **`BoltRust\src\` is missing** — `Cargo.toml` declares `src/main.rs` and `src/grpc_client.rs`; the folder does not exist → the crate cannot build. Only `test_curl.rs` (root) and the frontend remain.
2. **`SGR2026\sgr-coach-api\` is empty** — no files at all.
3. **`mvt-rs\crates\fleet\sgr` is excluded** from the mvt-rs workspace (`exclude = ["crates/fleet/sgr"]`) — it builds standalone.
4. **`fleet\` has no git repo** (plain folder) and `mvt-rs`'s vendored `fleet` copies are the only version-controlled ones.
5. `BoltRust\REASME.md` is a typo of README and its run instructions (`pickup_service`/`pickup_client` bins) don't match current Cargo bins (`bolt_rust`, `grpc_client`).
6. Runtime artifacts committed in trees: `*.log`, `taxi.db`, `mvtrs.db`, `admin/buildings/roads.sqlite`, `panic.log`, `server*.log`, `tilecache\`, `node_modules`, `bundle.safetensors`.
7. `mvt-rs\crates\tauri-viewer` contains a `Cargo.toml.disabled` — viewer workspace membership handled via `src-tauri`.
8. Secrets-adjacent files present: `.env` in `BoltRust`, `SGR-BOT-2025`, `sgr-ticketing-middleware-2025`; tokens in `mapillary-rs\config.yaml`. Keep out of any future push.

**Live health sweep 2026-10-22 (read-only requests, no logins):**

| provider | status |
|---|---|
| Faras images (8 paths + 3 captured URLs) | ✅ 200, real bytes |
| Faras `GET /get_all_gif_ads`, `POST /get_delivery_types` | ✅ 200 |
| Faras authenticated endpoints | ⚠️ captured token **expired** (`error_code 451`) — needs a fresh login |
| NAPA `pub/regions` | ✅ 200, **31 regions** |
| Waze Features | ✅ 200 with a **flat** `roadTypes` list; the `1-10,15-20,22` range syntax is now **406** |
| Mapillary v4 | ❌ **all 4 tokens dead** (`Invalid OAuth 2.0 Access Token`, code 190) — the crate builds but cannot fetch |
| MarineTraffic tile json | ⚠️ 403 Cloudflare challenge from a plain request (needs the browser-ish headers the client sets) |
| FlightRadar24 `airport.json` | ⚠️ 403 Cloudflare challenge (the data feed needs credentials) |
| Bolt `rides/order/getActive` | ✅ 200 (validates the body — the route is alive) |
| OSM / CARTO / ESRI / OpenTopoMap / OpenSeaMap / AWS Terrarium tiles | ✅ 200 |
| Mapbox vector tile (v4, token from `mapbox-3d-builder`) | ✅ 200 |
| TRC SGR `Public/GetTripAssignedStations` | ✅ 200 with data |

**Fixed during the sweep (2026-10-22):**

* `waze-rs` did not compile (`FeaturesResponse` missing `Serialize` → the `waze-fetch` bin was dead); `waze-rs` typed `Segment.geometry` as an array although WME sends a GeoJSON **object**, so every tile that contained roads failed to parse; `waze-rs`'s `tile_bbox()` clamped the *southern edge* away, so z0 and the bottom tile row had a wrong bbox (2 unit tests were failing); `faras-rs` posted to the GET-only `/get_all_gif_ads`.
* `mapillary-rs` inherited `image`/`ureq` from a workspace root (`mvt-rs`) that is **not in this snapshot** → the crate could not be built at all; pinned to explicit versions.
* `fleet/bolt/bolt` is nested inside the `fleet/bolt` package manifest → cargo aborted with *"failed searching for potential workspace"*; added a `[workspace]` table. It also needed chrono's `clock` feature for `Utc::now()`.
* `osm-carto-preview` was written against older vello/wgpu/clap than the committed `Cargo.lock` pins (wgpu 30, clap 4.6): ported `InstanceDescriptor::default()` → `new_without_display_handle()`, `get_mapped_range()` now returns a `Result`, the clap `GpuMode` type mismatch, and an `Arc`/`Vec` mismatch + a moved value in the renderer.

**Build status after the sweep:** all 14 Rust crates in the snapshot compile (`cargo check --all-targets`).

**Still open (need credentials, not code):** the four Mapillary tokens are revoked, the captured Faras session token is expired, and MarineTraffic / FlightRadar24 answer Cloudflare challenges to anonymous requests (their own clients set browser-ish headers / use the credentialed feed).

---

## 7. "Where is X?" quick index

| Looking for… | Go to |
|---|---|
| **Bolt taxi** | `BoltRust\` (app) · `fleet\bolt\bolt` (client crate) · `mvt-rs\crates\fleet\bolt` (vendored) · `BoltRust\bolt-tracker-frontend` (map UI) |
| **Mapillary** | `mapillary-rs\` (API v4 client) |
| **SGR railway** | `SGR2026\` (Python/Node apps) · `fleet\sgrtz-rs` (Rust client) · `mvt-rs\crates\fleet\sgr` (Rust schedules+seatmaps) |
| **Ships / AIS** | `fleet\marinetraffic` (client) · `fleet\marineradar` (markers) · `mvt-rs\plugins\marine.lua` (tile layer) |
| **Flights** | `fleet\flightradar24-rust` · `mvt-rs\crates\fleet\flightradar24-rust` |
| **Unified fleet façade** | `fleet\fleet-lib` (`mvt-rs` service: `src\services\fleet.rs`) |
| **Vector tile serving** | `mvt-rs\` (PostGIS MVT server) · `Mapkit\mapkit` (XYZ tile streaming) |
| **3D buildings** | `mapbox-3d-builder\` · `mvt-rs\crates\mapbox-3d-builder` · viewer: `mvt-rs\crates\tauri-viewer` |
| **Map drawing / editing** | `mapstudio-rs\` (studio + kit + demo) |
| **OSM carto styling** | `osm-carto-preview\` (+ vendored `openstreetmap-carto`) |
| **Apple Wallet passes** | `mvt-rs\crates\applewallet` |
| **Waze roads per tile / Waze styling** | `waze-rs\` (endpoint + roadType enum in §3.11) |
| **Tanzania postcodes / address codes** | `napa-rs\` (NAPA client + TUI + full-country dump — §3.12) |
| **Faras ride-hailing (Boda/Bajaj/car fares, drivers)** | `faras-rs\` (Faras API client + CLI + local fare model — §3.13) |
| **Tanzania data extraction** | `mvt-rs\crates\tz-extract` · `mvt-rs\tz-railways.geojson` · `mvt-rs\data\` |
| **GPU experiments** | `grass-rendering\` |

---

## 8. Map & data provider registry (verified endpoints)

Counted by grepping actual endpoints/hosts in code and configs — 2026-10-22. **15 providers**: 14 wired in code + **NAPA** (verified live 2026-10-20; consumer `napa-rs`, §3.12). No Google Maps **in this workspace's own code** — but the Faras app itself is Google-backed: `/getsettingdetailuser` hands out `ios_user_app_google_key` + `maps_use_from` / `autocomplete_map_from`, so Faras' address autocomplete is a Google call, not a Faras endpoint.

### 8.1 Basemap / tile providers — 7

| # | Provider | Endpoint | Used in |
|---|---|---|---|
| 1 | **Mapbox** | `api.mapbox.com` — `v4/mapbox.mapbox-streets-v8` (vector), `styles/v1/mapbox/streets-v12` (raster), `v4/mapbox.satellite`, `v4/mapbox.terrain-rgb` (DEM) | `Mapkit\mapkit\src` (tiles/terrain/style), `mapstudio-rs\crates\mapkit\src\tiles.rs`, `mapbox-3d-builder\src\mapbox.rs`, `mvt-rs` (`mapbox` service + `rebuild_mapbox_tables.sql`) |
| 2 | **OpenStreetMap** | `tile.openstreetmap.org/{z}/{x}/{y}.png` + OSM data extracts | all renderers; vendored `openstreetmap-carto` style; `tz-extract` data source |
| 3 | **Esri / ArcGIS** | `server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{z}/{y}/{x}` | `mvt-rs\config.yaml` `raster_providers.esri_satellite`, `Mapkit\mapkit\src\style.rs` / `server\tiles.rs` |
| 4 | **CARTO** | `basemaps.cartocdn.com/light_all` and `/dark_all` | `mvt-rs\config.yaml` `raster_providers.carto_light` / `carto_dark` |
| 5 | **OpenTopoMap** | `tile.opentopomap.org/{z}/{x}/{y}.png` | `mvt-rs\config.yaml` `raster_providers.opentopomap` |
| 6 | **OpenSeaMap** | `tiles.openseamap.org/seamark/{z}/{x}/{y}.png` | `mvt-rs\config.yaml` `raster_providers.openseamap` (marine seamarks overlay) |
| 7 | **AWS Terrain Tiles (Terrarium)** | `s3.amazonaws.com/elevation-tiles-prod/terrarium/{z}/{x}/{y}.png` | `Mapkit\mapkit\src` (DEM source) |

### 8.2 Imagery — 1

| # | Provider | Endpoint | Used in |
|---|---|---|---|
| 8 | **Mapillary** | Mapillary API v4 (Graph + tiles, client token `MLY\|…`) | `mapillary-rs\` (dedicated client crate, `config.yaml`) |

### 8.3 Live transport & road data providers — 6

| # | Provider | Endpoint | Used in |
|---|---|---|---|
| 9 | **Bolt** | `user.live.boltsvc.net` (rides/order/getActive, `country=tz`) | `BoltRust\` (`test_curl.rs`, src missing), `fleet\bolt\bolt\src\client.rs` |
| 10 | **MarineTraffic** | `get_info_window_json` (proto: `info_window.proto`, `tile_mob.proto`) | `fleet\marinetraffic`, `mvt-rs\crates\fleet\marinetraffic`, mvt-rs `marine.lua` |
| 11 | **FlightRadar24** | FR24 protobuf feed (12 `.proto` services) | `fleet\flightradar24-rust`, `mvt-rs\crates\fleet\flightradar24-rust` |
| 12 | **TRC / Tanzania Railway** | `sgrticket-api.trc.co.tz/TICIDIS/api/v1` (e.g. `Public/SearchTrip`) | `fleet\sgrtz-rs\src\client.rs`, `mvt-rs\crates\fleet\sgr\src\api.rs`, `SGR2026\*\sgrapi` |
| 13 | **Waze (WME internal API)** | `www.waze.com/row-Descartes/app/Features?bbox=…&roadTypes=1,2,3,…` — read-only, anonymous (verified HTTP 200, no token). NB: the range syntax `roadTypes=1-10,15-20,22` is **rejected with 406** — the API wants a flat list | `waze-rs` (§3.11) |
| 14 | **Faras** (Tanzania ride-hailing) | `tma.faras.com` — `userslogin`, `verification`, `check_user_otp`, `typelist_selectedcountrycity`, `calculate_trip_fares`, `get_nearby_providers`, `get_payment_method`, `get_recent_locations`, `usergettripstatus`, `userhistory`, `getuserpromotions`, `getsettingdetailuser`, `get_delivery_types`, `get_all_gif_ads`; session = token + user id in the JSON body; images on `images.faras.com/ride/…` | `faras-rs\` (dedicated client crate, §3.13) |

### 8.4 Government / address-authority providers — 1

| # | Provider | Endpoint | Used in |
|---|---|---|---|
| 15 | **NAPA** (National Address Postcode Authority, Tanzania) | `napa.mawasiliano.go.tz/frontend_api/api/pub/*` — regions, districts, `skip_councils` (wards+postcode), `wards` (mtaa), `drill_locations` (roads), `skip_addresses` (address codes); public `X-NAPA-API-KEY` header, no login | `napa-rs\` (dedicated client crate, §3.12) |

### 8.5 Notes

- **MapTiler** — referenced only in `mvt-rs\TUTORIAL.md` as a config example; **not wired** in any code (docs-only → not counted).
- mvt-rs `raster_providers` is user-configurable (`custom_raster_providers` migration + `src\services\custom_raster.rs`), so new raster providers can be added at runtime without code changes.
- Sarufi, AWS Lex (chatbots), PostgreSQL/PostGIS (storage), MapLibre/Leaflet/three.js (client libs) are platforms/tools, **not** map data providers — not counted.
- mvt-rs admin UI also ships `public_airports.lua` / `public_mapbox_roads.lua` example layers that pull from Mapbox; airport data also cached as `data\airports.geojson`.
