//! Real TRC (Tanzania Railways) SGR ticketing API client.
//!
//! Ports the endpoints/headers the JS `sgrApi.js` used against
//! `https://sgrticket-api.trc.co.tz/TICIDIS/api/v1/`:
//! - `Public/GetTripAssignedStations` → stations
//! - `Public/SearchTrip` → available trips
//! - `Public/TrainSetBy` → a train with its coaches + seat layout
//!
//! The JS client set `rejectUnauthorized:false`; we mirror that with
//! `danger_accept_invalid_certs(true)` so the same upstream works.

use serde::Serialize;

use crate::models::{Envelope, Station, Train, Trip};

const BASE: &str = "https://sgrticket-api.trc.co.tz/TICIDIS/api/v1";

/// A TRC API client.
#[derive(Clone)]
pub struct SgrClient {
    http: reqwest::Client,
    bearer: Option<String>,
}

/// Search-trip request body (mirrors the JS `searchData`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchTripRequest {
    pub boarding_station_id: i64,
    pub landing_station_id: i64,
    /// ISO-8601, e.g. `2026-06-08T00:00:00.000Z`.
    pub date: String,
    pub departure_date: String,
    pub return_date: String,
    pub passenger_count: i64,
    pub is_one_way: bool,
    pub is_reservation: bool,
    pub login_type: i64,
    pub boarding_station_name: String,
    pub landing_station_name: String,
}

impl SearchTripRequest {
    /// Build a one-way search for `date` (ISO-8601, e.g. `2026-06-08T00:00:00.000Z`).
    pub fn oneway(
        from_id: i64,
        from_name: impl Into<String>,
        to_id: i64,
        to_name: impl Into<String>,
        date_iso: impl Into<String>,
        passengers: i64,
    ) -> Self {
        let date = date_iso.into();
        Self {
            boarding_station_id: from_id,
            landing_station_id: to_id,
            date: date.clone(),
            departure_date: date.clone(),
            return_date: date,
            passenger_count: passengers.max(1),
            is_one_way: true,
            is_reservation: false,
            login_type: 2,
            boarding_station_name: from_name.into(),
            landing_station_name: to_name.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct TrainSetByRequest {
    boarding_station_id: i64,
    landing_station_id: i64,
    trip_time_table_train_set_id: i64,
}

impl SgrClient {
    /// Build a client. `bearer` is only needed for authenticated endpoints
    /// (stations/ticketing); search + train-set are public.
    pub fn new(bearer: Option<String>) -> Result<Self, reqwest::Error> {
        let http = reqwest::Client::builder()
            .danger_accept_invalid_certs(true)
            .user_agent("Mozilla/5.0 (compatible; sgr-coach-api/0.1)")
            .timeout(std::time::Duration::from_secs(60))
            .build()?;
        Ok(Self { http, bearer })
    }

    fn req(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let mut rb = self
            .http
            .request(method, format!("{BASE}/{path}"))
            .header("Content-Md5", "c353ba9aa1ae612b6527bf8663016d8d")
            .header("Customheaderparam", "197.250.198.0")
            .header("Content-Type", "application/json");
        if let Some(token) = &self.bearer {
            rb = rb.header("authorization", format!("Bearer {token}"));
        }
        rb
    }

    /// `Public/GetTripAssignedStations` (needs a bearer token).
    pub async fn stations(&self) -> Result<Vec<Station>, reqwest::Error> {
        let env: Envelope<Vec<Station>> = self
            .req(reqwest::Method::GET, "Public/GetTripAssignedStations")
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(env.data)
    }

    /// `Public/SearchTrip` — raw upstream JSON (trip shapes vary by route).
    pub async fn search_trip(
        &self,
        request: &SearchTripRequest,
    ) -> Result<serde_json::Value, reqwest::Error> {
        self.req(reqwest::Method::POST, "Public/SearchTrip")
            .json(request)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    }

    /// `Public/SearchTrip` parsed into typed [`Trip`]s (each with its coaches).
    pub async fn search_trips(
        &self,
        request: &SearchTripRequest,
    ) -> Result<Vec<Trip>, reqwest::Error> {
        let env: Envelope<Vec<Trip>> = self
            .req(reqwest::Method::POST, "Public/SearchTrip")
            .json(request)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(env.data)
    }

    /// `Public/TrainSetBy` — a train with its coaches + seat layout. This is the
    /// same shape as the bundled sample, so it feeds the seat-map renderer.
    pub async fn train_set_by(
        &self,
        boarding_station_id: i64,
        landing_station_id: i64,
        trip_time_table_train_set_id: i64,
    ) -> Result<Train, reqwest::Error> {
        let body = TrainSetByRequest {
            boarding_station_id,
            landing_station_id,
            trip_time_table_train_set_id,
        };
        let env: Envelope<Train> = self
            .req(reqwest::Method::POST, "Public/TrainSetBy")
            .json(&body)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(env.data)
    }
}
