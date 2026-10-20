use anyhow::Result;

// Include generated protobuf types
pub mod proto {
    pub mod common {
        include!(concat!(env!("OUT_DIR"), "/common.rs"));
    }
    pub mod live_feed {
        include!(concat!(env!("OUT_DIR"), "/live_feed.rs"));
    }
    pub mod top_flights {
        include!(concat!(env!("OUT_DIR"), "/top_flights.rs"));
    }
    pub mod health {
        include!(concat!(env!("OUT_DIR"), "/health.rs"));
    }
    pub mod flight_details {
        include!(concat!(env!("OUT_DIR"), "/flight_details.rs"));
    }
    pub mod follow_flight {
        include!(concat!(env!("OUT_DIR"), "/follow_flight.rs"));
    }
    pub mod historic_trail {
        include!(concat!(env!("OUT_DIR"), "/historic_trail.rs"));
    }
    pub mod live_flight_status {
        include!(concat!(env!("OUT_DIR"), "/live_flight_status.rs"));
    }
    pub mod live_trail {
        include!(concat!(env!("OUT_DIR"), "/live_trail.rs"));
    }
    pub mod nearest_flights {
        include!(concat!(env!("OUT_DIR"), "/nearest_flights.rs"));
    }
    pub mod playback_flight {
        include!(concat!(env!("OUT_DIR"), "/playback_flight.rs"));
    }
    pub mod fetch_search_index {
        include!(concat!(env!("OUT_DIR"), "/fetch_search_index.rs"));
    }
}

pub mod client;
pub mod models;
pub mod search;
pub mod airport_models;
pub mod airport_client;
pub mod airport_db;

pub use client::FlightRadar24Client;
pub use models::FlightInfo;
pub use search::{FlightSearcher, FlightStats, TanzaniaActivity};
pub use airport_models::*;
pub use airport_client::*;
pub use airport_db::*;

// Re-export proto types with module prefixes to avoid conflicts
pub use proto::live_feed::{
    LiveFeedRequest, LiveFeedResponse, LocationBoundaries, VisibilitySettings,
    Filter, AirlineFilter, AirlineFilterType, AirportFilter, AirportFilterType,
    PlaybackRequest, PlaybackResponse,
};
pub use proto::common::{
    Flight, RestrictionVisibility, Service, TrafficType, DataSource, Icon, Status,
    ExtraFlightInfo, Route as FlightRoute, EmsInfo, Stats,
};
pub use proto::top_flights::{TopFlightsRequest, TopFlightsResponse};
pub use proto::health::{Ping as HealthPing, Pong as HealthPong};
pub use proto::flight_details::{FlightDetailsRequest, FlightDetailsResponse};
pub use proto::follow_flight::{FollowFlightRequest, FollowFlightResponse};
pub use proto::historic_trail::{HistoricTrailRequest, HistoricTrailResponse};
pub use proto::live_flight_status::{LiveFlightsStatusRequest, LiveFlightsStatusResponse};
pub use proto::live_trail::{LiveTrailRequest, LiveTrailResponse};
pub use proto::nearest_flights::{NearestFlightsRequest, NearestFlightsResponse, Geolocation, NearbyFlight};
pub use proto::playback_flight::{PlaybackFlightRequest, PlaybackFlightResponse};
pub use proto::fetch_search_index::{FetchSearchIndexRequest, FetchSearchIndexResponse};

#[derive(Debug, Clone)]
pub struct Config {
    pub base_url: String,
    pub timeout_seconds: u64,
    pub user_agent: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            base_url: "https://data-feed.flightradar24.com/fr24.feed.api.v1.Feed".to_string(),
            timeout_seconds: 30,
            user_agent: "flightradar24-rust/0.1.0".to_string(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum FlightRadarError {
    #[error("HTTP error: {0}")]
    HttpError(#[from] reqwest::Error),

    #[error("Protocol buffer error: {0}")]
    ProtobufError(#[from] prost::DecodeError),

    #[error("Invalid response: {0}")]
    InvalidResponse(String),

    #[error("No flights found")]
    NoFlightsFound,

    #[error("Rate limited")]
    RateLimited,
}

pub type FlightResult<T> = Result<T, FlightRadarError>;
