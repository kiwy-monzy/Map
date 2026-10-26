//! HTTP client for the WME Descartes Features API (read-only, rate-limited).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::error::Result;
use crate::geo::{expand, tile_bbox, Bbox};
use crate::model::FeaturesResponse;

const UA: &str = "waze-rs/0.1 (polite per-tile map reader)";
const DEFAULT_MIN_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Debug)]
pub struct WazeClient {
    agent: ureq::Agent,
    base: String,
    env: String,
    min_interval: Duration,
    last_request: Mutex<Option<Instant>>,
}

impl Default for WazeClient {
    fn default() -> Self {
        Self::new()
    }
}

impl WazeClient {
    /// Client for the Rest-of-World editor (`row-Descartes`).
    pub fn new() -> Self {
        Self::with_env("row")
    }

    /// `env` is the WME server prefix: `row`, `usa`, `il`, …
    pub fn with_env(env: &str) -> Self {
        Self {
            agent: ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(30))
                .build(),
            base: "https://www.waze.com".to_string(),
            env: env.to_string(),
            min_interval: DEFAULT_MIN_INTERVAL,
            last_request: Mutex::new(None),
        }
    }

    /// Minimum gap between HTTP calls (politeness / rate-limit safety).
    pub fn set_min_interval(&mut self, d: Duration) -> &mut Self {
        self.min_interval = d;
        self
    }

    fn polite_wait(&self) {
        let mut last = self.last_request.lock().unwrap();
        if let Some(t) = *last {
            let elapsed = t.elapsed();
            if elapsed < self.min_interval {
                std::thread::sleep(self.min_interval - elapsed);
            }
        }
        *last = Some(Instant::now());
    }

    /// Build the Features URL for a bbox.
    pub fn features_url(&self, bbox: &Bbox, road_types: &[u16], zoom: u8) -> String {
        let rts = road_types
            .iter()
            .map(|t| t.to_string())
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{}/{}-Descartes/app/Features?bbox={:.6},{:.6},{:.6},{:.6}\
             &language=en&v=2&apiV2=true&mapComments=true&roadTypes={}\
             &venueLevel=4&venueFilter=1,1,1,0&sandbox=true&requestUUID={}\
             &zoomLevel={}",
            self.base,
            self.env,
            bbox.west,
            bbox.south,
            bbox.east,
            bbox.north,
            rts,
            uuid::Uuid::new_v4(),
            zoom
        )
    }

    /// Fetch all features inside a lat/lon bbox.
    pub fn features_bbox(
        &self,
        bbox: &Bbox,
        road_types: &[u16],
        zoom: u8,
    ) -> Result<FeaturesResponse> {
        self.polite_wait();
        let url = self.features_url(bbox, road_types, zoom);
        let resp = self
            .agent
            .get(&url)
            .set("User-Agent", UA)
            .set("Accept", "*/*")
            .call()?
            .into_json::<FeaturesResponse>()?;
        Ok(resp)
    }

    /// Fetch all features for one XYZ Web-Mercator tile.
    ///
    /// `margin_deg` pads the bbox (use ~0.001–0.005 so bordering geometry is
    /// not clipped). Zoom is clamped to [`crate::MAX_USEFUL_ZOOM`].
    pub fn features_tile(
        &self,
        z: u8,
        x: u32,
        y: u32,
        road_types: &[u16],
        margin_deg: f64,
    ) -> Result<FeaturesResponse> {
        let bbox = expand(tile_bbox(z, x, y), margin_deg);
        let zoom = z.min(crate::MAX_USEFUL_ZOOM);
        self.features_bbox(&bbox, road_types, zoom)
    }
}
