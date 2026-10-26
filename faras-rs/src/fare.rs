//! Local re-computation of the Faras fare formula.
//!
//! Faras quotes a trip server-side, but the quote follows a simple formula
//! that can be reproduced locally:
//!
//! ```text
//! subtotal = base_price
//!          + price_per_unit_distance * distance_km / unit
//!          + price_for_total_time   * duration_min
//!          + price_for_waiting_time  * waiting_minutes_after_grace
//!          + toll + luggage
//! total    = max(subtotal, min_fare) * zone_multiplier * prime_multiplier
//! ```
//!
//! The captured quotes of 2026-10-16 (Sinza → Mlimani City, 1.64 km, 4 min)
//! reproduce exactly with this formula — see the unit tests below.
//!
//! The `tax_fee` field of a quote is **not** part of `total`: the observed
//! totals equal the minimum fare to the shilling, so the tax is applied
//! somewhere else in the app (or not at all). It is kept as raw data.

use serde_json::Value;

use crate::model::{CityType, ServicePrice};

/// The price rules of one service type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriceRules {
    /// Fixed starting price.
    pub base_price: f64,
    /// Price per distance unit (per kilometre when `unit == 1`).
    pub price_per_unit_distance: f64,
    /// Price per minute of the trip.
    pub price_for_total_time: f64,
    /// Price per minute of waiting.
    pub price_for_waiting_time: f64,
    /// The floor of the quote.
    pub min_fare: f64,
    /// Distance divisor: `1` means the distance price is per kilometre.
    pub unit: f64,
    /// Zone multiplier; `0` means "not applied".
    pub zone_multiplier: f64,
    /// Surge / prime multiplier; `0` means "not applied".
    pub prime_multiplier: f64,
}

impl Default for PriceRules {
    fn default() -> Self {
        Self {
            base_price: 0.0,
            price_per_unit_distance: 0.0,
            price_for_total_time: 0.0,
            price_for_waiting_time: 0.0,
            min_fare: 0.0,
            unit: 1.0,
            zone_multiplier: 0.0,
            prime_multiplier: 0.0,
        }
    }
}

impl PriceRules {
    fn mult(m: f64) -> f64 {
        if m > 0.0 {
            m
        } else {
            1.0
        }
    }

    /// Distance divisor, never zero.
    fn distance_divisor(&self) -> f64 {
        if self.unit > 0.0 {
            self.unit
        } else {
            1.0
        }
    }
}

impl From<&ServicePrice> for PriceRules {
    fn from(p: &ServicePrice) -> Self {
        Self {
            base_price: p.base_price.unwrap_or(0.0),
            price_per_unit_distance: p.price_per_unit_distance.unwrap_or(0.0),
            price_for_total_time: p.price_for_total_time.unwrap_or(0.0),
            price_for_waiting_time: p.price_for_waiting_time.unwrap_or(0.0),
            min_fare: p.min_fare.unwrap_or(0.0),
            unit: p.unit.unwrap_or(1.0),
            zone_multiplier: p.zone_multiplier_value.unwrap_or(0.0),
            prime_multiplier: p.prime_multiplier.unwrap_or(0.0),
        }
    }
}

impl From<&CityType> for PriceRules {
    fn from(t: &CityType) -> Self {
        Self {
            base_price: t.base_price.unwrap_or(0.0),
            price_per_unit_distance: t.price_per_unit_distance.unwrap_or(0.0),
            price_for_total_time: t.price_for_total_time.unwrap_or(0.0),
            price_for_waiting_time: t.price_for_waiting_time.unwrap_or(0.0),
            min_fare: t.min_fare.unwrap_or(0.0),
            unit: 1.0,
            zone_multiplier: t.zone_multiplier.unwrap_or(0.0),
            prime_multiplier: 0.0,
        }
    }
}

/// Optional extras that are added on top of the formula.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Extras {
    /// Minutes the driver waited.
    pub waiting_minutes: f64,
    /// Waiting is only billed after this many minutes.
    pub waiting_grace_minutes: f64,
    /// Toll gates on the route (e.g. the Nyerere Bridge).
    pub toll: f64,
    /// Number of bags.
    pub luggage_count: i64,
    /// Price of one bag.
    pub price_per_luggage: f64,
}

