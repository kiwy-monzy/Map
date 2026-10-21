//! waze-rs — fetch Waze road features per XYZ tile and style them the Waze way.
//!
//! Read-only client for the Waze Map Editor (WME) "Descartes" Features API.
//! Verified 2026-10-20: small per-tile reads are anonymous (HTTP 200, no token).
//! Writes require a logged-in WME session and are intentionally NOT supported.
//! Be polite: the client rate-limits itself (default 1 req/s).
//!
//! See SYSTEM-MAP.md §3.11 for the full design + style tables.

pub mod cache;
pub mod client;
pub mod error;
pub mod geo;
pub mod model;
pub mod style;

pub use cache::TileCache;
pub use client::WazeClient;
pub use error::{Error, Result};
pub use geo::Bbox;
pub use model::{FeaturesResponse, Point, Segment, Street, Venue, WazeUser};
pub use style::{road_style, road_type_name, RoadStyle};

/// Every valid WME road type (11–14 and 21 do not exist).
pub const ROAD_TYPES_ALL: &[u16] = &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 15, 16, 17, 18, 19, 20, 22];

/// WME caps its display zoom at ~17; fetching above that returns the same data.
pub const MAX_USEFUL_ZOOM: u8 = 17;
