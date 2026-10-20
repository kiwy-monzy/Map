use flightradar24_rust::AirportClient;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleFlight {
    pub flight_number: String,
    pub callsign: String,
    pub airline: String,
    pub aircraft: String,
    pub origin: String,
    pub destination: String,
    pub status: String,
    pub time: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AirportSchedules {
    pub iata: String,
    pub arrivals: Vec<ScheduleFlight>,
    pub departures: Vec<ScheduleFlight>,
}

pub struct AirportService {
    client: AirportClient,
}

impl AirportService {
    pub fn new() -> Self {
        Self {
            client: AirportClient::new(),
        }
    }

    /// Fetch arrival + departure schedules for an airport by IATA code.
    pub async fn schedules(&self, iata: &str) -> Result<AirportSchedules, String> {
        let departures = self
            .client
            .get_departures(iata)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|f| ScheduleFlight {
                flight_number: f.get_flight_number(),
                callsign: f.get_callsign(),
                airline: f.get_airline(),
                aircraft: f.get_aircraft(),
                origin: f.get_origin_iata(),
                destination: f.get_destination_iata(),
                status: f.get_status(),
                time: f.format_scheduled_departure(),
            })
            .collect();

        let arrivals = self
            .client
            .get_arrivals(iata)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|f| ScheduleFlight {
                flight_number: f.get_flight_number(),
                callsign: f.get_callsign(),
                airline: f.get_airline(),
                aircraft: f.get_aircraft(),
                origin: f.get_origin_iata(),
                destination: f.get_destination_iata(),
                status: f.get_status(),
                time: f.format_scheduled_arrival(),
            })
            .collect();

        Ok(AirportSchedules {
            iata: iata.to_string(),
            arrivals,
            departures,
        })
    }
}
