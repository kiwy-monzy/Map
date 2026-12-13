# map-api — the unified Laravel backend of kiwy-monzy/Map

**One API with services for ALL map data of the Map workspace** — organised in
explicit categories: catalog metadata, fleet tracking, XYZ tiles (served for
real), NAPA addresses, Faras fares, Waze roads, SGR railway (live TRC proxy),
geo utilities — plus the second API surface (**bolt-auth**) mounted at
`/api/bolt/*`.

```
Laravel 12 (PHP 8.2+)  ·  9 categories  ·  38 endpoints  ·  no database required
```

This app unifies the two backend prototypes of the workspace (the
`map-data-api` gateway and the `bolt-auth-api` login service) into a single
deployable Laravel codebase, while the Rust crates of the repo stay the
engines: `BoltRust/`, `fleet/`, `napa-rs/`, `faras-rs/`, `waze-rs/`,
`SGR2026/`, `Mapkit/`, …

---

## Quick start

```bash
composer install
cp .env.example .env
php artisan key:generate
php artisan serve            # → http://127.0.0.1:8000/api
```

Then:

```bash
curl http://127.0.0.1:8000/api                # API index
curl http://127.0.0.1:8000/api/categories     # every endpoint, by category
php artisan map:verify                        # smoke-check all 38 endpoints
vendor/bin/phpunit                            # 28 tests, 82 assertions
```

---

## The categories

| # | Category | Base path | What it serves |
|---|----------|-----------|----------------|
| 1 | **Catalog & Metadata** | `/api` | index, health, categorized catalog, the 12 workspace systems (§4), the 15 upstream providers (§8) |
| 2 | **Fleet Tracking** | `/api/fleet` | 20 vehicles around Dar es Salaam — Bolt taxis/boda/bajaji, port ships, flights at DAR — with `?kind=` filter, summary, per-provider views |
| 3 | **Map Tiles** | `/api/tiles` | the tile provider registry and a **real XYZ tile proxy** for `osm`, `carto-light`, `carto-dark`, `esri`, `opentopo`, `seamark` |
| 4 | **NAPA Addresses** | `/api/napa` | 31 regions, crawl totals, the 9-level chain, postcode & address-code anatomy |
| 5 | **Faras Fares** | `/api/faras` | the 4 services (Boda, Bajaj, Faras, Faras XL), quotes to the shilling, landmark-to-landmark estimates |
| 6 | **Waze Roads** | `/api/waze` | the WME v2.374 roadType palette (17 types), traffic ladder, OSM mapping, live Features request builder |
| 7 | **SGR Railway** | `/api/sgr` | **LIVE proxy** of the TRC ticketing API (stations, trips, price) + GeoJSON route |
| 8 | **Geo Utilities** | `/api/geo` | 16 captured landmarks, cross-dataset search, haversine distance |
| 9 | **Bolt Auth (2nd API)** | `/api/bolt` | phone verification login → Bearer token, session, active ride, ride history |

`GET /api/categories` returns the machine-readable catalog (the frontend
renders its category tabs and "check" buttons from it).

---

## The second API: bolt-auth (mounted at `/api/bolt`)

Mirrors the BoltRust session flow
(`BoltRust/src/services/{startverify,confirmverify}.rs`,
`fleet/bolt/bolt/src/types.rs` `Session`):

```bash
# 1. start verification (channels: sms | phone | whatsapp)
curl -X POST .../api/bolt/auth/start-verification \
     -H 'Content-Type: application/json' \
     -d '{"phone":"+255700000001","channel":"whatsapp"}'
# → 201 { session_id, demo_mode: { code } }

# 2. confirm the code (000000 always works in demo mode)
curl -X POST .../api/bolt/auth/confirm-verification \
     -d '{"session_id":"sess_...","code":"123456"}'
# → 200 { status:"Active", token, token_type:"Bearer" }

# 3. use the token
curl .../api/bolt/auth/me      -H 'Authorization: Bearer <token>'
curl .../api/bolt/rides/active -H 'Authorization: Bearer <token>'
curl .../api/bolt/rides/history-H 'Authorization: Bearer <token>'
```

Tokens mirror Bolt's Basic auth: `base64("uid_<id>:<device_uuid>:<expiry>")`.
Sessions are stored in the cache repository (file store by default) — **no
database required**.

---

## Live upstreams (checked on every deploy)

