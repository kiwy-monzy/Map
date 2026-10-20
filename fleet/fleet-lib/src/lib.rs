//! Unified fleet library — one [`FleetVehicle`] type and one [`FleetRadar`]
//! entry point over three live feeds:
//!
//! * **flights** — FlightRadar24 ([`FlightService`], keyless)
//! * **vessels** — MarineTraffic ([`MarineService`], keyless)
//! * **Bolt vehicles** — Bolt user API ([`BoltService`], requires login)
//!
//! ```no_run
//! # async fn demo() {
//! let radar = fleet_lib::FleetRadar::new();
//! let snap = radar.fetch_all(-6.83, 39.30, 11).await;   // marine + flight, concurrent
//! for v in snap.iter() { println!("{} @ {},{}", v.category, v.lat, v.lng); }
//! # }
//! ```
//!
//! Turn a vehicle into a directional marker with the `marineradar` crate.

use serde::{Deserialize, Serialize};

/// Unified vehicle across all fleet domains. `category` says which domain it is
/// (`"flight"`, an AIS class like `"tanker"`/`"cargo"`, or `"bolt"`); the rest
/// of the fields are populated where the source provides them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FleetVehicle {
    /// Stable id within its domain.
    pub id: String,
    /// Display name (vessel name, callsign, or Bolt vehicle type).
    pub name: Option<String>,
    /// Domain / class: `"flight"`, AIS category, or `"bolt"`.
    pub category: String,
    /// Finer classification (AIS sub-type, Bolt category, …).
    pub sub_category: Option<String>,
    /// Latitude (degrees).
    pub lat: f64,
    /// Longitude (degrees).
    pub lng: f64,
    /// Heading/bearing (degrees CW from north); see also [`Self::heading_deg`].
    pub heading: Option<f64>,
    /// Speed over ground (knots).
    pub speed_kn: Option<f64>,
    /// Altitude (feet) — flights only.
    pub altitude: Option<f64>,
    /// Flight callsign.
    pub callsign: Option<String>,
    /// Estimated time of arrival, if known.
    pub eta: Option<String>,
    /// Icon name/key (domain-specific).
    pub icon: Option<String>,
    /// Icon as a URL or `data:` URI (Bolt supplies a base64 data URI here).
    pub icon_url: Option<String>,
    /// Human-readable vehicle type.
    pub vehicle_type: Option<String>,
    /// Destination text, if known.
    pub destination: Option<String>,
    /// Flag state / country.
    pub flag: Option<String>,
    /// `true` if a flight is on the ground.
    pub on_ground: Option<bool>,
    /// Overall length (metres) — vessels.
    pub length_m: Option<f64>,
    /// Overall beam / width (metres) — vessels.
    pub width_m: Option<f64>,
    /// True heading (degrees CW from north) — preferred for orienting a marker.
    pub heading_deg: Option<f64>,
    /// Course over ground (degrees CW from north).
    pub course_deg: Option<f64>,
    /// AIS ship-type code — vessels.
    pub ship_type: Option<u32>,
    /// GT ship-type sub-code — vessels.
    pub gt_shiptype: Option<u32>,
    /// Display colour (hex) chosen for this vehicle's type.
    pub color: Option<String>,
}

pub mod airport_service;
pub mod bolt_service;
pub mod flight_service;
pub mod marine_service;
pub mod radar;
pub mod ship_types;

pub use airport_service::{AirportSchedules, AirportService, ScheduleFlight};
pub use bolt::RideCategory;
pub use bolt_service::BoltService;
pub use flight_service::FlightService;
pub use marine_service::MarineService;
pub use radar::{FleetRadar, FleetSnapshot};
pub use ship_types::{ais_category, ais_color, ais_sub_category, ship_size_class};
