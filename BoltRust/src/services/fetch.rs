use serde::Deserialize;
use std::env;
use std::collections::HashMap;
use super::client::url;

#[derive(Deserialize, Debug)]
#[allow(dead_code)]
struct VehicleResponse {
    code: i32,
    message: String,
    data: Option<VehicleData>,
}

#[derive(Deserialize, Debug)]
struct VehicleData {
    vehicles: Option<Vehicles>,
}

#[derive(Deserialize, Debug)]
struct Vehicles {
    taxi: Option<HashMap<String, Vec<ApiVehicle>>>,
}

// API vehicle structure (matches the actual API response)
#[derive(Deserialize, Debug, Clone)]
pub struct ApiVehicle {
    pub id: String,
    pub lat: f64,
    pub lng: f64,
    pub bearing: f64,
    pub icon_id: String,
}

pub async fn fetch_taxi_vehicles() -> Result<Vec<ApiVehicle>, Box<dyn std::error::Error>> {
    let auth_username = env::var("BOLT_AUTH_USERNAME").expect("BOLT_AUTH_USERNAME must be set");
    let device_uuid = env::var("BOLT_DEVICE_UUID").expect("BOLT_DEVICE_UUID must be set");
    
    let url_params = url::FetchUrlParams::new(device_uuid.clone(), device_uuid.clone(), auth_username.replace("uid_", ""), auth_username.replace("uid_", ""));
    let url = url_params.build_url();
    
    let client = super::client::client::create_client(&auth_username, &device_uuid);
    let response: reqwest::Response = client.post(&url)
        .json(&serde_json::json!({
            "order_handle": {},
            "stage": "category_selection",
            "pickup_stop": {
                "lat": -6.7779841329255976,
                "lng": 39.223794220221301
            },
            "viewport": {
                "south_west": {
                    "lat": -6.7965161420869675,
                    "lng": 39.213106222450733
                },
                "north_east": {
                    "lng": 39.225099720060825,
                    "lat": -6.7707411152210293
                }
            },
            "destination_stops": [
                {
                    "lng": 39.215254999999999,
                    "lat": -6.7812789999999996
                }
            ],
            "payment_method": {
                "type": "default",
                "id": "cash"
            }
        }))
        .send()
        .await?;
    
    // Parse the response
    let text = response.text().await?;
    let vehicle_response: Result<VehicleResponse, serde_json::Error> = serde_json::from_str(&text);
    match vehicle_response {
        Ok(response) => {
            if let Some(data) = response.data {
                if let Some(vehicles) = data.vehicles {
                    if let Some(taxi_vehicles) = vehicles.taxi {
                        let all_vehicles: Vec<ApiVehicle> = taxi_vehicles.into_iter().flat_map(|(_k, v)| v).collect();
                        return Ok(all_vehicles);
                    }
                }
            }
            Ok(vec![])
        }
        Err(e) => {
            eprintln!("Failed to parse response as VehicleResponse: {}", e);
            Ok(vec![])
        }
    }
}

pub async fn fetch_vehicles() {
    loop {
        match fetch_taxi_vehicles().await {
            Ok(vehicles) => {
                println!("Fetched {} vehicles", vehicles.len());
                for v in &vehicles {
                    println!("ID: {}, Lat: {}, Lng: {}", v.id, v.lat, v.lng);
                }
            }
            Err(e) => eprintln!("Failed to fetch: {}", e),
        }
        tokio::time::sleep(tokio::time::Duration::from_secs(30)).await;
    }
}
