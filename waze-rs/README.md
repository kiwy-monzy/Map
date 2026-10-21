# waze-rs

Fetch **Waze road features per XYZ tile** and style them the **Waze way**
(read-only client for the WME "Descartes" Features API).

- Per-tile fetch: `features_tile(z, x, y, road_types, margin)` — tile → bbox via
  Web-Mercator, anonymous read verified (HTTP 200, no token), self rate-limited.
- Style module: Waze `roadType` → name/color/width/dash (documented palette,
  approximate hexes — see SYSTEM-MAP.md §3.11), OSM `highway=*` → roadType map.
- Disk cache per tile (`.waze-cache/`, 24 h TTL).

## CLI

```sh
cargo run --release --bin waze-fetch -- 15 19951 17002 --margin 0.002
# → per-type counts, km, colors, named streets
# flags: --out file.json (save raw), --fresh (skip cache)
```

## Library

```rust
use waze_rs::{WazeClient, ROAD_TYPES_ALL};

let c = WazeClient::new();                     // row-Descartes
let feats = c.features_tile(15, 19951, 17002, ROAD_TYPES_ALL, 0.002)?;
for s in feats.segments() {
    let st = waze_rs::road_style(s.road_type.unwrap_or(0) as u16);
    println!("{} {} {:?} len={:?}m", st.color, st.name,
        feats.street_name(s.primary_street_id.unwrap_or(0)), s.length);
}
```

## Etiquette / limits

Writes need a logged-in WME session and are **not implemented** (Waze ToS).
Small read bursts behave like panning the editor; keep the default 1 req/s
pacing and cache tiles.
