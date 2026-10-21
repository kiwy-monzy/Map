use tonic::Request;

pub mod pickup_proto {
    tonic::include_proto!("pickup");
}

use pickup_proto::{pickup_service_client::PickupServiceClient, PickupLocationRequest};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Connect to the pickup service
    let channel = tonic::transport::Channel::from_static("http://127.0.0.1:50052")
        .connect()
        .await?;

    let mut client = PickupServiceClient::new(channel);

    // Create a pickup location request (using default/example coordinates)
    let request = Request::new(PickupLocationRequest {
        lat: -6.777984132925598,
        lng: 39.2237942202213,
    });

    // Call the service
    let response = client.get_vehicles_near_pickup(request).await?;
    let vehicles = response.into_inner().vehicles;

    println!("Found {} vehicles near pickup location:", vehicles.len());
    for vehicle in vehicles.iter().take(5) { // Show first 5 vehicles
        println!("  Vehicle ID: {}, Location: ({}, {}), Bearing: {}, Icon: {}",
                vehicle.id, vehicle.lat, vehicle.lng, vehicle.bearing, vehicle.icon_id);
    }

    if vehicles.len() > 5 {
        println!("  ... and {} more vehicles", vehicles.len() - 5);
    }

    Ok(())
}
