use crate::FleetVehicle;
use bolt::types::Session;
use bolt::vehicle::Vehicle;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoltSession {
    pub session: Session,
    pub verified: bool,
}

/// One discovered vehicle/icon kind, accumulated across every poll so we build
/// up the full catalogue of Bolt `icon_id`s "in the world".
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct IconRecord {
    /// Display name (known mapping, or prettified category).
    pub vehicle_type: String,
    /// Raw category group key seen in the poll response.
    pub category: String,
    /// Local icon filename used to render it (falls back to "basic").
    pub icon_name: String,
    /// Whether this id is in our hardcoded known table.
    pub known: bool,
    /// How many times we've seen this id.
    pub count: u64,
}

pub struct BoltService {
    session: Option<BoltSession>,
    client: reqwest::Client,
    /// Directory for persisted state (session + icon registry). None = no disk.
    data_dir: Option<PathBuf>,
    /// In-memory icon registry, keyed by `icon_id`, persisted to disk.
    icon_registry: Mutex<HashMap<String, IconRecord>>,
}

impl BoltService {
    pub fn new() -> Self {
        Self {
            session: None,
            client: reqwest::Client::new(),
            data_dir: None,
            icon_registry: Mutex::new(HashMap::new()),
        }
    }

    /// Construct with a persistence directory, restoring any saved session and
    /// icon registry from disk so the user stays logged in across restarts.
    pub fn with_data_dir(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        let session = std::fs::read_to_string(dir.join("bolt-session.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<BoltSession>(&s).ok())
            .filter(|s| s.verified);
        let icon_registry = std::fs::read_to_string(dir.join("bolt-icons.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<HashMap<String, IconRecord>>(&s).ok())
            .unwrap_or_default();
        Self {
            session,
            client: reqwest::Client::new(),
            data_dir: Some(dir),
            icon_registry: Mutex::new(icon_registry),
        }
    }

    fn persist_session(&self) {
        if let (Some(dir), Some(sess)) = (&self.data_dir, &self.session) {
            if let Ok(json) = serde_json::to_string_pretty(sess) {
                let _ = std::fs::write(dir.join("bolt-session.json"), json);
            }
        }
    }

    fn persist_registry(&self) {
        if let Some(dir) = &self.data_dir {
            if let Ok(reg) = self.icon_registry.lock() {
                if let Ok(json) = serde_json::to_string_pretty(&*reg) {
                    let _ = std::fs::write(dir.join("bolt-icons.json"), json);
                }
            }
        }
    }

    fn icon_dir(&self) -> Option<PathBuf> {
        self.data_dir.as_ref().map(|d| d.join("icons"))
    }

    pub async fn start_verification(
        &mut self,
        phone: &str,
        device_uuid: &str,
        lat: f64,
        lng: f64,
        country_iso2: &str,
        timezone: &str,
        channel: &str,
    ) -> Result<(), String> {
        match bolt::client::start_verification(
            &self.client,
            phone,
            device_uuid,
            lat,
            lng,
            country_iso2,
            timezone,
            channel,
        )
        .await
        {
            Ok(session_response) => {
                self.session = Some(BoltSession {
                    session: session_response,
                    verified: false,
                });
                Ok(())
            }
            Err(e) => Err(format!("{e}")),
        }
    }

    pub async fn confirm_verification(
        &mut self,
        _phone: &str,
        code: &str,
        lat: f64,
        lng: f64,
        country_iso2: &str,
        timezone: &str,
    ) -> Result<BoltSession, String> {
        let session = self
            .session
            .as_ref()
            .ok_or("Not logged in")?
            .session
            .clone();
        match bolt::client::confirm_verification(
            &self.client,
            &session,
            code,
            lat,
            lng,
            country_iso2,
            timezone,
        )
        .await
        {
            Ok(session_response) => {
                let bolt_session = BoltSession {
                    session: session_response,
                    verified: true,
                };
                self.session = Some(bolt_session.clone());
                self.persist_session();
                Ok(bolt_session)
            }
            Err(e) => Err(format!("{e}")),
        }
    }

    pub async fn fetch_vehicles(
        &self,
        lat: f64,
        lng: f64,
        zoom: u8,
    ) -> Result<Vec<FleetVehicle>, String> {
        let session = self
            .session
            .as_ref()
            .ok_or("Not logged in")?
            .session
            .clone();
        let half = (360.0 / 2_f64.powi((zoom.max(8).min(18)) as i32) * 0.9).clamp(0.006, 0.045);
        let view = bolt::BoltMapView {
            center_lat: lat,
            center_lng: lng,
            sw_lat: lat - half,
            sw_lng: lng - half,
            ne_lat: lat + half,
            ne_lng: lng + half,
        };
        match bolt::client::fetch_vehicles(&session, &view).await {
            Ok(vehicles) => {
                self.ensure_icon_assets(&vehicles).await;
                let mapped: Vec<FleetVehicle> = vehicles
                    .into_iter()
                    .map(|v: Vehicle| self.map_vehicle(v))
                    .collect();
                // Persist any newly discovered icon ids to disk.
                self.persist_registry();
                Ok(mapped)
            }
            Err(e) => Err(format!("{e}")),
        }
    }

    pub async fn search_locations(
        &self,
        search_string: &str,
        lat: f64,
        lng: f64,
        country_iso2: &str,
    ) -> Result<serde_json::Value, String> {
        let session = self
            .session
            .as_ref()
            .ok_or("Not logged in")?
            .session
            .clone();
        bolt::client::search_locations(&session, search_string, lat, lng, country_iso2)
            .await
            .map_err(|e| format!("{e}"))
    }

    pub async fn address_details(
        &self,
        place_id: &str,
        source: &str,
        lat: f64,
        lng: f64,
        country_iso2: &str,
    ) -> Result<serde_json::Value, String> {
        let session = self
            .session
            .as_ref()
            .ok_or("Not logged in")?
            .session
            .clone();
        bolt::client::address_details(&session, place_id, source, lat, lng, country_iso2)
            .await
            .map_err(|e| format!("{e}"))
    }

    pub async fn ride_options(
        &self,
        pickup: serde_json::Value,
        destination: serde_json::Value,
        country_iso2: &str,
        timezone: &str,
    ) -> Result<serde_json::Value, String> {
        let session = self
            .session
            .as_ref()
            .ok_or("Not logged in")?
            .session
            .clone();
        bolt::client::ride_options(&session, pickup, destination, country_iso2, timezone)
            .await
            .map_err(|e| format!("{e}"))
    }

    /// One-shot estimate: fetch ride options, normalise them into typed
    /// categories (name + price + eta + icon url), and merge in any richer
    /// pricing from `getPickupData`. Returns categories ready for the UI.
    pub async fn ride_categories(
        &self,
        pickup: serde_json::Value,
        destination: serde_json::Value,
        country_iso2: &str,
        timezone: &str,
    ) -> Result<Vec<bolt::RideCategory>, String> {
        let session = self
            .session
            .as_ref()
            .ok_or("Not logged in")?
            .session
            .clone();

        let options = bolt::client::ride_options(
            &session,
            pickup.clone(),
            destination.clone(),
            country_iso2,
            timezone,
        )
        .await
        .map_err(|e| format!("{e}"))?;
        let mut cats = bolt::parse_categories(&options);

        // If options carried no pricing, ask getPickupData (no category_id =>
        // all categories) and merge prices/icons by id.
        let needs_price = cats.iter().all(|c| c.price_text.is_none());
        if cats.is_empty() || needs_price {
            if let Ok(pickup_data) = bolt::client::pickup_data(
                &session,
                pickup,
                destination,
                None,
                country_iso2,
                timezone,
            )
            .await
            {
                let priced = bolt::parse_categories(&pickup_data);
                if cats.is_empty() {
                    cats = priced;
                } else {
                    for p in priced {
                        if let Some(c) = cats.iter_mut().find(|c| c.id == p.id || c.name == p.name)
                        {
                            if c.price_text.is_none() {
                                c.price_text = p.price_text;
                                c.price_min = p.price_min;
                                c.price_max = p.price_max;
                                c.currency = c.currency.take().or(p.currency);
                            }
                            if c.icon_url.is_none() {
                                c.icon_url = p.icon_url;
                            }
                            if c.eta_text.is_none() {
                                c.eta_text = p.eta_text;
                                c.eta_seconds = p.eta_seconds;
                            }
                        }
                    }
                }
            }
        }
        Ok(cats)
    }

    pub async fn estimate_price(
        &self,
        pickup: serde_json::Value,
        destination: serde_json::Value,
        category_id: Option<String>,
        country_iso2: &str,
        timezone: &str,
    ) -> Result<serde_json::Value, String> {
        let session = self
            .session
            .as_ref()
            .ok_or("Not logged in")?
            .session
            .clone();
        bolt::client::pickup_data(
            &session,
            pickup,
            destination,
            category_id,
            country_iso2,
            timezone,
        )
        .await
        .map_err(|e| format!("{e}"))
    }

    async fn ensure_icon_assets(&self, vehicles: &[Vehicle]) {
        let Some(dir) = self.icon_dir() else { return };
        let _ = std::fs::create_dir_all(&dir);
        for v in vehicles {
            if bolt::vehicle::get_icon_filename_opt(&v.icon_id).is_some() {
                continue;
            }
            let png_path = dir.join(format!("{}.png", sanitize_icon_id(&v.icon_id)));
            let svg_path = dir.join(format!("{}.svg", sanitize_icon_id(&v.icon_id)));
            if png_path.exists() || svg_path.exists() {
                continue;
            }
            if self.try_download_icon(&v.icon_id, &png_path).await.is_err() {
                let label = bolt::vehicle::prettify_category(&v.category);
                let svg = generated_icon_svg(&v.icon_id, &label);
                let _ = std::fs::write(svg_path, svg);
            }
        }
    }

    async fn try_download_icon(&self, icon_id: &str, path: &std::path::Path) -> Result<(), ()> {
        let candidates = [
            format!("https://static.bolt.eu/vehicle-icons/{icon_id}.png"),
            format!("https://user.live.boltsvc.net/assets/vehicle-icons/{icon_id}.png"),
            format!("https://bolt.eu/static/vehicle-icons/{icon_id}.png"),
        ];
        for url in candidates {
            let Ok(resp) = self.client.get(url).send().await else {
                continue;
            };
            if !resp.status().is_success() {
                continue;
            }
            let Ok(bytes) = resp.bytes().await else {
                continue;
            };
            if bytes.len() < 128 {
                continue;
            }
            if std::fs::write(path, &bytes).is_ok() {
                return Ok(());
            }
        }
        Err(())
    }

    /// Map a raw Bolt vehicle to a `FleetVehicle`, resolving the display type and
    /// icon. Unknown `icon_id`s fall back to the (prettified) category name and
    /// the generic "basic" icon, and every id seen is recorded in the registry
    /// so we accumulate the catalogue of all vehicle ids in the world.
    fn map_vehicle(&self, v: Vehicle) -> FleetVehicle {
        let known_type = bolt::vehicle::get_vehicle_type_opt(&v.icon_id);
        let known_icon = bolt::vehicle::get_icon_filename_opt(&v.icon_id);
        let known = known_type.is_some() || known_icon.is_some();

        // Display name: known mapping → else prettified category → else "Vehicle".
        let vehicle_type = known_type
            .map(|s| s.to_string())
            .unwrap_or_else(|| bolt::vehicle::prettify_category(&v.category));
        // Icon: known mapping → else generic so a marker still draws.
        let icon_name = known_icon.unwrap_or("basic");

        // Record / update the registry entry for this icon id.
        if let Ok(mut reg) = self.icon_registry.lock() {
            let entry = reg.entry(v.icon_id.clone()).or_default();
            entry.vehicle_type = vehicle_type.clone();
            entry.category = v.category.clone();
            entry.icon_name = icon_name.to_string();
            entry.known = known;
            entry.count = entry.count.saturating_add(1);
        }

        let icon_b64 = self.icon_data_uri(&v.icon_id, icon_name);

        FleetVehicle {
            id: v.id.clone(),
            name: Some(vehicle_type.clone()),
            category: "bolt".into(),
            sub_category: Some(if v.category.is_empty() {
                icon_name.to_string()
            } else {
                v.category.clone()
            }),
            lat: v.lat,
            lng: v.lng,
            heading: Some(v.bearing),
            speed_kn: None,
            altitude: None,
            callsign: None,
            eta: None,
            icon: Some(icon_name.to_string()),
            icon_url: icon_b64,
            vehicle_type: Some(vehicle_type),
            destination: None,
            flag: None,
            on_ground: Some(true),
            length_m: None,
            width_m: None,
            heading_deg: Some(v.bearing),
            course_deg: None,
            ship_type: None,
            gt_shiptype: None,
            color: Some("#34D186".to_string()),
        }
    }

    pub fn is_logged_in(&self) -> bool {
        self.session.as_ref().map_or(false, |s| s.verified)
    }

    fn icon_data_uri(&self, icon_id: &str, icon_name: &str) -> Option<String> {
        if let Some(bytes) = bolt::icons::get_icon_base64(icon_name) {
            return Some(format!("data:image/png;base64,{}", base64_encode(&bytes)));
        }
        let dir = self.icon_dir()?;
        let safe = sanitize_icon_id(icon_id);
        let png = dir.join(format!("{safe}.png"));
        if let Ok(bytes) = std::fs::read(png) {
            return Some(format!("data:image/png;base64,{}", base64_encode(&bytes)));
        }
        let svg = dir.join(format!("{safe}.svg"));
        if let Ok(bytes) = std::fs::read(svg) {
            return Some(format!(
                "data:image/svg+xml;base64,{}",
                base64_encode(&bytes)
            ));
        }
        None
    }
}

fn sanitize_icon_id(icon_id: &str) -> String {
    icon_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect::<String>()
}

fn generated_icon_svg(icon_id: &str, label: &str) -> String {
    let initials: String = label
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_ascii_uppercase();
    let text = if initials.is_empty() {
        "B".to_string()
    } else {
        initials
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">
<rect width="64" height="64" rx="16" fill="#34D186"/>
<path d="M32 8l18 24h-9v17H23V32h-9L32 8z" fill="#102018" opacity=".18"/>
<text x="32" y="39" font-family="Arial, sans-serif" font-size="18" font-weight="700" fill="#ffffff" text-anchor="middle">{}</text>
<text x="32" y="54" font-family="Arial, sans-serif" font-size="8" fill="#ffffff" opacity=".85" text-anchor="middle">{}</text>
</svg>"##,
        text, icon_id
    )
}

fn base64_encode(data: &[u8]) -> String {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        result.push(CHARS[((triple >> 18) & 0x3F) as usize] as char);
        result.push(CHARS[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            result.push(CHARS[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            result.push('=');
        }
        if chunk.len() > 2 {
            result.push(CHARS[(triple & 0x3F) as usize] as char);
        } else {
            result.push('=');
        }
    }
    result
}