| Upstream | Where | Status |
|----------|-------|--------|
| `sgrticket-api.trc.co.tz/TICIDIS/api/v1` (TRC SGR ticketing) | `/api/sgr/stations`, `/trips`, `/price` | **LIVE — proxied**, reported transparently (with grounded sample fallback) |
| `tile.openstreetmap.org`, `basemaps.cartocdn.com`, `server.arcgisonline.com`, `tile.opentopomap.org`, `tiles.openseamap.org` | `/api/tiles/serve/{provider}/{z}/{x}/{y}` | **LIVE — PNG bytes streamed through** |
| `waze.com/row-Descartes/app/Features` | `/api/waze/features` | request builder (read-only, anonymous) |
| `user.live.boltsvc.net` | `/api/bolt/*`, `/api/fleet/bolt` | routes alive; sessions simulated in demo mode |
| `napa.mawasiliano.go.tz` | `/api/napa/*` | totals from the verified 2026-10-20 full-country crawl |
| `tma.faras.com` | `/api/faras/*` | captured Dar es Salaam price rules (2026-10-16) |

MarineTraffic / FlightRadar24 block anonymous access (403 Cloudflare) — the
fleet feed is therefore a deterministic, time-based simulation grounded in
the real pickup coordinates of `BoltRust/test_curl.rs`, honestly labelled
`"simulated": true`. Live credentials plug into the `fleet/` crates and
`FLEET_LIVE=true` flips the switch.

---

## Data grounding

Everything numeric is grounded in the repo — nothing invented:

- **NAPA** — `napa-rs` crawl totals: 31 regions, 156 districts, 4081 wards,
  18 628 mtaa, 441 522 roads, ~13 M addresses (SYSTEM-MAP.md §3.12).
- **Faras** — captured Dar es Salaam rules (SYSTEM-MAP.md §3.13); the default
  quote (1.64 km / 4 min, Sinza → Mlimani) reproduces the capture to the
  shilling: Boda 1500, Bajaj 3000, Faras 4000, Faras XL 6000.
- **Waze** — `waze-rs/src/style.rs` palette, WME bundle v2.374.
- **SGR stations** — `data/sgr_stations.json`: the TRC station ids with
  coordinates geocoded from OSM Nominatim (Dar es Salaam → Dodoma, 12
  stations in line order).
- **Bolt** — ride categories & prices normalised by
  `fleet/bolt/bolt/src/categories.rs`; pickup coordinates from
  `BoltRust/test_curl.rs`.
- **Systems / providers** — SYSTEM-MAP.md §4 and §8.

## Configuration (`.env`)

| Variable | Default | Purpose |
|----------|---------|---------|
| `TRC_BASE_URL` | `https://sgrticket-api.trc.co.tz/TICIDIS/api/v1` | TRC upstream |
| `TRC_TIMEOUT` / `TRC_VERIFY_SSL` | `10` / `false` | TRC TLS chain is incomplete upstream (sgrtz-rs uses verify=False) |
| `TILE_MAX_ZOOM` / `TILE_TIMEOUT` | `19` / `10` | tile proxy limits |
| `FLEET_LIVE` | `false` | flip when the fleet/ crates have live credentials |
| `BOLT_DEMO` / `BOLT_CODE_TTL` / `BOLT_TOKEN_TTL` | `true` / `600` / `3600` | verification sessions |
| `CACHE_STORE` | `file` | bolt sessions + tokens live here |

## Layout

```
app/
  Http/Controllers/        thin controllers per category
    Bolt/                  the second API surface (auth + rides)
  Services/                the logic: catalog, fleet, tiles, napa, faras,
                           waze, sgr (live TRC), geo, Bolt auth sessions
config/map.php             every upstream + limit, one place
data/sgr_stations.json     OSM-geocoded SGR stations (TRC ids)
routes/api.php             all 38 endpoints, mirrored by MapCatalog
routes/console.php         map:verify — walks the whole catalog live
tests/Feature/             28 tests incl. the full bolt login flow
```

## Deployment notes

- Any PHP 8.2+ host: `composer install --no-dev -o`, point the web root at
  `public/`, run `php artisan config:cache route:cache`.
- The original frontend keeps working unchanged: the `:3000` gateway maps
  `/api/map/*` → this app's `/api/*` and `/api/bolt/*` → `/api/bolt/*` — or
  point it straight at map-api, which now serves both prefixes natively.
- CORS is open (`config/cors.php`); the tile responses expose
  `X-Tile-Provider` / `X-Tile-Upstream` headers.
