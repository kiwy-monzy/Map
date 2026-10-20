# fleet-lib

One unified `FleetVehicle` type and one `FleetRadar` entry point over three live
feeds:

| Domain   | Source            | Service          | Auth      |
|----------|-------------------|------------------|-----------|
| flights  | FlightRadar24     | `FlightService`  | keyless   |
| vessels  | MarineTraffic     | `MarineService`  | keyless   |
| Bolt     | Bolt user API     | `BoltService`    | **login** |

## Fetch everything, fast

`FleetRadar::fetch_all` runs marine + flight **concurrently** and adds Bolt
vehicles once logged in. Flights are uncapped for a viewport (limit 1500), so
you see all of them.

```rust
let radar = fleet_lib::FleetRadar::new();
let snap = radar.fetch_all(-6.83, 39.30, 11).await;   // Dar es Salaam, zoom 11
println!("{} flights, {} ships, {} taxis", snap.flights.len(), snap.ships.len(), snap.taxis.len());
for v in snap.iter() { /* render v */ }
```

`FleetSnapshot` groups results by domain (`flights`, `ships`, `taxis`) and
`iter()` walks all of them. Per-feed errors log and yield an empty list rather
than failing the whole call.

Tune the flight cap with `FlightService::with_limit(n)`.

## The unified vehicle

Every feed maps to `FleetVehicle`. `category` says the domain (`"flight"`, an
AIS class like `"tanker"`/`"cargo"`, or `"bolt"`); the rest is filled where the
source provides it — position, `heading_deg`/`course_deg`, `speed_kn`,
`length_m`/`width_m`, `ship_type`, `color`, and `icon`/`icon_url`.

## Drawing markers

Turn a `FleetVehicle` into a directional map marker (arrow / true-scale hull,
coloured by type) with the [`marineradar`](../marineradar) crate:

```rust
let vessel = marineradar::Vessel { /* from a FleetVehicle */ ..Default::default() };
let shape = vessel.arrow_lonlat(pixels * meters_per_pixel);   // or hull_lonlat()
```

The AIS vessel symbol and the fields that drive it:

![AIS vessel symbol](docs/vessel-symbol.svg)

## Bolt

`BoltService` handles phone-OTP login (`start_verification` → `confirm_verification`,
channels: `sms` / `whatsapp` / `phone`), then `fetch_vehicles`. It keeps an icon
registry and exposes each vehicle's icon as a base64 `data:` URI in
`FleetVehicle::icon_url`. Use `BoltService::with_data_dir` to persist the
session + icons across restarts.

## License

MIT OR Apache-2.0.
