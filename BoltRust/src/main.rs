use bolt_rust::{services::run_verification, services::fetch_vehicles};
use dotenv::dotenv;

#[tokio::main]
async fn main() {
    // Load environment variables first
    dotenv().ok();
    
    // Run verification if needed
    run_verification().await;
        
    // Check if we have the required environment variables
    let auth_username = std::env::var("BOLT_AUTH_USERNAME");
    let device_uuid = std::env::var("BOLT_DEVICE_UUID");
    
    if auth_username.is_err() || device_uuid.is_err() {
        eprintln!("Missing required environment variables. Please run verification first.");
        return;
    }
    
    println!("Starting Bolt taxi vehicle fetching system...");
    println!("Auth username: {}", auth_username.unwrap());
    println!("Device UUID: {}", device_uuid.unwrap());
    
    // Start fetching vehicles
    let fetch_handle = tokio::spawn(async {
        fetch_vehicles().await;
    });
    
    fetch_handle.await.unwrap();
}
