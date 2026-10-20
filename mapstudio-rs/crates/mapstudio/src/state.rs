//! Editor state: the scene, the two cameras (2D plan + 3D orbit), the active
//! tool, in-progress drawing and the raster-tile cache.

use std::collections::HashMap;

use mapkit::mercator::{self, TileStyle};
use mapkit::model::Road;
use mapkit::parcel::Parcel;
use mapkit::sinza;
use mapkit::tiles::TileClient;

use crate::tiles_ui::TileTextures;

/// The drawing tools, in toolbar order (mirrors `mapkit::toolbar`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Road,
    Railway,
    Bridge,
    Parcel,
    Ground,
    Bulldoze,
    Measure,
}

impl Tool {
    pub fn label(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Road => "Road",
            Tool::Railway => "Railway",
            Tool::Bridge => "Bridge",
            Tool::Parcel => "Parcel",
            Tool::Ground => "Ground",
            Tool::Bulldoze => "Bulldoze",
            Tool::Measure => "Measure",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Tool::Select => "🖐",
            Tool::Road => "🛣",
            Tool::Railway => "🚆",
            Tool::Bridge => "🌉",
            Tool::Parcel => "▦",
            Tool::Ground => "🌳",
            Tool::Bulldoze => "✖",
            Tool::Measure => "📏",
        }
    }

    pub const ALL: [Tool; 8] = [
        Tool::Select,
        Tool::Road,
        Tool::Railway,
        Tool::Bridge,
        Tool::Parcel,
        Tool::Ground,
        Tool::Bulldoze,
        Tool::Measure,
    ];

    pub fn tip(self) -> &'static str {
        match self {
            Tool::Select => "Pan the map, pick things, drag the world.",
            Tool::Road => "Click road points. Enter / double-click to finish, Esc to cancel.",
            Tool::Railway => "Lay track — click points; the way's lanes are rails.",
            Tool::Bridge => "Click two stations along a road to raise a bridge over that span.",
            Tool::Parcel => "Click property-line corners. Enter to close the parcel.",
            Tool::Ground => "Click an outline for ground cover — water, grass, paved…",
            Tool::Bulldoze => "Click a road / parcel / ground area to delete it.",
            Tool::Measure => "Click two points to measure the distance.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Plan2D,
    View3D,
}

/// What is being clicked out right now.
#[derive(Debug, Clone, Default)]
pub struct Draft {
    pub points: Vec<[f64; 2]>,
}

pub struct StudioState {
    pub scene: mapkit::scene::MapScene,
    /// Which extracted building ids are selected/highlighted (osm ids).
    pub selected_osm: Option<u64>,

    pub tool: Tool,
    pub view: ViewMode,

    // ── 2D plan camera ───
    /// world centre shown at the screen centre, metres.
    pub plan_center: [f64; 2],
    /// pixels per metre.
    pub plan_scale: f64,

    // ── 3D orbit camera ───
    pub cam_yaw: f32,
    pub cam_pitch: f32,
    pub cam_distance: f32,
    pub cam_target: glam::Vec3,

    pub draft: Draft,
    pub measure: Option<([f64; 2], [f64; 2])>,
    pub status: String,

    // map reference
    pub tile_style: TileStyle,
    pub tile_zoom: u32,
    pub show_tiles: bool,
    pub show_buildings: bool,
    pub show_osm_roads: bool,
    pub show_grid: bool,

    // drawing settings
    pub road_width: f64,
    pub road_lanes: u32,
    pub road_surface: mapkit::model::RoadSurface,
    pub parcel_label: String,

    pub client: Option<TileClient>,
    pub error: String,
}

impl StudioState {
    pub fn new() -> Self {
        let token = std::env::var("MAPBOX_ACCESS_TOKEN")
            .ok()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| mapkit::mercator::DEFAULT_ACCESS_TOKEN.to_string());
        let cache = std::env::var("MAPTILE_CACHE").unwrap_or_else(|_| "tilecache".to_string());

