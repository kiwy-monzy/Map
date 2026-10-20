use std::env;
use base64::Engine;

fn main() {
    // Load environment variables
    dotenv::dotenv().ok();
    
    let auth_username = env::var("BOLT_AUTH_USERNAME").expect("BOLT_AUTH_USERNAME must be set");
    let device_uuid = env::var("BOLT_DEVICE_UUID").expect("BOLT_DEVICE_UUID must be set");
    
    let token = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", auth_username, device_uuid));
    
    let url = format!(
        "https://user.live.boltsvc.net/rides/order/getActive?language=en-GB&deviceId={}&lat=-6.7779975973957045&gps_lng=39.223795739930296&gps_lat=-6.7779975973957045&country=tz&device_name=iPhone12,1&gps_accuracy_m=3.647990219480559&user_id={}&version=CI.169.1&rh_session_id={}u1735811561&session_id={}u1735813124&deviceType=iphone&gps_age=1.7463750839233398&device_os_version=iOS18.2&lng=39.223795739930296&distinct_id=client-243864892&brand=bolt",
        device_uuid,
        auth_username.replace("uid_", ""),
        device_uuid,
        device_uuid
    );
    
    println!("=== CURL COMMAND ===");
    println!("curl -X POST '{}' \\", url);
    println!("  -H 'Accept: */*' \\");
    println!("  -H 'Cache-Control: no-cache' \\");
    println!("  -H 'Connection: keep-alive' \\");
    println!("  -H 'Host: user.live.boltsvc.net' \\");
    println!("  -H 'User-Agent: Bolt/161195418 CFNetwork/1568.300.101 Darwin/24.2.0' \\");
    println!("  -H 'Accept-Language: en-GB,en;q=0.9' \\");
    println!("  -H 'Authorization: Basic {}' \\", token);
    println!("  -H 'Content-Type: application/json' \\");
    println!("  -d '{{\"order_handle\": \"\"}}'");
    
    println!("\n=== ENVIRONMENT VARIABLES ===");
    println!("BOLT_AUTH_USERNAME: {}", auth_username);
    println!("BOLT_DEVICE_UUID: {}", device_uuid);
    println!("Base64 Token: {}", token);
}
