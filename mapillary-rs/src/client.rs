//! Blocking client: one handle for Graph metadata + tile downloads.
//!
//! Auth rule (per docs): Graph calls carry `Authorization: OAuth <token>`
//! (user token preferred, client token works for public reads); tile
//! downloads carry the **client** token as `?access_token=`.

use crate::auth::{ClientToken, UserToken};
use crate::error::{Error, Result};
use crate::tiles::{Tile, Tileset};

/// Graph metadata root.
pub const GRAPH_API: &str = "https://graph.mapillary.com";
/// Vector-tile root.
pub const TILES_API: &str = "https://tiles.mapillary.com";

/// Blocking Mapillary client. Holds both token slots; user token is optional.
#[derive(Debug, Clone)]
pub struct MapillaryClient {
    http: crate::http::Client,
    client_token: ClientToken,
    user_token: Option<UserToken>,
}

impl MapillaryClient {
    /// Build with a dashboard client token. Fails fast on empty tokens.
    pub fn new(client_token: impl Into<String>) -> Result<Self> {
        Ok(Self {
            http: crate::http::Client::builder()
                .timeout(std::time::Duration::from_secs(60))
                .user_agent("mapillary-rs/0.1.0")
                .build()?,
            client_token: ClientToken::new(client_token)?,
            user_token: None,
        })
    }

    /// Attach (or replace) the OAuth2 user token. Returns `self` for chaining.
    pub fn with_user_token(mut self, token: UserToken) -> Self {
        self.user_token = Some(token);
        self
    }

    /// Raw token used for `?access_token=` tile URLs.
    pub fn client_token(&self) -> &str {
        self.client_token.expose()
    }

    /// Token sent on Graph calls: user token when present, else client token.
    fn graph_token(&self) -> &str {
        self.user_token
            .as_ref()
            .map(|t| t.expose())
            .unwrap_or_else(|| self.client_token.expose())
    }

    /// Expose the inner HTTP handle (needed by [`crate::auth`] token flows).
    pub fn http(&self) -> &crate::http::Client {
        &self.http
    }

    // ------------------------------------------------------------------ Graph

    /// Raw `GET {GRAPH}/{path}?{query}` with the auth header. JSON expected.
    pub fn graph_get(&self, path: &str, query: &[(&str, &str)]) -> Result<serde_json::Value> {
        let resp = self
            .http
            .get(format!("{GRAPH_API}/{path}"))
            .header("Authorization", format!("OAuth {}", self.graph_token()))
            .query(query)
            .send()?;
        check_response(resp)?.json().map_err(Error::Http)
    }

    /// `GET /me` — **user token required** (client tokens 400 here by design).
    pub fn me(&self) -> Result<serde_json::Value> {
        if self.user_token.is_none() {
            return Err(Error::InvalidParam {
                param: "user_token",
                reason: "/me needs an OAuth user token; attach one with with_user_token()".into(),
            });
        }
        self.graph_get("me", &[("fields", "id,username")])
    }

    /// Fetch any object by id (`{image_id}`, `{feature_id}`, `{user_id}`, …).
    pub fn fetch_object(&self, id: &str, fields: &str) -> Result<serde_json::Value> {
        self.graph_get(id, &[("fields", fields)])
    }

    /// Search images in `west,south,east,north`.
    ///
    /// NOTE: as of testing, `/images` bbox search often answers
    /// `500 "reduce the amount of data"` even for tiny boxes. Prefer
    /// [`MapillaryClient::coverage_in_bbox`] (tiles) to enumerate, then
    /// [`MapillaryClient::fetch_object`] per id.
    pub fn images_search(
        &self,
        bbox: (f64, f64, f64, f64),
        fields: &str,
        limit: u32,
    ) -> Result<serde_json::Value> {
        let bbox = format!("{},{},{},{}", bbox.0, bbox.1, bbox.2, bbox.3);
        let limit = limit.to_string();
        self.graph_get(
            "images",
            &[("bbox", bbox.as_str()), ("fields", fields), ("limit", limit.as_str())],
        )
    }

    /// Search map features. `bbox` area must be < 0.01 deg².
    /// `object_values` accepts wildcards, comma-separated.
    pub fn map_features_search(
        &self,
        bbox: (f64, f64, f64, f64),
        object_values: Option<&str>,
        fields: &str,
        limit: u32,
    ) -> Result<serde_json::Value> {
        let bbox = format!("{},{},{},{}", bbox.0, bbox.1, bbox.2, bbox.3);
        let limit = limit.to_string();
        let mut q = vec![("bbox", bbox.as_str()), ("fields", fields), ("limit", limit.as_str())];
        if let Some(values) = object_values {
            q.push(("object_values", values));
        }
        self.graph_get("map_features", &q)
    }

    // ------------------------------------------------------------------ Tiles

    /// Tile download URL (client token in query — the documented way).
    pub fn tile_url(&self, tileset: Tileset, tile: &Tile) -> String {
        format!(
            "{TILES_API}/maps/vtp/{tileset}/2/{z}/{x}/{y}?access_token={token}",
            z = tile.z,
            x = tile.x,
            y = tile.y,
            token = self.client_token()
        )
    }