        let scene = sinza::sinza_demo_scene();
        // Start with a tiny extraction already in? No — the app fetches on demand.
        Self {
            scene,
            selected_osm: None,
            tool: Tool::Select,
            view: ViewMode::Plan2D,
            plan_center: [0.0, 0.0],
            plan_scale: 1.4,
            cam_yaw: 0.65,
            cam_pitch: 0.95,
            cam_distance: 1500.0,
            cam_target: glam::Vec3::ZERO,
            draft: Draft::default(),
            measure: None,
            status: "Sinza Ward loaded. Pan with drag · zoom with wheel · pick a tool on the left.".into(),
            tile_style: TileStyle::Osm,
            tile_zoom: 15,
            show_tiles: true,
            show_buildings: true,
            show_osm_roads: true,
            show_grid: false,
            road_width: 10.0,
            road_lanes: 2,
            road_surface: mapkit::model::RoadSurface::Asphalt,
            parcel_label: "Plot".to_string(),
            client: Some(TileClient::new(token, cache)),
            error: String::new(),
        }
    }

    pub fn world_to_geo(&self, p: [f64; 2]) -> (f64, f64) {
        mercator::world_to_geo(p[0], p[1], self.scene.origin_lat, self.scene.origin_lon)
    }

    pub fn begin_extraction(&mut self, radius: i32) {
        // Blocking fetch is fine at demo scale (9 tiles ≈ 1.5 s); the UI
        // survives because extraction happens on tool action, not per frame.
        let Some(client) = self.client.as_ref() else { return };
        let (cx, cy) = mercator::lat_lon_to_tile(
            self.scene.origin_lat,
            self.scene.origin_lon,
            self.tile_zoom,
        );
        let mut ex = mapkit::mvt::ExtractedMap::default();
        let mut fetched = 0;
        for dx in -radius..=radius {
            for dy in -radius..=radius {
                match client.fetch_vector(
                    self.tile_zoom,
                    cx + dx,
                    cy + dy,
                    self.scene.origin_lat,
                    self.scene.origin_lon,
                    &mut ex,
                ) {
                    Ok(()) => fetched += 1,
                    Err(e) => self.error = format!("tile {},{}: {e}", cx + dx, cy + dy),
                }
            }
        }
        let before = self.scene.extracted.buildings.len();
        self.scene.merge_extraction(&ex);
        self.status = format!(
            "Extracted {fetched} tiles → {} buildings (+{}), {} OSM roads, {} ground areas",
            self.scene.extracted.buildings.len(),
            self.scene.extracted.buildings.len() - before,
            ex.roads.len(),
            ex.ground.len(),
        );
    }

    /// Fetch + decode rasters for the current 5×5 block (app caches textures).
    pub fn ensure_tile_textures(&mut self, ctx: &egui::Context, textures: &mut TileTextures) {
        let Some(client) = self.client.clone() else { return };
        if !self.show_tiles || self.tile_style == TileStyle::None {
            return;
        }
        let (bx, by) = mercator::lat_lon_to_tile(self.scene.origin_lat, self.scene.origin_lon, self.tile_zoom);
        let r = 2;
        let mut wanted: HashMap<(u32, i32, i32), ()> = HashMap::new();
        for dx in -r..=r {
            for dy in -r..=r {
                let key = (self.tile_zoom, bx + dx, by + dy);
                wanted.insert(key, ());
                if textures.contains(key) {
                    continue;
                }
                if let Ok(img) = client.fetch_raster(self.tile_style, self.tile_zoom, bx + dx, by + dy) {
                    let (w0, w1) = mercator::tile_bounds(bx + dx, by + dy, self.tile_zoom, self.scene.origin_lat, self.scene.origin_lon);
                    textures.insert(ctx, key, img, w0, w1);
                }
            }
        }
        textures.retain(&wanted);
    }

    pub fn commit_draft_as_road(&mut self) {
        if self.draft.points.len() < 2 {
            return;
        }
        let mut road = Road::with_points(self.draft.points.clone(), self.road_width);
        road.lane_count = self.road_lanes;
        road.surface = self.road_surface;
        if self.tool == Tool::Railway {
            road.kind = mapkit::model::WayKind::Railway;
            road.lane_count = 1;
            road.show_arrows = false;
            road.edge_lines = false;
            road.surface = mapkit::model::RoadSurface::Gravel;
        }
        self.scene.roads.push(road);
        self.draft.points.clear();
        self.status = format!("{} drawn.", self.tool.label());
    }

    pub fn commit_draft_as_parcel(&mut self) {
        if self.draft.points.len() < 3 {
            return;
        }
        let mut parcel = Parcel::new(self.draft.points.clone(), self.parcel_label.clone());
        parcel.reference = format!("PL-{:03}", self.scene.parcels.len() + 1);
        self.scene.parcels.push(parcel);
        self.draft.points.clear();
        self.status = "Property line closed.".into();
    }

    pub fn commit_draft_as_ground(&mut self) {
        if self.draft.points.len() < 3 {
            return;
        }
        let cover = mapkit::ground::GroundCover::Grass;
        self.scene.ground.push(mapkit::ground::GroundArea::new(self.draft.points.clone(), cover));
        self.draft.points.clear();
        self.status = "Ground cover drawn.".into();
    }

    pub fn cancel_draft(&mut self) {
        self.draft.points.clear();
    }
}
