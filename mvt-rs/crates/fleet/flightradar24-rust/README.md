# FlightRadar24 Rust Client

A high-performance FlightRadar24 client written in Rust with async/await, providing real-time flight tracking capabilities.

## 🚀 Features

- **High Performance**: Built with Rust's async/await for optimal performance
- **Real-time Data**: Access to FlightRadar24's live flight data
- **Multiple Search Options**: Search by airline, callsign, airport, or destination
- **Web Server**: RESTful API with Axum framework
- **Command Line Tools**: Multiple binary applications for different use cases
- **Type Safety**: Full protobuf integration with compile-time type checking
- **Error Handling**: Comprehensive error handling with proper error types

## 📦 Installation

### Prerequisites

- Rust 1.70+ 
- Protocol Buffers compiler (protoc)

### Build

```bash
# Clone the repository
git clone <repository-url>
cd flightradar24-rust

# Build the project
cargo build --release

# Run tests
cargo test
```

## 🛠️ Usage

### Web Server

Start the web server:

```bash
cargo run --bin server
```

The server will start on `http://localhost:8081` with the following endpoints:

- `GET /` - Web interface
- `GET /api/health` - Health check
- `GET /api/flights/live` - Live flights
- `GET /api/flights/top/:limit` - Top flights
- `GET /api/flights/search?airline=ATC` - Search flights
- `GET /api/flights/callsign/:callsign` - Find specific flight
- `GET /api/tanzania/activity` - Tanzania flight activity
- `GET /api/dar/:direction` - Dar es Salaam flights (outbound/inbound)
- `GET /api/moroni` - Flights to Moroni

### Command Line Tools

#### Search Air Tanzania Flights
```bash
cargo run --bin search_atc
```

#### Search Dar es Salaam Flights
```bash
cargo run --bin search_dar
```

#### Search Moroni Flights
```bash
cargo run --bin search_moroni
```

#### Find Specific Flight
```bash
cargo run --bin find_flight -- ATC210
cargo run --bin find_flight -- KQ456
```

## 🏗️ Architecture

### Core Components

- **Client**: HTTP client for FlightRadar24 API
- **Models**: Protobuf-generated types and display models
- **Search**: High-level search functionality
- **Server**: Axum-based web server
- **Binaries**: Command-line applications

### Key Features

- **Async HTTP Client**: Uses reqwest for efficient HTTP requests
- **Protobuf Support**: Full integration with FlightRadar24's protobuf API
- **Error Handling**: Comprehensive error types and handling
- **Logging**: Structured logging with tracing
- **Type Safety**: Full Rust type system benefits

## 📊 API Examples

### Search for Air Tanzania Flights

```bash
curl "http://localhost:8081/api/flights/airline/ATC"
```

### Find Flight by Callsign

```bash
curl "http://localhost:8081/api/flights/callsign/ATC210"
```

### Get Tanzania Flight Activity

```bash
curl "http://localhost:8081/api/tanzania/activity"
```

### Search Dar es Salaam Outbound Flights

```bash
curl "http://localhost:8081/api/dar/outbound"
```

## 🔧 Configuration

The client uses default configuration but can be customized:

```rust
use flightradar24_rust::{Config, FlightRadar24Client};

let config = Config {
    base_url: "https://data-feed.flightradar24.com/fr24.feed.api.v1.Feed".to_string(),
    timeout_seconds: 30,
    user_agent: "my-app/1.0".to_string(),
};

let client = FlightRadar24Client::with_config(config);
```

## 📝 Examples

### Basic Flight Search

```rust
use flightradar24_rust::FlightSearcher;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let searcher = FlightSearcher::new();
    
    // Search for Air Tanzania flights
    let flights = searcher.search_air_tanzania().await?;
    println!("Found {} flights", flights.len());
    
    Ok(())
}
```

### Advanced Search with Filters

```rust
use flightradar24_rust::{FlightRadar24Client, AirportFilterType};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let client = FlightRadar24Client::new();
    
    // Search for outbound flights from Dar es Salaam
    let flights = client.search_by_airport("DAR", AirportFilterType::Outbound).await?;
    
    for flight in flights {
        println!("{} {} -> {}", flight.callsign, flight.origin, flight.destination);
    }
    
    Ok(())
}
```

## 🌍 Performance Benefits vs Go Version

| Feature | Go Version | Rust Version |
|---------|------------|--------------|
| Memory Safety | Manual | ✅ Guaranteed |
| Performance | Good | ✅ Excellent |
| Concurrency | Goroutines | ✅ Async/Tokio |
| Type Safety | Runtime | ✅ Compile-time |
| Error Handling | Multiple returns | ✅ Result types |
| Zero-cost Abstractions | ❌ | ✅ Yes |
| Package Management | go.mod | ✅ Cargo |

## 🤝 Contributing

1. Fork the repository
2. Create a feature branch
3. Make your changes
4. Add tests
5. Submit a pull request

## 📄 License

This project is licensed under the MIT License - see the LICENSE file for details.

## 🙏 Acknowledgments

- FlightRadar24 for the API access
- Rust community for excellent libraries
- Protocol Buffers team for serialization format

## 📞 Support

For issues and questions:
- Create an issue on GitHub
- Check the documentation
- Review the examples
