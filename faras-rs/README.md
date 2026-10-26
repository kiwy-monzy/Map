# faras-rs

Rust client for the **Faras** ride-hailing API (`faras.com`, East Africa) —
the app that runs **Boda** (motorcycle), **Bajaj** (tricycle), **Faras** and
**Faras XL** (car) trips.

Every endpoint that the mobile app talks to (captured 2026-10-16) is wrapped
in a typed client, plus a CLI and an offline fare model that reproduces the
server's prices exactly.

## Where Faras runs

Faras is **not** Tanzania-only — the platform covers **5 countries / 14
cities** (per `faras.com`, verified 2026-10-22):

| country | cities |
|---|---|
| Kenya | Nairobi, Mombasa, Nakuru, Eldoret |
| Tanzania | Dar es Salaam, Arusha, Dodoma, Mwanza |
| Uganda | Kampala, Mbarara |
| Ethiopia | Addis Ababa |
| Sudan | Khartoum, Wad Madani, Port Sudan |

The API is **country-agnostic**: the city is chosen with `country` + `city` +
`city_id` in the request body, so the same client covers every market. The
capture in this repo is Dar es Salaam only (`city_id 62d3c16fd39b259429b67607`).

## What the API looks like

* API root: `https://tma.faras.com` — plain JSON in, plain JSON out.
* Images: `https://images.faras.com/ride/…` (service images, map pins,
  profile pictures) behind CloudFront + S3.
* **No cookie, no `Authorization` header.** A session is a **token + user id**
  pair that travels in the JSON body of every authenticated call.

| Endpoint | Session | What it gives |
|---|---|---|
| `POST /userslogin` | – | token, user id, rider profile |
| `POST /verification` | – | asks Faras to send an OTP |
| `POST /check_user_otp` | – | validates the OTP |
| `POST /typelist_selectedcountrycity` | yes | city rules, enabled services, service types + price rules |
| `POST /calculate_trip_fares` | yes | one quote per service type + the route |
| `POST /get_nearby_providers` | yes | drivers around a point |
| `POST /get_payment_method` | yes | payment options, wallet balance |
| `POST /get_recent_locations` | yes | recently searched places |
| `POST /usergettripstatus` | yes | status of the running trip (`error_code 453` = none) |
| `POST /userhistory` | yes | trip history |
| `POST /getuserpromotions` | yes | promotions, miles, referral bonus |
| `POST /getsettingdetailuser` | yes | server-side feature flags of the app |
| `POST /get_delivery_types` | – | delivery types of a city |
| `GET  /get_all_gif_ads` | – | the GIF ads of the home screen |

> `/get_all_gif_ads` is the only **GET** endpoint of the app — posting to it
> answers 404/500. The client uses the right verb per endpoint (checked by
> `tests/wire.rs`).

## Setup

```sh
# a session (either export it, or let `faras login` write the session file)
export FARAS_TOKEN=...
export FARAS_USER_ID=...
export FARAS_PHONE=700000000      # only needed to log in
export FARAS_COUNTRY_PHONE_CODE=+255
export FARAS_DEVICE_ID=...        # install id the app sends with every login
export FARAS_DEVICE_TOKEN=...     # FCM push token
```

`faras login` asks Faras for an OTP, verifies it, logs in and writes the
session to `~/.faras-rs/session.json` (owner-readable only on Unix).

## Library

```rust
use faras_rs::{FarasClient, GeoPoint, TripFareRequest};

let mut client = FarasClient::new();

// log in — the OTP is what the user received by SMS
let login = client.login(
    &faras_rs::LoginRequest::manual("700000000", "+255").with_otp("8122"),
)?;
println!("token: {:?}", login.token);

// ask for a quote
let req = TripFareRequest::new(
    "62d3c16fd39b259429b67607",            // city id (Dar es Salaam)
    GeoPoint::new(-6.778_014, 39.223_797),   // pickup
    GeoPoint::new(-6.772_694, 39.219_642),   // destination
);
let fares = client.trip_fares(&req)?;

for p in &fares.prices {
    println!(
        "{:<10} TSh {:>6}  (local model: {})",
        p.typename.clone().unwrap_or_default(),
        p.total.unwrap_or(0.0),
        p.recompute().map(|b| b.total).unwrap_or(0.0),
    );
}
```

## CLI

```sh
cargo run --release --bin faras -- login --phone 700000000
cargo run --release --bin faras -- services
cargo run --release --bin faras -- fares --from -6.778014,39.223797 --to -6.772693,39.219642
cargo run --release --bin faras -- nearby --from -6.778014,39.223797
cargo run --release --bin faras -- payment
cargo run --release --bin faras -- trip-status
cargo run --release --bin faras -- promotions
cargo run --release --bin faras -- settings
cargo run --release --bin faras -- raw /get_payment_method
```

Add `--json` to any command to get the raw answer instead of the summary.

## The fare model

Faras quotes the trip server-side, but the quote follows a simple formula
that `faras_rs::fare` reproduces exactly:

```text
subtotal = base_price
         + price_per_unit_distance · distance_km / unit
         + price_for_total_time   · duration_min
         + price_for_waiting_time  · waiting_minutes_after_grace
         + toll + luggage
total    = max(subtotal, min_fare) · zone_multiplier · prime_multiplier
```

