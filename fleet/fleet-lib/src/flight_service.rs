use crate::FleetVehicle;
use flightradar24_rust::FlightRadar24Client;

/// Live aircraft feed (FlightRadar24, keyless).
pub struct FlightService {
    client: FlightRadar24Client,
    /// Maximum number of aircraft to request per poll. Raise to show more.
    limit: u32,
}

impl FlightService {
    /// Create a service that returns up to 1500 aircraft per poll ("show all"
    /// for any realistic viewport).
    pub fn new() -> Self {
        Self {
            client: FlightRadar24Client::new(),
            limit: 1500,
        }
    }

    /// Override the per-poll aircraft limit.
    pub fn with_limit(mut self, limit: u32) -> Self {
        self.limit = limit;
        self
    }

    /// Fetch aircraft inside the viewport at `zoom`. Returns up to
    /// [`FlightService::limit`] flights as unified [`FleetVehicle`]s.
    pub async fn fetch_flights(
        &self,
        lat: f64,
        lng: f64,
        zoom: u8,
    ) -> Result<Vec<FleetVehicle>, String> {
        let half_span = 180.0 / (2.0_f64.powi(zoom as i32));

        let mut request = self.client.default_live_feed_request();
        request.bounds = Some(flightradar24_rust::LocationBoundaries {
            north: (lat + half_span) as f32,
            south: (lat - half_span) as f32,
            east: (lng + half_span) as f32,
            west: (lng - half_span) as f32,
        });
        request.limit = Some(self.limit as i32);

        match self.client.get_live_feed(&request).await {
            Ok(response) => {
                let vehicles = response
                    .flights_list
                    .into_iter()
                    .map(|f| {
                        let on_ground = f.on_ground;
                        FleetVehicle {
                            id: f.flightid.to_string(),
                            name: Some(f.callsign.clone()),
                            category: "flight".into(),
                            sub_category: None,
                            lat: f.lat as f64,
                            lng: f.lon as f64,
                            heading: Some(f.track as f64),
                            speed_kn: Some(f.speed as f64 * 0.539957), // m/s to knots
                            altitude: Some(f.alt as f64),
                            callsign: Some(f.callsign.clone()),
                            eta: None,
                            icon: None,
                            icon_url: None,
                            vehicle_type: None,
                            destination: None,
                            flag: None,
                            on_ground: Some(on_ground),
                            length_m: None,
                            width_m: None,
                            heading_deg: Some(f.track as f64),
                            course_deg: None,
                            ship_type: None,
                            gt_shiptype: None,
                            color: Some(if on_ground {
                                "#94a3b8".to_string()
                            } else {
                                "#f59e0b".to_string()
                            }),
                        }
                    })
                    .collect();
                Ok(vehicles)
            }
            Err(e) => Err(format!("{}", e)),
        }
    }
}
