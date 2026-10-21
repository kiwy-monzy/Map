//! Parses every captured response body into its typed model.
//!
//! ```sh
//! cargo run --example parse_fixtures
//! ```
//!
//! Nothing here opens a socket – it only proves the schemas in
//! `bolt_rust::services::models` match the Quantumult X capture.

use bolt_rust::services::models::*;
use bolt_rust::services::ApiResponse;

fn load<T: serde::de::DeserializeOwned>(name: &str) -> ApiResponse<T> {
    let path = format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name);
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str::<ApiResponse<T>>(&raw)
        .unwrap_or_else(|e| panic!("{name} does not match its schema: {e}"))
}

fn ok<'a, T>(name: &str, env: &'a ApiResponse<T>) -> &'a T {
    assert!(env.is_ok(), "{name}: {}", env.message);
    env.data.as_ref().unwrap_or_else(|| panic!("{name}: empty data"))
}

fn main() {
    // ---------------------------------------------------------------- auth
    let env = load::<AppStateData>("app_state.json");
    let d = ok("app_state", &env);
    println!("=== appState/get/v1 ===");
    println!("  logged in  : {}", d.is_logged_in());
    println!("  auth user  : {:?}", d.auth_username());
    println!("  timezone   : {:?}", d.tz_name);
    println!(
        "  mqtt url   : {:?}",
        d.location_config.as_ref().and_then(|l| l.mqtt_url())
    );
    println!(
        "  home rows  : {}",
        d.home_screen_content.as_ref().map_or(0, |h| h.sections_content.len())
    );

    let env = load::<VerificationStartData>("verification_start.json");
    let d = ok("verification_start", &env);
    println!("\n=== verification/start/v2 ===");
    println!(
        "  phone      : {:?}",
        d.normalised_phone_number.as_deref().unwrap_or("-")
    );
    println!(
        "  channels   : {:?}",
        d.phone_verification_config
            .as_ref()
            .map(|c| c.channels.iter().filter_map(|c| c.id.clone()).collect::<Vec<_>>())
    );
    println!("  state      : {:?}", d.login_state.as_ref().and_then(|l| l.kind.clone()));

    let env = load::<VerificationConfirmData>("verification_confirm.json");
    let d = ok("verification_confirm", &env);
    println!("\n=== verification/confirm/v3 ===");
    println!("  type       : {:?}", d.kind);
    println!(
        "  auth user  : {:?}",
        d.auth.as_ref().and_then(|a| a.auth_username.clone())
    );
    println!(
        "  rider      : {:?} {:?}",
        d.auth.as_ref().and_then(|a| a.first_name.clone()),
        d.auth.as_ref().and_then(|a| a.last_name.clone())
    );

    // ---------------------------------------------------------------- geo
    let env = load::<ReverseGeocodeData>("reverse_geocode.json");
    let d = ok("reverse_geocode", &env);
    println!("\n=== rides/search/reverseGeocode ===");
    println!(
        "  address    : {:?}",
        d.full_address.as_deref().unwrap_or(d.address.as_deref().unwrap_or("-"))
    );
    println!("  provider   : {:?} ({:?})", d.provider, d.place_id);
    println!(
        "  components : {:?}",
        d.address_components
            .as_ref()
            .map(|c| format!("{:?} {:?}", c.street_number, c.street_name))
    );

    let env = load::<SuggestionsData>("suggestions.json");
    let d = ok("suggestions", &env);
    println!("\n=== search/getDropoffSuggestions ===");
    for s in &d.suggestions {
        let pos = match (s.lat, s.lng) {
            (Some(la), Some(ln)) => format!("({ln:.5},{la:.5})"),
            _ => "(no coords – place_id only)".to_string(),
        };
        println!(
            "  {:<28} {:<42} {} [{}]",
            s.address_name.as_deref().unwrap_or("-"),
            s.place_id.as_deref().unwrap_or("-"),
            pos,
            s.source.as_deref().unwrap_or("-")
        );
    }

    // ---------------------------------------------------------------- quote
    let env = load::<PickupDataData>("pickup_data.json");
    let d = ok("pickup_data", &env);
    println!("\n=== gateway/v1/getPickupData ===");
    println!(
        "  address    : {:?}",
        d.address.as_ref().and_then(|a| a.full_address.clone())
    );
    println!("  spots      : {}", d.locations.len());
    println!(
        "  token      : {:?}",
        d.order_data.as_ref().and_then(|o| o.search_token.clone())
    );
    println!(
        "  lock hash  : {:?}",
        d.order_data.as_ref().and_then(|o| o.price_lock_hash.clone())
    );
    if let Some(ui) = &d.ui_data {
        println!(
            "  ui         : {:?} / {:?} / {:?}",
            ui.title_html, ui.description_html, ui.price_html
        );
    }

    let env = load::<RideOptionsData>("ride_options.json");
    let d = ok("ride_options", &env);
    println!("\n=== rides/search/getRideOptions ===");
    println!("  city       : {:?}", d.city);
    let cats = d.taxi_categories();
    println!("  categories : {}", cats.len());
    if let Some(route) = d.route() {
        println!(
            "  route[\"0\"] : {} legs, {} pts, {:.2} km",
            route.segments.len(),
            route.point_count(),
            route.length_m() / 1000.0
        );
    }

    // ---------------------------------------------------------------- live
    let env = load::<VehiclesData>("vehicles.json");
    let d = ok("vehicles", &env);
    println!("\n=== mobility/search/poll ===");
    println!("  vehicles   : {}", d.all_taxi_vehicles().len());
    println!("  poll every : {:?} s", d.poll_interval_sec);
    if let Some(cd) = &d.category_details {
        if let Some(taxi) = cd.get("taxi") {
            for (id, meta) in taxi {
                println!(
                    "    {:<5} {:<20} {}",
                    id,
                    meta.name.as_deref().unwrap_or("-"),
                    meta.group.as_deref().unwrap_or("-")
                );
            }
        }
    }

    let env = load::<CreateRideData>("create_ride.json");
    let d = ok("create_ride", &env);
    println!("\n=== client/v1/createRide/ ===");
    println!(
        "  order      : {:?}",
        d.order_handle.as_ref().and_then(|o| o.order_id)
    );
    println!(
        "  ui         : {:?}",
        d.active_order_ui.as_ref().and_then(|u| u.title.clone())
    );

    let env = load::<PollingData>("polling.json");
    let d = ok("polling", &env);
    println!("\n=== polling/v1/rider/ ===");
    println!("  state      : {:?}", d.state);
    println!(
        "  driver pos : ({:?}, {:?}) bearing {:?}",
        d.lat, d.lng, d.bearing
    );
    println!(
        "  eta        : {:?} s to client",
        d.seconds_till_arrive_to_client
    );
    println!(
        "  pickup     : ({:?}, {:?})",
        d.toLat, d.toLng
    );
    println!("  route segs : {}", d.route.len());

    let env = load::<OrderDetailsData>("order_details.json");
    let d = ok("order_details", &env);
    println!("\n=== rides/order/getActive ===");
    println!(
        "  state      : {:?}  active={}",
        d.state,
        d.is_active()
    );
    if let Some(p) = &d.pickup_stop {
        println!("  pickup     : {:?}", p.address);
    }
    for s in &d.destination_stops {
        println!("  drop-off   : {:?}", s.address);
    }
    println!("  distance   : {:?} m", d.distance_m());
    println!(
        "  driver     : {:?} / {:?}",
        d.driver_summary.as_ref().and_then(|x| x.name.clone()),
        d.driver_summary
            .as_ref()
            .and_then(|x| x.car_details.as_ref().and_then(|c| c.car_reg_number.clone()))
    );
    println!(
        "  upfront    : {:?} (promo {:?})",
        d.upfront_price_str, d.promotion_upfront_price_str
    );
    println!(
        "  payment    : {:?} {:?}",
        d.payment_method_type, d.payment_method_id
    );

    // ---------------------------------------------------------------- side
    let env = load::<HistoryData>("history.json");
    let d = ok("history", &env);
    println!("\n=== mobility/history/list ===");
    for r in d.rides() {
        println!(
            "  {} | {} | {}",
            r.primary_title_html.as_deref().unwrap_or("-"),
            r.primary_subtitle_html.as_deref().unwrap_or("-"),
            r.primary_description_html.as_deref().unwrap_or("completed")
        );
    }

    let env = load::<ActiveChatsData>("active_chat.json");
    let d = ok("active_chat", &env);
    println!("\n=== comms/chat/getActive ===");
    for c in &d.active_chats {
        println!(
            "  {:?} / {:?} / status={:?}",
            c.title, c.description, c.chat_status
        );
        if let Some(f) = &d.active_chats.first().and_then(|c| c.features.as_ref()) {
            println!("    message limit: {:?}", f.message_length_limit);
        }
    }

    let env = load::<ModalsData>("modals.json");
    let d = ok("modals", &env);
    println!("\n=== comms/modal/list ===");
    println!("  count      : {:?}", d.modal_count);
    for m in &d.modals {
        println!("  {:?} id={:?}", m.kind, m.modal_id);
    }

    let env = load::<CampaignData>("campaigns.json");
    let d = ok("campaigns", &env);
    println!("\n=== campaigns/code/list/v2 ===");
    for c in &d.codes {
        println!(
            "  {:<24} {:<8} {:<12} {:?}",
            c.code.as_deref().unwrap_or("-"),
            c.status.as_deref().unwrap_or("-"),
            c.status_description.as_deref().unwrap_or("-"),
            c.title
        );
    }
    println!("  active     : {:?}", d.active_codes());

    println!("\nall {} fixtures matched their schemas.", 15);
}