/// A fully itemised quote.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FareBreakdown {
    pub base: f64,
    pub distance_cost: f64,
    pub time_cost: f64,
    pub waiting_cost: f64,
    pub toll: f64,
    pub luggage_cost: f64,
    /// Everything before the minimum fare and the multipliers.
    pub subtotal: f64,
    /// The floor that was applied, if any.
    pub min_fare: f64,
    /// `true` when the minimum fare lifted the subtotal.
    pub min_fare_applied: bool,
    pub zone_multiplier: f64,
    pub prime_multiplier: f64,
    /// The final price.
    pub total: f64,
    /// Distance the quote was based on (km).
    pub distance_km: f64,
    /// Duration the quote was based on (minutes).
    pub duration_min: f64,
}

/// Compute a quote from the price rules.
pub fn estimate(
    rules: &PriceRules,
    distance_km: f64,
    duration_min: f64,
    extras: Extras,
) -> FareBreakdown {
    let divisor = rules.distance_divisor();
    let distance_cost = rules.price_per_unit_distance * distance_km / divisor;
    let time_cost = rules.price_for_total_time * duration_min;
    let billable_waiting = (extras.waiting_minutes - extras.waiting_grace_minutes).max(0.0);
    let waiting_cost = rules.price_for_waiting_time * billable_waiting;
    let luggage_cost = extras.price_per_luggage * extras.luggage_count.max(0) as f64;

    let subtotal =
        rules.base_price + distance_cost + time_cost + waiting_cost + extras.toll + luggage_cost;

    let min_fare_applied = subtotal < rules.min_fare;
    let after_min = if min_fare_applied {
        rules.min_fare
    } else {
        subtotal
    };

    let zone = PriceRules::mult(rules.zone_multiplier);
    let prime = PriceRules::mult(rules.prime_multiplier);
    let total = after_min * zone * prime;

    FareBreakdown {
        base: rules.base_price,
        distance_cost,
        time_cost,
        waiting_cost,
        toll: extras.toll,
        luggage_cost,
        subtotal,
        min_fare: rules.min_fare,
        min_fare_applied,
        zone_multiplier: zone,
        prime_multiplier: prime,
        total,
        distance_km,
        duration_min,
    }
}

/// The distance and duration a quote was based on, if the server sent them.
pub fn quote_inputs(p: &ServicePrice) -> (Option<f64>, Option<f64>) {
    let distance = p
        .estimated_distance
        .as_deref()
        .and_then(|s| s.trim().parse::<f64>().ok());
    let duration = p
        .estimated_time
        .as_deref()
        .and_then(|s| s.trim().parse::<f64>().ok());
    (distance, duration)
}

impl ServicePrice {
    /// Re-compute the quote locally and compare it with the server's `total`.
    ///
    /// Returns `None` when the server did not send a distance/time estimate.
    pub fn recompute(&self) -> Option<FareBreakdown> {
        let (distance, duration) = quote_inputs(self);
        let rules = PriceRules::from(self);
        Some(estimate(
            &rules,
            distance?,
            duration?,
            Extras {
                toll: self.toll_amount.unwrap_or(0.0),
                price_per_luggage: self.luggage_price.unwrap_or(0.0),
                ..Extras::default()
            },
        ))
    }

    /// `true` when the local formula reproduces the server's `total`.
    pub fn matches_local_formula(&self) -> bool {
        match (self.recompute(), self.total) {
            (Some(b), Some(total)) => (b.total - total).abs() < 1.0,
            _ => false,
        }
    }
}

impl CityType {
    /// Quote this service type locally for a distance/duration.
    pub fn quote(&self, distance_km: f64, duration_min: f64) -> FareBreakdown {
        estimate(
            &PriceRules::from(self),
            distance_km,
            duration_min,
            Extras::default(),
        )
    }
}