    /// Download one raw `.pbf` tile.
    pub fn fetch_tile(&self, tileset: Tileset, tile: &Tile) -> Result<Vec<u8>> {
        let resp = self.http.get(self.tile_url(tileset, tile)).send()?;
        Ok(check_response(resp)?.bytes()?.to_vec())
    }

    /// Download + decode every z14 tile in a bbox, merged into one
    /// GeoJSON `FeatureCollection`. `layer` filters to one MVT layer
    /// (e.g. `"image"`, `"point"`, `"traffic_sign"`); `None` keeps all.
    /// `keep` optionally filters on a tag, e.g. `("value", &["object--street-light"])`.
    pub fn tileset_in_bbox(
        &self,
        tileset: Tileset,
        bbox: (f64, f64, f64, f64),
        layer: Option<&str>,
        keep: Option<(&str, &[&str])>,
    ) -> Result<serde_json::Value> {
        let tiles = crate::tiles::tiles_for_bbox(bbox.0, bbox.1, bbox.2, bbox.3, 14);
        let mut merged = Vec::new();
        for tile in &tiles {
            let bytes = self.fetch_tile(tileset, tile)?;
            let fc = crate::tiles::tile_bytes_to_geojson(&bytes, tile)?;
            for feat in fc["features"].as_array().cloned().unwrap_or_default() {
                let props = &feat["properties"];
                if let Some(want_layer) = layer {
                    if props["_layer"].as_str() != Some(want_layer) {
                        continue;
                    }
                }
                if let Some((tag, values)) = keep {
                    let got = props[tag].as_str().unwrap_or("");
                    if !values.contains(&got) {
                        continue;
                    }
                }
                // Clip to the exact bbox (tiles are coarse).
                if let Some(geom) = point_of(&feat) {
                    if geom.0 < bbox.0 || geom.0 > bbox.2 || geom.1 < bbox.1 || geom.1 > bbox.3 {
                        continue;
                    }
                }
                merged.push(feat);
            }
        }
        Ok(serde_json::json!({"type": "FeatureCollection", "features": merged}))
    }

    /// Coverage (`mly1_public`, layer `image`) in a bbox — the robust way
    /// to enumerate images while `/images` search is flaky.
    pub fn coverage_in_bbox(&self, bbox: (f64, f64, f64, f64)) -> Result<serde_json::Value> {
        self.tileset_in_bbox(Tileset::Coverage, bbox, Some("image"), None)
    }

    // ------------------------------------------------------------------ Assets

    /// Root of the on-disk store (`<crate>/assets/` by convention).
    /// Creates `<root>/{raw_tiles,geojson,images,meta}` on first use.
    pub fn ensure_assets(root: &std::path::Path) -> Result<AssetDirs> {
        AssetDirs::ensure(root)
    }
}

/// First coordinate of Point / first point of LineString — used for bbox clip.
fn point_of(feat: &serde_json::Value) -> Option<(f64, f64)> {
    let coords = feat["geometry"]["coordinates"].as_array()?;
    let first = match feat["geometry"]["type"].as_str()? {
        "Point" => coords.as_slice(),
        _ => coords.first()?.as_array()?,
    };
    Some((first.first()?.as_f64()?, first.get(1)?.as_f64()?))
}

/// Validated response or [`Error::Api`] with the body preserved.
pub fn check_response(resp: crate::http::Response) -> Result<crate::http::Response> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }
    let body = resp.text().unwrap_or_else(|_| "<unreadable body>".into());
    Err(Error::Api { status, body })
}

/// The four asset drawers + helpers to write into them.
#[derive(Debug, Clone)]
pub struct AssetDirs {
    /// Raw downloaded `.pbf` tiles: `{tileset}/z14_{x}_{y}.pbf`.
    pub raw_tiles: std::path::PathBuf,
    /// Decoded/merged `.geojson` results.
    pub geojson: std::path::PathBuf,
    /// Downloaded image files (thumbnails / originals).
    pub images: std::path::PathBuf,
    /// Raw Graph JSON payloads (`images.json`, `features.json`, …).
    pub meta: std::path::PathBuf,
}

impl AssetDirs {
    /// Create the tree under `root` (usually `<crate>/assets`).
    pub fn ensure(root: &std::path::Path) -> Result<Self> {
        let dirs = Self {
            raw_tiles: root.join("raw_tiles"),
            geojson: root.join("geojson"),
            images: root.join("images"),
            meta: root.join("meta"),
        };
        for d in [&dirs.raw_tiles, &dirs.geojson, &dirs.images, &dirs.meta] {
            std::fs::create_dir_all(d)?;
        }
        Ok(dirs)
    }

    /// Write pretty JSON into `meta/` (or any drawer).
    pub fn write_json(
        &self,
        dir: &std::path::Path,
        name: &str,
        value: &serde_json::Value,
    ) -> Result<std::path::PathBuf> {
        let path = dir.join(name);
        std::fs::write(&path, serde_json::to_string_pretty(value)?)?;
        Ok(path)
    }
}
