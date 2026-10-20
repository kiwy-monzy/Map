//! Domain models for the Tanzania SGR (TRC TICIDIS) ticketing API.
//!
//! These mirror the upstream JSON shapes (camelCase) so a saved upstream
//! response deserializes directly: a standard `{ code, ok, message, data }`
//! envelope wrapping a train whose `trainSetRailwayCars` are the coaches and
//! whose `seats` carry the layout grid.

use serde::{Deserialize, Serialize};

/// The standard TRC response envelope: `{ code, ok, message, data }`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Envelope<T> {
    #[serde(default)]
    pub code: i64,
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub message: String,
    pub data: T,
}

impl<T> Envelope<T> {
    /// Wrap `data` in a success envelope.
    pub fn ok(data: T) -> Self {
        Self { code: 200, ok: true, message: "GNRL100 - Success.".into(), data }
    }
}

/// A boarding / landing station (`{ id, title }`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Station {
    pub id: i64,
    pub title: String,
}

/// One coach summary embedded in a search-trip result (`railwayCars[]`). This
/// is a lighter shape than [`RailwayCar`] — no seat grid, `typeName` instead of
/// `railwayCarType`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TripCoach {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub railway_car_id: i64,
    #[serde(default)]
    pub type_name: String,
    #[serde(default)]
    pub empty_seats: i64,
    #[serde(default)]
    pub order_no: i64,
}

/// A search-trip result row (one departure). Mirrors the `SearchTrip` `data[]`
/// shape the python/JS clients read.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Trip {
    #[serde(default)]
    pub trip_time_table_train_set_id: i64,
    #[serde(default)]
    pub trip_name: String,
    #[serde(default)]
    pub start_time: String,
    #[serde(default)]
    pub end_time: String,
    #[serde(default)]
    pub trips_price: f64,
    #[serde(default)]
    pub trips_price_currency: String,
    #[serde(default)]
    pub railway_cars: Vec<TripCoach>,
}

/// A train (the `data` of a train-detail response). Its coaches live in
/// `train_set_railway_cars`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Train {
    pub id: i64,
    #[serde(default)]
    pub train_type_id: i64,
    #[serde(default)]
    pub train_type: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub no: i64,
    #[serde(default)]
    pub train_set_railway_cars: Vec<RailwayCar>,
}

impl Train {
    /// Coaches ordered by their `order_no`.
    pub fn coaches_in_order(&self) -> Vec<&RailwayCar> {
        let mut cars: Vec<&RailwayCar> = self.train_set_railway_cars.iter().collect();
        cars.sort_by_key(|c| c.order_no);
        cars
    }

    pub fn coach(&self, id: i64) -> Option<&RailwayCar> {
        self.train_set_railway_cars.iter().find(|c| c.id == id)
    }
}

/// A railway car == a coach/carriage. Holds the seat grid dimensions and seats.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RailwayCar {
    pub id: i64,
    #[serde(default)]
    pub standard_capacity: i64,
    #[serde(default)]
    pub disabled_capacity: i64,
    #[serde(default)]
    pub capacity: i64,
    #[serde(default)]
    pub empty_seats: i64,
    #[serde(default)]
    pub row_count: i64,
    #[serde(default)]
    pub column_count: i64,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub is_disabled: bool,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub railway_car_id: i64,
    #[serde(default)]
    pub railway_car_type_id: i64,
    /// Class name, e.g. "Royal Class", "First Class", "Economy".
    #[serde(default)]
    pub railway_car_type: String,
    #[serde(default)]
    pub has_seat: bool,
    #[serde(default)]
    pub order_no: i64,
    #[serde(default)]
    pub seats: Vec<Seat>,
}

impl RailwayCar {
    /// Count of bookable seats currently available.
    pub fn available_count(&self) -> usize {
        self.seats
            .iter()
            .filter(|s| s.is_available && s.seat_type().is_bookable())
            .count()
    }
}

/// One seat in a coach. `column`/`row` are 1-based grid coordinates;
/// `new_seat_no` is the customer-facing seat label.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seat {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub row: i64,
    #[serde(default)]
    pub column: i64,
    #[serde(default)]
    pub row_description: String,
    #[serde(default)]
    pub column_description: String,
    #[serde(default)]
    pub is_available: bool,
    #[serde(default)]
    pub seat_type_id: i64,
    #[serde(default)]
    pub seat_type_code: i64,
    #[serde(default)]
    pub rotation: i64,
    #[serde(default)]
    pub new_seat_no: String,
}

impl Seat {
    pub fn seat_type(&self) -> SeatType {
        SeatType::from_id(self.seat_type_id)
    }
}

/// Seat categories, keyed by the upstream `seatTypeId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeatType {
    Regular,
    Luggage,
    Wc,
    Cancelled,
    Disabled,
    Unknown,
}

impl SeatType {
    pub fn from_id(id: i64) -> Self {
        match id {
            39 => SeatType::Regular,
            40 => SeatType::Luggage,
            41 => SeatType::Wc,
            42 => SeatType::Cancelled,
            43 => SeatType::Disabled,
            _ => SeatType::Unknown,
        }
    }

    /// Human label.
    pub fn label(self) -> &'static str {
        match self {
            SeatType::Regular => "Regular seat",
            SeatType::Luggage => "Luggage",
            SeatType::Wc => "WC / Bathroom",
            SeatType::Cancelled => "Cancelled",
            SeatType::Disabled => "Disabled passenger seat",
            SeatType::Unknown => "Unknown",
        }
    }

    /// A passenger can actually book this seat.
    pub fn is_bookable(self) -> bool {
        matches!(self, SeatType::Regular | SeatType::Disabled)
    }

    /// A single-character glyph used in the ASCII seat map.
    pub fn glyph(self) -> char {
        match self {
            SeatType::Regular => '□',
            SeatType::Luggage => 'L',
            SeatType::Wc => 'W',
            SeatType::Cancelled => '·',
            SeatType::Disabled => '♿',
            SeatType::Unknown => '?',
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_seat_type_ids() {
        assert_eq!(SeatType::from_id(39), SeatType::Regular);
        assert_eq!(SeatType::from_id(43), SeatType::Disabled);
        assert_eq!(SeatType::from_id(999), SeatType::Unknown);
        assert!(SeatType::Regular.is_bookable());
        assert!(!SeatType::Wc.is_bookable());
    }
}