The captured quote of 2026-10-16 (Sinza → Mlimani City, 1.64 km, 4 min) is
reproduced to the shilling for all four service types:

| service | base | per km | per min | min fare | server | local |
|---|---|---|---|---|---|---|
| Boda | 0 | 400 | 70 | 1500 | **1500** | 1500 |
| Faras | 1100 | 1100 | 100 | 4000 | **4000** | 4000 |
| Faras XL | 1000 | 1300 | 100 | 6000 | **6000** | 6000 |
| Bajaj | 500 | 700 | 80 | 3000 | **3000** | 3000 |

The `tax_fee` field of a quote is **not** part of `total` (the observed
totals equal the minimum fare to the shilling), so it is kept as raw data.

## Dar es Salaam price rules (captured 2026-10-16)

| type | base | per km | per min | waiting | min fare | seats | vehicle |
|---|---|---|---|---|---|---|---|
| Boda | 0 | 400 | 70 | 65/min after 5 min | 1500 | 1 | `MOTORCYCLE` |
| Faras | 1100 | 1100 | 100 | 120/min after 5 min | 4000 | 4 | `CAR` |
| Faras XL | 1000 | 1300 | 100 | 50/min after 5 min | 6000 | 6 | `CAR` |
| Bajaj | 500 | 700 | 80 | 30/min after 5 min | 3000 | 3 | `TRICYCLE` |

Tolls: the **Nyerere Bridge** charges 300 (Boda), 600 (Bajaj) and 1500
(Faras / Faras XL).

## Layout

```text
faras-rs\
├── Cargo.toml            crate "faras-rs" — ureq + serde + thiserror
├── README.md
├── src\
│   ├── lib.rs            crate docs + re-exports
│   ├── client.rs         FarasClient — every endpoint, retry + rate limit
│   ├── model.rs          typed request/response models
│   ├── fare.rs           the local fare formula
│   ├── session.rs        credentials from the env / the session file
│   ├── error.rs
│   └── bin\ faras.rs     CLI
├── examples\ fares.rs    quote a trip (live)
│            offline.rs   read the captured answers, no network
└── tests\ parse.rs       offline tests over the captured answers
         live.rs         live API tests (ignored by default)
         fixtures\       the captured answers, personal data replaced
```

## Tests

```sh
cargo test                      # offline: 23 unit + 14 fixture + 5 wire + 1 doctest
cargo run --example offline     # pretty-print the captured answers
cargo test --test live -- --ignored --nocapture   # hits the live API
```

`tests/wire.rs` starts a throw-away HTTP server and checks the **method,
path and body** of every call — that is how the `/get_all_gif_ads` GET/POST
mistake was caught.

The live tests need `FARAS_TOKEN` / `FARAS_USER_ID` (and `FARAS_PHONE` /
`FARAS_OTP` for the login test); they skip themselves when the variables are
missing.

## Notes and quirks of the API

* **Numbers arrive as strings too** — `estimated_distance: "1.64"`,
  `toll_amount: "300"`, the coordinates of `visited_areas`. The models accept
  both (`de_f64`).
* **Flags arrive as `0`/`1` or as booleans** — `is_approved: 1` in the login
  answer, `is_need_destination: 1` in the city types. The `Flag` enum handles
  both.
* **`subAdminCity`** is camel-cased while everything else is snake_case.
* **`/usergettripstatus` answers `success: false` with `error_code "453"`**
  when there is no active trip. That is a normal state, not an error — the
  client returns it as a value (`TripStatusResponse::no_active_trip`).
* **`/verification` answered `success: false`** for an already registered
  number in the capture — the OTP flow is not idempotent.
* **Error text lives in `error_description`**, not `message` — e.g.
  `{"success":false,"error_description":"user_id parameter is missing."}`.
  `error_code 451` means "the session token is expired / invalid".
* The route comes from **VALHALLA** (`estimation_result.from`), and the
  polyline arrives as an array of `[lat, lon]` pairs.
* The image CDN serves the `.png` paths as **`Content-Type: image/jpeg`** —
  trust the bytes, not the extension.
* Unknown fields are never dropped: every response keeps them in an `extra`
  map.
* **The app's maps are Google-backed**: `/getsettingdetailuser` returns
  `ios_user_app_google_key` plus `maps_use_from` / `autocomplete_map_from`.
  The address autocomplete of the app therefore does **not** go through a
  Faras endpoint — it is not part of this client (it was not in the capture
  and could not be found by probing either).

## Live status (checked 2026-10-22)

| check | result |
|---|---|
| all 8 service/map-pin image paths | **200 OK**, real bytes (7–123 kB) |
| the 3 captured image URLs | **200 OK** |
| `GET /get_all_gif_ads` | 200 `{"success":true,"gifs":[]}` |
| `POST /get_delivery_types` | 200 (empty list in every city tested) |
| the captured session token | **expired** → `error_code 451` (same answer as a garbage token) |
| `POST /verification`, `POST /userslogin` | not exercised (they send a real SMS / need a live OTP) |

So the *public* surface is healthy; the authenticated endpoints need a fresh
login (`faras login`) before they can be checked again.

## Politeness

The client rate-limits itself (default 250 ms between requests) and retries
5xx / transport failures with a small backoff. The session file is written
with `0600` permissions on Unix. Use the sessions you own and be gentle with
the live API.
