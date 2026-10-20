//! # sgrtz-rs
//!
//! Tanzania **SGR** (Standard Gauge Railway) ticketing toolkit:
//!
//! * [`models`] — train sets, railway cars, seats, stations, trips, booking state.
//! * [`seat_layout`] — seat numbering + an SVG seat-map renderer for a coach.
//! * [`client`] — async client for the TRC TICIDIS API (schedules → seats →
//!   pricing → booking → GEPG payment).
//!
//! The full booking flow:
//! `stations → search_trips → train_set (coaches+seats) → price →
//!  create_booked_seat → create_ticket → create_ticket_bill → control_no → push_to_pay`.

pub mod client;
pub mod models;
pub mod seat_layout;

pub use client::{SgrClient, Error as SgrError};
pub use models::{BookingState, RailwayCar, Seat, Station, TicketType, TrainSet, Trip};
pub use seat_layout::{name_seats, render_svg, LayoutOptions};

/// Render a coach seat map directly from a `TrainSetBy` API response value and a
/// car id. Numbers the seats first. Returns `None` if the car isn't present.
pub fn seat_map_svg_from_api(train_set: &serde_json::Value, car_id: i64, opts: &LayoutOptions) -> Option<String> {
    let mut ts = TrainSet::from_api_value(train_set)?;
    let car = ts.cars.iter_mut().find(|c| c.id == car_id)?;
    name_seats(&mut car.seats);
    Some(render_svg(car, opts))
}
