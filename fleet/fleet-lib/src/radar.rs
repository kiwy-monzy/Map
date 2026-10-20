//! One entry point that pulls the whole live picture — aircraft, vessels and
//! (once logged in) Bolt vehicles — in a single concurrent call.

use crate::bolt_service::BoltService;
use crate::{FleetVehicle, FlightService, MarineService};

/// Everything found in one poll, grouped by domain. Each vehicle is a unified
/// [`FleetVehicle`] (see [`crate`] docs), so downstream rendering is identical
/// across domains.
#[derive(Default)]
pub struct FleetSnapshot {
    /// Aircraft (FlightRadar24).
    pub flights: Vec<FleetVehicle>,
    /// Vessels (MarineTraffic).
    pub ships: Vec<FleetVehicle>,
    /// Bolt vehicles (only when logged in).
    pub taxis: Vec<FleetVehicle>,
}

impl FleetSnapshot {
    /// Total number of vehicles across all domains.
    pub fn len(&self) -> usize {
        self.flights.len() + self.ships.len() + self.taxis.len()
    }

    /// `true` if nothing was found.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Iterate every vehicle regardless of domain.
    pub fn iter(&self) -> impl Iterator<Item = &FleetVehicle> {
        self.flights
            .iter()
            .chain(self.ships.iter())
            .chain(self.taxis.iter())
    }
}

/// High-level fleet client. Fetches marine + flight (keyless) concurrently, and
/// Bolt vehicles too once its [`BoltService`] is logged in.
///
/// ```no_run
/// # async fn demo() {
/// let radar = fleet_lib::FleetRadar::new();
/// let snap = radar.fetch_all(-6.83, 39.30, 11).await; // Dar es Salaam
/// println!("{} flights, {} ships", snap.flights.len(), snap.ships.len());
/// # }
/// ```
pub struct FleetRadar {
    /// Aircraft feed.
    pub flight: FlightService,
    /// Vessel feed.
    pub marine: MarineService,
    /// Bolt vehicle feed + session (log in via its methods to enable taxis).
    pub bolt: BoltService,
}

impl Default for FleetRadar {
    fn default() -> Self {
        Self::new()
    }
}

impl FleetRadar {
    /// Create a radar with default (keyless) flight + marine services and a
    /// fresh, logged-out Bolt service.
    pub fn new() -> Self {
        Self {
            flight: FlightService::new(),
            marine: MarineService::new(),
            bolt: BoltService::new(),
        }
    }

    /// Use a pre-configured (possibly already logged-in / persisted) Bolt service.
    pub fn with_bolt(mut self, bolt: BoltService) -> Self {
        self.bolt = bolt;
        self
    }

    /// Fetch the whole live picture for the viewport. Flight + marine run
    /// concurrently; Bolt is added only when logged in. Individual feed errors
    /// are logged and yield an empty list for that domain rather than failing
    /// the whole call.
    pub async fn fetch_all(&self, lat: f64, lng: f64, zoom: u8) -> FleetSnapshot {
        let (flights_res, ships_res) = tokio::join!(
            self.flight.fetch_flights(lat, lng, zoom),
            self.marine.fetch_vessels(lat, lng, zoom as f64),
        );

        let mut snap = FleetSnapshot {
            flights: flights_res.unwrap_or_else(|e| {
                tracing::warn!("flight feed: {e}");
                Vec::new()
            }),
            ships: ships_res.unwrap_or_else(|e| {
                tracing::warn!("marine feed: {e}");
                Vec::new()
            }),
            taxis: Vec::new(),
        };

        if self.bolt.is_logged_in() {
            snap.taxis = self
                .bolt
                .fetch_vehicles(lat, lng, zoom)
                .await
                .unwrap_or_else(|e| {
                    tracing::warn!("bolt feed: {e}");
                    Vec::new()
                });
        }

        snap
    }
}
