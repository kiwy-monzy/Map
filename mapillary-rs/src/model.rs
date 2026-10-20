//! Typed views over the Graph entities.
//!
//! The Graph API is schemaless JSON, so every accessor here returns
//! `serde_json::Value` (full payload preserved). The structs below are
//! thin, documented lenses for the fields the docs guarantee.

/// A street-level image (`/images`, `/{image_id}`).
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Image {
    /// Mapillary image id.
    pub id: String,
    /// Owning sequence id, if requested.
    pub sequence: Option<String>,
    /// Capture timestamp.
    pub captured_at: Option<String>,
    /// Raw GPS point.
    pub geometry: Option<serde_json::Value>,
    /// SfM-corrected point.
    pub computed_geometry: Option<serde_json::Value>,
    /// Thumbnail / original download URLs.
    pub thumb_256_url: Option<String>,
    /// Thumbnail / original download URLs.
    pub thumb_1024_url: Option<String>,
    /// Thumbnail / original download URLs.
    pub thumb_2048_url: Option<String>,
    /// Thumbnail / original download URLs.
    pub thumb_original_url: Option<String>,
    /// True for 360° panoramas.
    pub is_pano: Option<bool>,
}

/// An image sequence / drive (`/sequences`).
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Sequence {
    /// Sequence id.
    pub id: String,
    /// Track as GeoJSON LineString.
    pub geometry: Option<serde_json::Value>,
    /// Number of images in the sequence.
    pub image_count: Option<u64>,
}

/// A detected map feature: point object or traffic sign
/// (`/map_features`, `/{feature_id}`).
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct MapFeature {
    /// Feature id.
    pub id: String,
    /// e.g. `object--street-light`, `regulatory--stop--g1`.
    pub object_value: Option<String>,
    /// Detector/model that produced it.
    pub object_type: Option<String>,
    /// GeoJSON Point.
    pub geometry: Option<serde_json::Value>,
    /// Ids of images observing it.
    pub images: Option<Vec<String>>,
    /// First / last observation timestamps.
    pub first_seen_at: Option<String>,
    /// First / last observation timestamps.
    pub last_seen_at: Option<String>,
}

/// The authenticated user (`/me` — user token only).
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct User {
    /// User key.
    pub id: String,
    /// Login name.
    pub username: Option<String>,
}

/// Default field sets used by [`crate::MapillaryClient`] helpers.
pub mod fields {
    /// Cheap + useful image fields.
    pub const IMAGE_BASIC: &str = "id,captured_at,geometry,computed_geometry,compass_angle,is_pano,creator";
    /// Adds thumbnail URLs (heavier payloads).
    pub const IMAGE_WITH_THUMBS: &str = "id,captured_at,geometry,computed_geometry,compass_angle,is_pano,thumb_1024_url,thumb_2048_url";
    /// Map-feature fields with observation window.
    pub const FEATURE_BASIC: &str = "id,object_value,object_type,geometry,first_seen_at,last_seen_at";
}
