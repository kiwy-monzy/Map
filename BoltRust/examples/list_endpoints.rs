//! Offline end-to-end check of the endpoint catalogue – no network.
//!
//! ```sh
//! cargo run --example list_endpoints
//! ```

use bolt_rust::services::endpoints::{bolt_bases, Auth, Method, ENDPOINTS};

fn main() {
    println!("=== Bolt base URLs ({}) ===", bolt_bases().len());
    for base in bolt_bases() {
        println!("  {base}");
    }

    println!("\n=== Captured endpoints ({}) ===", ENDPOINTS.len());
    for e in ENDPOINTS {
        let auth = match e.auth {
            Auth::None => "      ",
            Auth::Basic => "basic ",
            Auth::BasicDevice => "device",
        };
        println!(
            "  [{:<6}] {:<4} {:<45} {}{}",
            auth,
            e.method.as_str(),
            e.base.trim_start_matches("https://"),
            e.path,
            if e.method == Method::Get { "  (query)" } else { "" }
        );
        println!("          {}", e.name);
    }

    println!("\n=== Order-flow only (schema, not exercised) ===");
    for e in ENDPOINTS {
        if e.path.contains("createRide") || e.path.contains("getRideOptions") || e.path.contains("getPickupData")
        {
            println!("  {:<45} {}", e.url(), e.note);
        }
    }
}
