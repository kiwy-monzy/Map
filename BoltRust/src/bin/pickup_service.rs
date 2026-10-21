use tonic::{transport::Server, Request, Response, Status};
use tonic::async_trait;
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, ACCEPT_LANGUAGE, CACHE_CONTROL, CONNECTION, HOST, USER_AGENT, AUTHORIZATION};
use serde::Deserialize;
use std::env;
use base64::Engine;

pub mod pickup_proto {
    tonic::include_proto!("pickup");
}

use pickup_proto::{
    pickup_service_server::{PickupService, PickupServiceServer},
    PickupLocationRequest,
    ListRidersResponse,
    TaxiVehicle as ProtoTaxiVehicle,
};

// API Response structures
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
    taxi: Option<std::collections::HashMap<String, Vec<ApiVehicle>>>,
}

// API vehicle structure (matches the actual API response)
#[derive(Deserialize, Debug, Clone)]
struct ApiVehicle {
    pub id: String,
    pub lat: f64,
    pub lng: f64,
    pub bearing: f64,
    pub icon_id: String,
}

// Database vehicle structure
#[derive(Clone, Debug)]
struct TaxiVehicle {
    pub id: String,
    pub lat: f64,
    pub lng: f64,
    pub bearing: f64,
    pub icon_id: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub record_id: i32,
}

async fn fetch_taxi_vehicles() -> Result<Vec<TaxiVehicle>, Box<dyn std::error::Error>> {
    let auth_username = env::var("BOLT_AUTH_USERNAME").expect("BOLT_AUTH_USERNAME must be set");
    let device_uuid = env::var("BOLT_DEVICE_UUID").expect("BOLT_DEVICE_UUID must be set");

    let token = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", auth_username, device_uuid));

    let url = format!(
        "https://user.live.boltsvc.net/mobility/search/poll?version=CI.169.1&rh_session_id={}&language=en-GB&gps_lat=-6.777984132925598&device_name=iPhone12%2C1&distinct_id=client-243864892&device_os_version=iOS18.2&gps_accuracy_m=5.0&deviceId={}&deviceType=iphone&gps_lng=39.2237942202213&brand=bolt&lat=-6.777984132925598&user_id={}&session_id={}u1735756510&gps_age=0.3730764389038086&lng=39.2237942202213",
        device_uuid,
        device_uuid,
        auth_username.replace("uid_", ""),
        auth_username.replace("uid_", "")
    );

    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("*/*"));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    headers.insert(CONNECTION, HeaderValue::from_static("keep-alive"));
    headers.insert(HOST, HeaderValue::from_static("user.live.boltsvc.net"));
    headers.insert(USER_AGENT, HeaderValue::from_static("Bolt/161195418 CFNetwork/1568.300.101 Darwin/24.2.0"));
    headers.insert(ACCEPT_LANGUAGE, HeaderValue::from_static("en-GB,en;q=0.9"));
    headers.insert(AUTHORIZATION, HeaderValue::from_str(&format!("Basic {}", token))?);

    let client = reqwest::Client::new();
    let response = client.post(&url)
        .headers(headers)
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
                        // Convert API vehicles to database vehicles
                        let mut all_vehicles = Vec::new();
                        for (_category_id, api_vehicles) in taxi_vehicles {
                            for api_vehicle in api_vehicles {
                                let db_vehicle = TaxiVehicle {
                                    id: api_vehicle.id,
                                    lat: api_vehicle.lat,
                                    lng: api_vehicle.lng,
                                    bearing: api_vehicle.bearing,
                                    icon_id: api_vehicle.icon_id,
                                    created_at: chrono::Utc::now(),
                                    updated_at: chrono::Utc::now(),
                                    record_id: 0,
                                };
                                all_vehicles.push(db_vehicle);
                            }
                        }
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

#[derive(Default)]
pub struct MyPickupService;

#[async_trait]
impl PickupService for MyPickupService {
    async fn get_vehicles_near_pickup(
        &self,
        request: Request<PickupLocationRequest>,
    ) -> Result<Response<ListRidersResponse>, Status> {
        let pickup = request.into_inner();
        println!("Received pickup location: lat={}, lng={}", pickup.lat, pickup.lng);

        // Use the fetch_taxi_vehicles function from lib.rs
        // Note: This function fetches from the Bolt API with hardcoded parameters
        // For a real implementation, you'd want to modify fetch_taxi_vehicles to accept location parameters
        match fetch_taxi_vehicles().await {
            Ok(vehicles) => {
                let vehicles_proto = vehicles.into_iter().map(|v| ProtoTaxiVehicle {
                    id: v.id,
                    lat: v.lat,
                    lng: v.lng,
                    bearing: v.bearing,
                    icon_id: v.icon_id,
                    created_at: v.created_at.to_rfc3339(),
                    updated_at: v.updated_at.to_rfc3339(),
                    record_id: v.record_id,
                }).collect::<Vec<_>>();

                println!("Found {} vehicles near pickup location", vehicles_proto.len());
                Ok(Response::new(ListRidersResponse { vehicles: vehicles_proto }))
            }
            Err(e) => {
                eprintln!("Failed to fetch vehicles: {}", e);
                Err(Status::internal("Failed to fetch vehicles"))
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Load environment variables from .env file
    dotenv::dotenv().ok();

    let addr = "127.0.0.1:50052".parse()?;
    let service = MyPickupService::default();

    println!("PickupService gRPC server starting on {}", addr);

    Server::builder()
        .add_service(PickupServiceServer::new(service))
        .serve(addr)
        .await?;

    Ok(())
}
