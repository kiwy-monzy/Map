//! # sgr-coach
//!
//! Reusable models + seat-layout renderer for the Tanzania SGR (TRC TICIDIS)
//! ticketing domain: **schedules**, **trains**, **coaches** (railway cars), and
//! **seat layouts**. The companion binary (`sgr-coach-api`) serves these over
//! HTTP with a nice HTML viewer, but everything here is usable as a library.
//!
//! ```no_run
//! let train = sgr_coach::load_sample_train().unwrap();
//! let coach = &train.train_set_railway_cars[0];
//! let layout = sgr_coach::CoachLayout::from_car(coach);
//! println!("{}", layout.render_ascii());
//! ```

pub mod api;
pub mod layout;
pub mod models;
pub mod schedule;
pub mod seatmap;

pub use api::{SearchTripRequest, SgrClient};
pub use layout::{Cell, CoachLayout};
pub use models::{Envelope, RailwayCar, Seat, SeatType, Station, Train, Trip, TripCoach};
pub use schedule::{sample_schedules, sample_stations, ClassOffer, Schedule};
pub use seatmap::{name_seats, render_coach_svg};

/// The bundled sample train response (a full TRC envelope).
const SAMPLE_TRAIN_JSON: &str = include_str!("../assets/train_sample.json");

/// Parse the bundled sample train (the `data` of a train-detail response).
pub fn load_sample_train() -> Result<Train, serde_json::Error> {
    let env: Envelope<Train> = serde_json::from_str(SAMPLE_TRAIN_JSON)?;
    Ok(env.data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_train_parses_with_coaches_and_seats() {
        let train = load_sample_train().expect("sample train parses");
        assert!(!train.train_set_railway_cars.is_empty(), "has coaches");
        let coach = &train.train_set_railway_cars[0];
        assert!(!coach.seats.is_empty(), "coach has seats");
        let layout = CoachLayout::from_car(coach);
        assert_eq!(layout.rows.len() as i64, coach.row_count.max(1));
        // ASCII + SVG render without panicking.
        assert!(layout.render_ascii().contains(&coach.name));
        assert!(layout.render_svg().contains("<svg"));
    }

    #[test]
    fn schedules_reference_the_train() {
        let train = load_sample_train().unwrap();
        let sched = sample_schedules(train.id, train.no, &train.name);
        assert_eq!(sched[0].train_id, train.id);
        assert_eq!(sample_stations().len(), 12);
    }
}
