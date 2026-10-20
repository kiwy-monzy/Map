# marineradar

Renderer-agnostic **vessel marker geometry and styling** for AIS / marine-radar
style map displays. It turns a ship's live AIS attributes into the shapes and
colours that navigation displays (ECDIS, MarineTraffic) use, and leaves the
drawing to you (galileo, egui, canvas, SVG, …).

## Why

On a nav chart a ship is **not a dot** — it's a *directional* symbol whose
representation changes with zoom and motion:

| Situation                     | Shape                              | API                     |
|-------------------------------|------------------------------------|-------------------------|
| Under way, small on screen    | fixed-size directional **arrow**   | [`Vessel::arrow_unit`]  |
| Under way, large on screen    | true-scale **hull pentagon**       | [`Vessel::hull_lonlat`] |
| Stopped / at anchor           | **circle** (dot)                   | draw a dot              |

Choose per-vessel with [`Vessel::marker_mode(meters_per_pixel)`].

## The `Vessel` input ↔ AIS / `ShipMarker`

`Vessel` is the input to every calculation. It maps 1:1 onto MarineTraffic's
`ShipMarker` (see `crates/fleet/marinetraffic`), and with the `marinetraffic`
feature you can build it directly:

```rust
let vessel = marineradar::Vessel::from(&ship_marker);
```

| `Vessel` field | AIS meaning                                   | Drives                          |
|----------------|-----------------------------------------------|---------------------------------|
| `lat`, `lon`   | reported position                              | marker placement                |
| `heading_deg`  | true heading (CW from north)                   | hull / arrow rotation           |
| `course_deg`   | course over ground                             | orientation fallback + COG line |
| `speed_kn`     | speed over ground                              | moving vs. anchored (dot)       |
| `length_m`     | overall length (AIS `A + B`)                   | hull length, arrow scale, mode  |
| `width_m`      | beam (AIS `C + D`)                             | hull beam                       |
| `ship_type`    | AIS / MarineTraffic SHIPTYPE                    | colour + category               |
| `l_fore`       | bow → antenna reference distance (AIS `A`)     | precise hull placement          |
| `w_left`       | port → antenna reference distance (AIS `C`)    | precise hull placement          |

If `l_fore`/`w_left` are absent the hull is centred on the reported position;
if present it is positioned about the AIS antenna reference point exactly as the
transmitting ship intends.

## Coordinate conventions

- **Ship frame**: `x` = starboard (right), `y` = forward (bow), in **metres**.
- **Heading / course**: degrees **clockwise from north** (0 = N, 90 = E).
- **Geographic output**: `[lon, lat]` (GeoJSON order).

## Usage

```rust
use marineradar::{Vessel, MarkerMode};

let v = Vessel {
    lat: -6.83, lon: 39.30,
    heading_deg: Some(45.0),
    speed_kn: Some(12.0),
    length_m: Some(180.0),
    width_m: Some(28.0),
    ship_type: 8,               // tanker
    ..Vessel::default()
};

match v.marker_mode(map_meters_per_pixel) {
    MarkerMode::Dot   => draw_circle(v.lat, v.lon, v.color()),
    MarkerMode::Arrow => draw_polygon(place_arrow(&v)),   // v.arrow_unit(), scaled + rotated
    MarkerMode::Hull  => draw_polygon(v.hull_lonlat()),   // true-scale [lon, lat] pentagon
}
```

- `v.color()` / `v.category()` — display colour + AIS category.
- `v.hull_lonlat()` — 5 `[lon, lat]` points, rotated to heading, ready for a
  polygon layer.
- `v.arrow_unit()` — a unit arrow (bow at `+y`); scale to pixels and rotate by
  `v.orientation_deg()` for the zoomed-out marker.

## Colour legend

`cargo` green · `tanker` red · `passenger` blue · `highspeed` yellow ·
`tug`/`pilot` teal-blue · `fishing` orange · `sailing`/`pleasure` purple ·
`military`/`law` navy · `other` slate. Full mapping in
[`ais_color`](src/lib.rs).

## Features

- `serde` — derive `Serialize`/`Deserialize` on `Vessel`.
- `marinetraffic` — `From<&marinetraffic::ShipMarker> for Vessel`.

## License

MIT OR Apache-2.0.
