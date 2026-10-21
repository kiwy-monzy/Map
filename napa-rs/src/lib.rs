//! napa-rs — Tanzania-only client for the NAPA address/postcode API.
//!
//! NAPA (National Address Postcode Authority, mawasiliano.go.tz) publishes
//! the cascading location tree used by https://napa.mawasiliano.go.tz/find-post-code
//! and the "TAFUTA ADDRESS KODI" page.
//!
//! Level chain (numeric `level.id`):
//!
//! ```text
//! Country(1) → Zone(2) → Region(3) → District(4) → Council(5)
//!            → Ward(6) → Street/Mtaa(7) → Road/Barabara(8) → Address/Anwani(9)
//! ```
//!
//! - the **5-digit POSTCODE** lives on the **Ward** (level 6), e.g. `12102`
//! - the **ADDRESS CODE** lives on the **Address** (level 9),
//!   e.g. `12102-01-030-0001`
//!
//! ## Endpoints (all verified against the live API)
//!
//! Public — only the site's `X-NAPA-API-KEY` header is needed, **no login**:
//!
//! | Endpoint | Gives |
//! |---|---|
//! | `GET  /pub/regions` | 31 regions (Mkoa) + region postcode |
//! | `GET  /pub/districts/{region_id}` | districts (Wilaya) |
//! | `GET  /pub/skip_councils/{district_id}` | wards (Kata) + 5-digit postcode |
//! | `GET  /pub/wards/{ward_id}` | mtaa (level `Street`) |
//! | `POST /pub/drill_locations {location_id, skip}` | roads (Barabara) |
//! | `GET  /pub/skip_addresses/{road_id}` | houses (Anwani) + **address code** |
//!
//! Session-gated (editor API, needs `NAPA_SESSION`):
//!
//! | Endpoint | Gives |
//! |---|---|
//! | `GET  /location_roads/{street_id}` | roads (Barabara) — public equivalent exists |
//! | `POST /address_by_road {road_id}` | addresses — public equivalent exists |
//!
//! Politeness: reads are rate-limited. Tanzania-only data.

pub mod client;
pub mod error;
pub mod model;

pub use client::{NapaClient, DEFAULT_API_KEY, DEFAULT_BASE};
pub use error::{Error, Result};
pub use model::{
    Address, Level, NapaItem, Road, LEVEL_ADDRESS, LEVEL_COUNCIL, LEVEL_COUNTRY,
    LEVEL_DISTRICT, LEVEL_REGION, LEVEL_ROAD, LEVEL_STREET, LEVEL_WARD, LEVEL_ZONE,
};
