use crate::{ship_types, FleetVehicle};
use marinetraffic::fetch_ships_for_viewport;

pub struct MarineService {
    client: reqwest::Client,
}

impl MarineService {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }

    pub async fn fetch_vessels(
        &self,
        lat: f64,
        lng: f64,
        zoom: f64,
    ) -> Result<Vec<FleetVehicle>, String> {
        match fetch_ships_for_viewport(&self.client, lat, lng, zoom, 0, None).await {
            Ok(parsed) => {
                let markers = parsed.markers().unwrap_or_default();
                let vessels = markers
                    .into_iter()
                    .map(|m| {
                        let st = m.shiptype as u32;
                        let gt = m.gt_shiptype.map(|v| v as u32);
                        let category_str = ship_types::ais_category(st);
                        let sub_cat = ship_types::ais_sub_category(st, gt);
                        let color = ship_types::ais_color(st);

                        FleetVehicle {
                            id: m.ship_id,
                            name: Some(m.name),
                            category: category_str.to_string(),
                            sub_category: Some(sub_cat.to_string()),
                            lat: m.lat,
                            lng: m.lon,
                            heading: m.heading_deg,
                            speed_kn: m.speed_kn,
                            altitude: None,
                            callsign: None,
                            eta: None,
                            icon: None,
                            icon_url: None,
                            vehicle_type: Some(category_str.to_string()),
                            destination: Some(m.destination),
                            flag: Some(m.flag),
                            on_ground: None,
                            length_m: m.length_m,
                            width_m: m.width_m,
                            heading_deg: m.heading_deg,
                            course_deg: m.course_deg,
                            ship_type: Some(st),
                            gt_shiptype: gt,
                            color: Some(color.to_string()),
                        }
                    })
                    .collect();
                Ok(vessels)
            }
            Err(e) => Err(format!("{}", e)),
        }
    }
}
