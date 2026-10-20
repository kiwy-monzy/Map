use serde::{Deserialize, Serialize};

/// Unified vehicle type for all fleet services
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FleetVehicle {
    pub id: String,
    pub name: Option<String>,
    pub category: String,
    pub sub_category: Option<String>,
    pub lat: f64,
    pub lng: f64,
    pub heading: Option<f64>,
    pub speed_kn: Option<f64>,
    pub altitude: Option<f64>,
    pub callsign: Option<String>,
    pub eta: Option<String>,
    pub icon: Option<String>,
    pub icon_url: Option<String>,
    pub vehicle_type: Option<String>,
    pub destination: Option<String>,
    pub flag: Option<String>,
    pub on_ground: Option<bool>,
    // Ship-specific
    pub length_m: Option<f64>,
    pub width_m: Option<f64>,
    pub heading_deg: Option<f64>,
    pub course_deg: Option<f64>,
    pub ship_type: Option<u32>,
    pub gt_shiptype: Option<u32>,
    pub color: Option<String>,
}

pub mod airport_service;
pub mod bolt_service;
pub mod flight_service;
pub mod marine_service;
pub mod ship_types;

pub use airport_service::{AirportSchedules, AirportService, ScheduleFlight};
pub use bolt::RideCategory;
pub use bolt_service::BoltService;
pub use flight_service::FlightService;
pub use marine_service::MarineService;
pub use ship_types::{ais_category, ais_color, ais_sub_category, ship_size_class};
