use crate::client::FlightRadar24Client;
use crate::models::FlightInfo;
use crate::{FlightResult, LocationBoundaries, AirportFilterType};
use tracing::{info, warn};

pub struct FlightSearcher {
    pub client: FlightRadar24Client,
}

/// Flight statistics
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FlightStats {
    pub total: usize,
    pub on_ground: usize,
    pub airborne: usize,
    pub avg_altitude: f64,
    pub avg_speed: f64,
}

impl FlightStats {
    pub fn from_flights(flights: &[FlightInfo]) -> Self {
        let total = flights.len();
        let on_ground = flights.iter().filter(|f| f.on_ground).count();
        let airborne = total - on_ground;
        
        let airborne_flights: Vec<_> = flights.iter().filter(|f| !f.on_ground).collect();
        let avg_altitude = if airborne_flights.is_empty() {
            0.0
        } else {
            airborne_flights.iter().map(|f| f.altitude as f64).sum::<f64>() / airborne_flights.len() as f64
        };
        let avg_speed = if airborne_flights.is_empty() {
            0.0
        } else {
            airborne_flights.iter().map(|f| f.speed as f64).sum::<f64>() / airborne_flights.len() as f64
        };

        FlightStats {
            total,
            on_ground,
            airborne,
            avg_altitude,
            avg_speed,
        }
    }
}

impl FlightSearcher {
    pub fn new() -> Self {
        Self {
            client: FlightRadar24Client::new(),
        }
    }

    pub fn with_client(client: FlightRadar24Client) -> Self {
        Self { client }
    }

    pub async fn search_air_tanzania(&self) -> FlightResult<Vec<FlightInfo>> {
        info!("Searching for Air Tanzania flights (ICAO: ATC)...");
        let flights: Vec<crate::Flight> = self.client.search_by_airline("ATC").await?;
        let flight_infos: Vec<FlightInfo> = flights.iter().map(FlightInfo::from).collect();
        info!("Found {} Air Tanzania flights", flight_infos.len());
        Ok(flight_infos)
    }

    pub async fn search_tanzania_region(&self) -> FlightResult<Vec<FlightInfo>> {
        info!("Searching for flights in Tanzania region...");
        let mut request = self.client.default_live_feed_request();
        request.bounds = Some(LocationBoundaries {
            north: -1.0,
            south: -12.0,
            west: 29.0,
            east: 41.0,
        });
        let response = self.client.get_live_feed(&request).await?;
        let flight_infos: Vec<FlightInfo> = response.flights_list.iter().map(FlightInfo::from).collect();
        info!("Found {} flights in Tanzania region", flight_infos.len());
        Ok(flight_infos)
    }

    pub async fn search_dar_es_salaam(&self, direction: AirportFilterType) -> FlightResult<Vec<FlightInfo>> {
        let dir_str = match direction {
            AirportFilterType::Outbound => "outbound",
            AirportFilterType::Inbound => "inbound",
            _ => "all",
        };
        info!("Searching for {} flights from Dar es Salaam (DAR)...", dir_str);
        let flights: Vec<crate::Flight> = self.client.search_by_airport("DAR", direction).await?;
        let flight_infos: Vec<FlightInfo> = flights.iter().map(FlightInfo::from).collect();
        info!("Found {} flights to/from Dar es Salaam", flight_infos.len());
        Ok(flight_infos)
    }

    pub async fn search_moroni(&self) -> FlightResult<Vec<FlightInfo>> {
        info!("Searching for flights to Moroni (HAH)...");
        let flights: Vec<crate::Flight> = self.client.search_by_destination("HAH").await?;
        let flight_infos: Vec<FlightInfo> = flights.iter().map(FlightInfo::from).collect();
        info!("Found {} flights to Moroni", flight_infos.len());
        Ok(flight_infos)
    }

    pub async fn find_flight_by_callsign(&self, callsign: &str) -> FlightResult<Option<FlightInfo>> {
        info!("Searching for flight with callsign: {}", callsign);
        let flights: Vec<crate::Flight> = self.client.search_by_callsign(callsign).await?;
        if flights.is_empty() {
            warn!("Flight {} not found", callsign);
            return Ok(None);
        }
        let flight_info = FlightInfo::from(&flights[0]);
        info!("Found flight: {} - {} to {}", callsign, 
            flight_info.origin.as_deref().unwrap_or("?"), 
            flight_info.destination.as_deref().unwrap_or("?"));
        Ok(Some(flight_info))
    }

    pub async fn search_air_tanzania_multiple_codes(&self) -> FlightResult<Vec<(String, Vec<FlightInfo>)>> {
        info!("Searching for Air Tanzania flights with multiple ICAO codes...");
        let possible_codes = vec!["ATC", "TZL", "TAN", "ATZ"];
        let mut results = Vec::new();
        for (i, code) in possible_codes.iter().enumerate() {
            if i > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
            }
            match self.client.search_by_airline(code).await {
                Ok(flights) => {
                    let flight_infos: Vec<FlightInfo> = flights.iter().map(FlightInfo::from).collect();
                    if !flight_infos.is_empty() {
                        info!("Found {} flights for ICAO code {}", flight_infos.len(), code);
                        results.push((code.to_string(), flight_infos));
                    }
                }
                Err(e) => {
                    warn!("Failed to search for {}: {}", code, e);
                }
            }
        }
        Ok(results)
    }

    pub async fn get_tanzania_flight_activity(&self) -> FlightResult<TanzaniaActivity> {
        info!("Getting comprehensive Tanzania flight activity...");
        let general_request = self.client.default_live_feed_request();
        let response = self.client.get_live_feed(&general_request).await?;

        let tanzania_airports = [
            ("DAR", "Dar es Salaam"),
            ("JRO", "Kilimanjaro"),
            ("ZNZ", "Zanzibar"),
            ("ARK", "Arusha"),
            ("MWI", "Mwanza"),
            ("TBO", "Tabora"),
            ("TKQ", "Tanga"),
            ("MYW", "Mtwara"),
            ("DJT", "Dodoma"),
        ];

        let mut tanzania_flights = Vec::new();
        let mut airport_activity = std::collections::HashMap::new();

        for flight in &response.flights_list {
            if let Some(ref extra_info) = flight.extra_info {
                if let Some(ref route) = extra_info.route {
                    let from = &route.from;
                    let to = &route.to;
                    let from_airport = tanzania_airports.iter().find(|(code, _)| code == from);
                    let to_airport = tanzania_airports.iter().find(|(code, _)| code == to);
                    if from_airport.is_some() || to_airport.is_some() {
                        tanzania_flights.push(FlightInfo::from(flight));
                        if let Some((code, name)) = from_airport {
                            *airport_activity.entry((code.to_string(), name.to_string())).or_insert(0) += 1;
                        }
                        if let Some((code, name)) = to_airport {
                            *airport_activity.entry((code.to_string(), name.to_string())).or_insert(0) += 1;
                        }
                    }
                }
            }
        }

        let stats = FlightStats::from_flights(&tanzania_flights);
        Ok(TanzaniaActivity {
            flights: tanzania_flights,
            airport_activity,
            stats,
            total_flights_in_feed: response.flights_list.len(),
        })
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TanzaniaActivity {
    pub flights: Vec<FlightInfo>,
    pub airport_activity: std::collections::HashMap<(String, String), usize>,
    pub stats: FlightStats,
    pub total_flights_in_feed: usize,
}

impl Default for FlightSearcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for FlightSearcher {
    fn clone(&self) -> Self {
        Self {
            client: self.client.clone(),
        }
    }
}