/// Helper for JSON output of a breakdown.
pub fn breakdown_json(b: &FareBreakdown) -> Value {
    serde_json::json!({
        "base": b.base,
        "distance_cost": b.distance_cost,
        "time_cost": b.time_cost,
        "waiting_cost": b.waiting_cost,
        "toll": b.toll,
        "luggage_cost": b.luggage_cost,
        "subtotal": b.subtotal,
        "min_fare": b.min_fare,
        "min_fare_applied": b.min_fare_applied,
        "zone_multiplier": b.zone_multiplier,
        "prime_multiplier": b.prime_multiplier,
        "total": b.total,
        "distance_km": b.distance_km,
        "duration_min": b.duration_min,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn price(typename: &str, base: f64, per_km: f64, per_min: f64, min: f64) -> ServicePrice {
        serde_json::from_value(json!({
            "_id": "63073235886597d735b70402",
            "typename": typename,
            "base_price": base,
            "price_per_unit_distance": per_km,
            "price_for_total_time": per_min,
            "price_for_waiting_time": 65,
            "min_fare": min,
            "unit": 1,
            "estimated_time": "4",
            "estimated_distance": "1.64",
            "total": min,
            "tax_fee": 2,
            "zone_multiplier_value": 0,
            "prime_multiplier": 0
        }))
        .unwrap()
    }

    #[test]
    fn reproduces_the_captured_boda_quote() {
        // Boda: 0 + 400*1.64 + 70*4 = 936 -> minimum fare 1500
        let p = price("Boda", 0.0, 400.0, 70.0, 1500.0);
        let b = p.recompute().unwrap();
        assert!(b.min_fare_applied);
        assert_eq!(b.subtotal, 936.0);
        assert_eq!(b.total, 1500.0);
        assert!(p.matches_local_formula());
    }

    #[test]
    fn reproduces_the_captured_faras_quote() {
        // Faras: 1100 + 1100*1.64 + 100*4 = 3304 -> minimum fare 4000
        let p = price("Faras", 1100.0, 1100.0, 100.0, 4000.0);
        let b = p.recompute().unwrap();
        assert!((b.subtotal - 3304.0).abs() < 1e-9);
        assert!(b.min_fare_applied);
        assert_eq!(b.total, 4000.0);
    }

    #[test]
    fn reproduces_the_captured_bajaj_and_faras_xl_quotes() {
        // Bajaj: 500 + 700*1.64 + 80*4 = 1968 -> minimum fare 3000
        let p = price("Bajaj", 500.0, 700.0, 80.0, 3000.0);
        assert_eq!(p.recompute().unwrap().total, 3000.0);

        // Faras XL: 1000 + 1300*1.64 + 100*4 = 3532 -> minimum fare 6000
        let p = price("Faras XL", 1000.0, 1300.0, 100.0, 6000.0);
        assert_eq!(p.recompute().unwrap().total, 6000.0);
    }

    #[test]
    fn above_the_minimum_fare_the_raw_sum_is_used() {
        let p = price("Faras", 1100.0, 1100.0, 100.0, 4000.0);
        let rules = PriceRules::from(&p);
        let b = estimate(&rules, 10.0, 20.0, Extras::default());
        assert!(!b.min_fare_applied);
        assert_eq!(b.total, 1100.0 + 1100.0 * 10.0 + 100.0 * 20.0);
    }

    #[test]
    fn waiting_time_is_only_billed_after_the_grace_period() {
        let rules = PriceRules {
            price_for_waiting_time: 65.0,
            ..PriceRules::default()
        };
        let b = estimate(
            &rules,
            0.0,
            0.0,
            Extras {
                waiting_minutes: 8.0,
                waiting_grace_minutes: 5.0,
                ..Extras::default()
            },
        );
        assert_eq!(b.waiting_cost, 195.0);
    }

    #[test]
    fn luggage_and_tolls_are_added_on_top() {
        let rules = PriceRules {
            base_price: 1000.0,
            ..PriceRules::default()
        };
        let b = estimate(
            &rules,
            0.0,
            0.0,
            Extras {
                toll: 300.0,
                luggage_count: 2,
                price_per_luggage: 500.0,
                ..Extras::default()
            },
        );
        assert_eq!(b.toll, 300.0);
        assert_eq!(b.luggage_cost, 1000.0);
        assert_eq!(b.total, 2300.0);
    }

    #[test]
    fn zero_multipliers_mean_not_applied() {
        let rules = PriceRules {
            base_price: 1000.0,
            zone_multiplier: 0.0,
            prime_multiplier: 0.0,
            ..PriceRules::default()
        };
        let b = estimate(&rules, 0.0, 0.0, Extras::default());
        assert_eq!(b.zone_multiplier, 1.0);
        assert_eq!(b.prime_multiplier, 1.0);
        assert_eq!(b.total, 1000.0);
    }

    #[test]
    fn surge_multiplier_scales_the_quote() {
        let rules = PriceRules {
            base_price: 1000.0,
            min_fare: 500.0,
            prime_multiplier: 1.5,
            ..PriceRules::default()
        };
        let b = estimate(&rules, 0.0, 0.0, Extras::default());
        assert_eq!(b.total, 1500.0);
    }
}
