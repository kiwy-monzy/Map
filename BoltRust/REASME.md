diesel setup
echo DATABASE_URL=taxi.db > .env
diesel migration run



# Run the pickup service (listens on port 50052)
cargo run --bin pickup_service

# Test it with the client (in another terminal)
cargo run --bin pickup_client