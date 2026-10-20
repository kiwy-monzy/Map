//! Schedule models + sample timetable.
//!
//! A [`Schedule`] is one departure between two stations on a date, with the
//! class offers (price + availability) a passenger can pick. This is the
//! "show schedules" half of the API; the coach seat layout is the other half.

use serde::{Deserialize, Serialize};

use crate::models::Station;

/// A class offer on a schedule (e.g. Royal Class @ 39,000 TZS, 12 free).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassOffer {
    /// Matches a coach's `railway_car_type`.
    pub class: String,
    pub price: i64,
    pub currency: String,
    pub available_seats: i64,
}

/// One scheduled departure.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: i64,
    /// The train detail this schedule's coaches come from.
    pub train_id: i64,
    pub train_no: i64,
    pub train_name: String,
    pub boarding_station: Station,
    pub landing_station: Station,
    /// ISO-8601 local departure/arrival.
    pub departure: String,
    pub arrival: String,
    pub date: String,
    pub duration: String,
    pub classes: Vec<ClassOffer>,
}

fn station(id: i64, title: &str) -> Station {
    Station { id, title: title.to_string() }
}

/// The 12 TRC stations on the Dar — Dodoma SGR line.
pub fn sample_stations() -> Vec<Station> {
    [
        (1, "Dar Es Salaam"),
        (2, "Pugu"),
        (3, "Soga"),
        (4, "Ruvu"),
        (5, "Ngerengere"),
        (6, "Morogoro"),
        (8, "Mkata"),
        (9, "Kilosa"),
        (11, "Kidete"),
        (13, "Gulwe"),
        (10, "Igandu"),
        (12, "Dodoma"),
    ]
    .into_iter()
    .map(|(id, title)| station(id, title))
    .collect()
}

/// A small sample timetable referencing the bundled sample train (`train_id`
/// matches [`crate::load_sample_train`]).
pub fn sample_schedules(train_id: i64, train_no: i64, train_name: &str) -> Vec<Schedule> {
    let classes = || {
        vec![
            ClassOffer { class: "Royal Class".into(), price: 39_000, currency: "TZS".into(), available_seats: 12 },
            ClassOffer { class: "First Class".into(), price: 23_000, currency: "TZS".into(), available_seats: 48 },
            ClassOffer { class: "Economy".into(), price: 15_000, currency: "TZS".into(), available_seats: 120 },
        ]
    };
    vec![
        Schedule {
            id: 1,
            train_id,
            train_no,
            train_name: train_name.into(),
            boarding_station: station(1, "Dar Es Salaam"),
            landing_station: station(12, "Dodoma"),
            departure: "2026-06-08T07:50:00".into(),
            arrival: "2026-06-08T13:40:00".into(),
            date: "2026-06-08".into(),
            duration: "5h 50m".into(),
            classes: classes(),
        },
        Schedule {
            id: 2,
            train_id,
            train_no,
            train_name: train_name.into(),
            boarding_station: station(12, "Dodoma"),
            landing_station: station(1, "Dar Es Salaam"),
            departure: "2026-06-08T15:30:00".into(),
            arrival: "2026-06-08T21:20:00".into(),
            date: "2026-06-08".into(),
            duration: "5h 50m".into(),
            classes: classes(),
        },
        Schedule {
            id: 3,
            train_id,
            train_no,
            train_name: train_name.into(),
            boarding_station: station(1, "Dar Es Salaam"),
            landing_station: station(6, "Morogoro"),
            departure: "2026-06-08T07:50:00".into(),
            arrival: "2026-06-08T10:05:00".into(),
            date: "2026-06-08".into(),
            duration: "2h 15m".into(),
            classes: classes(),
        },
    ]
}
