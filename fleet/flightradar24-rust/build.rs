fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Use the vendored protoc binary so a system protoc isn't required.
    if let Ok(protoc) = protoc_bin_vendored::protoc_bin_path() {
        std::env::set_var("PROTOC", protoc);
    }
    prost_build::compile_protos(
        &[
            "protos/common.proto",
            "protos/live_feed.proto",
            "protos/top_flights.proto",
            "protos/health.proto",
            "protos/flight_details.proto",
            "protos/follow_flight.proto",
            "protos/historic_trail.proto",
            "protos/live_flight_status.proto",
            "protos/live_trail.proto",
            "protos/nearest_flights.proto",
            "protos/playback_flight.proto",
            "protos/fetch_search_index.proto",
        ],
        &["protos/"],
    )?;
    Ok(())
}
