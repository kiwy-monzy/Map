# sgr-coach-api

A Rust **crate + package** for the Tanzania SGR (TRC TICIDIS) ticketing domain:
**schedules**, **trains**, **coaches** (railway cars), and **coach seat layouts** —
with a clean library API and an HTTP server that ships a nice HTML viewer.

It is the Rust port of the JS `SGR-seat-layout-2025` package, modelling the same
upstream JSON (the `{ code, ok, message, data }` envelope, `trainSetRailwayCars`
coaches, and seats with types `39` regular / `40` luggage / `41` WC /
`42` cancelled / `43` disabled).

## Library (`sgr_coach`)

```rust
let train  = sgr_coach::load_sample_train()?;      // parse a TRC train response
let coach  = &train.train_set_railway_cars[0];     // a railway car / coach
let layout = sgr_coach::CoachLayout::from_car(coach);

println!("{}", layout.render_ascii());              // Unicode seat map
let svg  = layout.render_svg();                     // self-contained SVG
let grid = serde_json::to_string(&layout)?;         // structured grid JSON
```

- `models` — `Envelope<T>`, `Station`, `Train`, `RailwayCar` (coach), `Seat`,
  `SeatType` (with `label()`, `glyph()`, `is_bookable()`).
- `layout` — `CoachLayout::from_car` builds the `row × column` grid; renders to
  ASCII, a schematic SVG, or JSON.
- `seatmap` — a **faithful Rust port of the JS `seatLayout.js`**: `name_seats`
  (sort by row→col, number type-39 seats sequentially) and `render_coach_svg`
  with the *exact* sample geometry (seat 45×40, pad 6, rows→X / columns→Y,
  regular seats rotated −90° with letter + numbered box, cancelled skipped,
  two-column legend) and the **real sample PNGs embedded** as data URIs — so the
  output matches the JS sample pixel-for-pixel, with no Node/canvas.
- `api` — `SgrClient`: the **real TRC API** (`Public/GetTripAssignedStations`,
  `Public/SearchTrip`, `Public/TrainSetBy`) with the same headers the JS used
  (and `accept_invalid_certs`, mirroring the JS `rejectUnauthorized:false`).
- `schedule` — `Schedule` / `ClassOffer` + sample stations & timetable.

## API server (`sgr-coach-api`)

```bash
cargo run            # → http://127.0.0.1:8080
```

| Endpoint | Description |
|---|---|
| `GET /` | Single-page HTML viewer (schedules + clickable coach seat maps) |
| `GET /api/health` | Liveness |
| `GET /api/stations` | **All stations the API supports** — live from TRC, sample fallback |
| `GET /api/search?from=&to=&date=&passengers=&fromName=&toName=` | **Real trips for any station pair on any day** — each trip carries its coaches + empty-seat counts |
| `GET /api/schedules` | Sample departures with class offers (offline demo) |
| `GET /api/train` | Train + per-coach summary |
| `GET /api/coaches/:id/layout` | Seat-layout grid as JSON |
| `GET /api/coaches/:id/svg` | Seat layout as an SVG image (JS-faithful renderer) |
| `GET /api/coaches/:id/ascii` | Seat layout as a Unicode text map |
| `GET /api/live/stations` | **Real TRC** assigned stations (needs `$SGR_BEARER`) |
| `GET /api/live/train/:tripId?from=&to=` | **Real TRC** train + coaches (`TrainSetBy`) |
| `GET /api/live/train/:tripId/coaches/:coachId/svg?from=&to=` | Live coach seat map |

The `/api/*` (non-live) routes serve the bundled `assets/train_sample.json` (a
real captured TRC train, `EXPRESS TRAIN` No. 1011). The `/api/live/*` routes call
the **real** `https://sgrticket-api.trc.co.tz` API; set `SGR_BEARER` for the
authenticated stations endpoint (search + train-set are public).

## Test

```bash
cargo test
```
