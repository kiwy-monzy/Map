# napa-rs

Tanzania-only client for **NaPA** (National Address Postcode Authority,
napa.mawasiliano.go.tz) + a **ratatui TUI** that walks you to a
**POSTCODE** and an **ADDRESS CODE**, and a **full-country dumper**.

## The location tree

NAPA models Tanzania as a fixed level chain:

```text
Country(1) → Zone(2) → Region(3) → District(4) → Council(5)
           → Ward(6) → Street/Mtaa(7) → Road/Barabara(8) → Address/Anwani(9)
```

* the **5-digit POSTCODE** lives on the **Ward** (level 6) — e.g. `12102`
* the **ADDRESS CODE** lives on the **Address** (level 9) —
  `12102-01-030-0001` (= `ward-postcode` + `area` + `street` + `number`)

## Everything is public

The whole tree — **including the address code** — is served by the public
`/frontend_api/api/pub/…` endpoints. Only the site's public frontend key
(`X-NAPA-API-KEY`, shipped in the site's own JS bundle) is required; **no
login and no session cookie are needed**.

| Flow | Needs | Levels |
|---|---|---|
| POSTCODE | public (API key only) | Mkoa → Wilaya → Kata *(postcode lives here)* |
| ADDRESS CODE | public (API key only) | … → Mtaa → Barabara → Anwani |

The session-gated editor endpoints (`location_roads`, `address_by_road`) are
still available via `roads_via_editor` / `addresses_by_road`, but the public
equivalents are strictly better and need no cookie.

## Setup

```sh
# optional — overrides the built-in public frontend key
export NAPA_API_KEY=...

# only needed for the editor API, not for postcode / address code
export NAPA_SESSION='laravel_session=...; XSRF-TOKEN=...'
```

## Library

```rust
let c = napa_rs::NapaClient::new();
let regions  = c.regions()?;                    // Mkoa (+ region postcode)
let districts= c.districts(regions[0].id)?;     // Wilaya
let wards    = c.wards(districts[0].id)?;       // Kata (skip_councils)
let streets  = c.streets(wards[0].id)?;         // Mtaa
let roads    = c.roads(streets[0].id)?;         // Barabara
let addrs    = c.addresses(roads[0].id)?;       // Anwani (+ address code)

let postcode    = wards[0].postcode_str();      // Some("12102")
let address_code= addrs[0].address_code();      // Some("12102-01-030-0001")
```

## TUI

```sh
cargo run --release --bin napa-tui
```

Keys: `↑↓`/`jk` move · `Enter` select · `Backspace`/`Esc` back · `q` quit.

## Full-country dump

```sh
# administrative tree (fast, ~6 min)
cargo run --release --bin napa-dump -- --out data/napa \
    --levels region,district,ward,street --csv

# continue from an already dumped level
cargo run --release --bin napa-dump -- --out data/napa --resume street
cargo run --release --bin napa-dump -- --out data/napa --resume road --csv
```

Output is streamed level by level (the address level is 13 M records and never
has to fit in memory):

```text
data/napa/regions.jsonl         31         data/napa/regions.csv
data/napa/districts.jsonl      156         data/napa/districts.csv
data/napa/wards.jsonl        4,081         data/napa/wards.csv
data/napa/streets.jsonl     18,628         data/napa/streets.csv
data/napa/roads.jsonl      441,522         data/napa/roads.csv
data/napa/addresses.jsonl 12,961,343       data/napa/addresses.csv   (7.0 GB)
```

Every record carries the full ancestry
(`region` → `district` → `council` → `ward` → `street` → `road`) plus the
postcode at each level, so the files can be joined or filtered without
further lookups. Failures are written to `errors.txt` and summarised in
`summary.txt` — nothing is silently dropped.

### Verify a dump

```sh
cargo run --release --example validate -- --dir data/napa
```

checks referential integrity (every parent id exists), postcode shape and
address-code/ward-postcode agreement, and separates **dump bugs** (exit 1)
from **NAPA data gaps** (reported as notes).

Result of the 2026-10-20 full crawl:

```text
regions   : 31
districts : 156
wards     : 4081
streets   : 18628
roads     : 441522
addresses : 12961343
  with an address code                      : 12928099   (99.74 %)
  code starts with its ward's postcode      : 12906805   (99.58 %)
  roads whose codes use an older ward prefix : 650       (0.15 %)
OK — dump integrity verified, no problems found
```

## Verified endpoints (2026-10-20)

Public:

- `GET  /frontend_api/api/pub/regions`
- `GET  /frontend_api/api/pub/districts/{region_id}`
- `GET  /frontend_api/api/pub/skip_councils/{district_id}` (wards, councils flattened)
- `GET  /frontend_api/api/pub/wards/{ward_id}` (mtaa; the ward carries the postcode)
- `POST /frontend_api/api/pub/drill_locations {"location_id":…, "skip":n}`
  (`skip=0` → direct children, `skip=1` → grandchildren aggregated)
- `GET  /frontend_api/api/pub/skip_addresses/{road_id}` (addresses + address code)

Session-gated (editor API):

- `GET  /frontend_api/api/location_roads/{street_id}`
- `POST /frontend_api/api/address_by_road {"road_id":…}`

## Known NAPA data gaps

Found by `cargo run --release --example validate -- --dir data/napa`:

* 2 of the 4,081 wards (`MARANGW` 105590, `DOMINIKI` 70945) make NAPA's own
  `pub/wards` endpoint return HTTP 500 — their parent council has a `null`
  postcode. Both wards genuinely contain **zero** mtaa/roads, so no data is
  lost; the dump records them in `errors.txt`.
* 6 of the 4,081 wards and 5 of the 156 districts have no postcode at all
  (NAPA returns `null`).
* 650 of the 441,522 roads carry address codes whose prefix belongs to an
  *older* ward postcode (NAPA re-coded the ward but kept the address code).
  Confirmed against the live API — NAPA itself returns `postcode: 27324`
  together with `code: 27330-09-007-0050` for the same address.
* Zanzibar was split by the 2022 reorganisation, so there is no single
  `ZANZIBAR` region — there are `MJINI MAGHARIBI`, `KASKAZINI PEMBA`,
  `KASKAZINI UNGUJA`, `KUSINI PEMBA` and `KUSINI UNGUJA`.

## Politeness

Public reads need the `X-NAPA-API-KEY` header (401 without it). The client
rate-limits itself (default 200 ms between requests) and retries 5xx /
transport failures with a backoff. Be a good citizen with large crawls:
`--workers` and `--delay` are yours to tune. Tanzania-only data,
residential/government use at your own discretion.
