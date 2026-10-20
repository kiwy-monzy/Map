use std::collections::HashMap;

use eframe::egui::{self, Color32, Vec2, Pos2, FontId, Rect};
use glam::{Mat4, Vec3};

use crate::buildings::TileBuildings;
use crate::mapbox::{self, MapboxClient};

pub struct AppState {
    api_key_input: String,
    camera: Camera,
    tiles: HashMap<(i32, i32, u32), TileBuildings>,
    error: Option<String>,
    center_lat: f64,
    center_lon: f64,
    zoom: u32,
    api_key_confirmed: bool,
    show_grid: bool,
    show_tile_border: bool,
    last_camera_tile: (i32, i32),
}

impl AppState {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        eprintln!("DEBUG AppState::new: start");
        // Token resolution: MAPBOX_ACCESS_TOKEN env var wins, otherwise the
        // bundled default so the app starts loading tiles immediately.
        let api_key = std::env::var("MAPBOX_ACCESS_TOKEN")
            .ok()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| mapbox::DEFAULT_ACCESS_TOKEN.to_string());
        let confirmed = !api_key.is_empty();
        eprintln!("DEBUG AppState::new: api_key_confirmed={} key_len={}", confirmed, api_key.len());
        let camera = Camera::new(-6.7924, 39.2083);
        eprintln!("DEBUG AppState::new: camera created origin=({},{}) target=({},{},{})", 
            camera.origin_lat, camera.origin_lon, camera.target.x, camera.target.y, camera.target.z);
        let (lat, lon) = camera.camera_geo();
        eprintln!("DEBUG AppState::new: camera_geo=({},{})", lat, lon);
        let mut state = Self {
            api_key_input: api_key,
            camera,
            tiles: HashMap::new(),
            error: None,
            center_lat: -6.7924,
            center_lon: 39.2083,
            zoom: 15,
            api_key_confirmed: confirmed,
            show_grid: true,
            show_tile_border: true,
            last_camera_tile: (0, 0),
        };
        if confirmed {
            eprintln!("DEBUG AppState::new: calling center_on_city and load_visible_tiles");
            state.center_on_city();
            state.load_visible_tiles();
        }
        eprintln!("DEBUG AppState::new: done");
        state
    }

    pub fn update(&mut self, ctx: &egui::Context) {
        self.draw_controls(ctx);
        self.draw_map(ctx);
    }

    fn draw_controls(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("controls").max_width(280.0).show(ctx, |ui| {
            ui.heading("Dar es Salaam 3D");
            ui.separator();

            if !self.api_key_confirmed {
                ui.label("Mapbox API Key:");
                let r = ui.add(egui::TextEdit::singleline(&mut self.api_key_input).password(true));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !self.api_key_input.is_empty() {
                    self.api_key_confirmed = true;
                    self.center_on_city();
                    self.load_visible_tiles();
                }
                ui.small("mapbox.com/account/access-tokens");
            } else {
                ui.horizontal(|ui| {
                    ui.label("Key saved");
                    if ui.small_button("X").clicked() {
                        self.api_key_confirmed = false;
                        self.tiles.clear();
                    }
                });
            }

            if self.api_key_confirmed {
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("-").clicked() {
                        self.zoom = (self.zoom - 1).max(10);
                        self.load_visible_tiles();
                    }
                    ui.monospace(format!("z{}", self.zoom));
                    if ui.button("+").clicked() {
                        self.zoom = (self.zoom + 1).min(19);
                        self.load_visible_tiles();
                    }
                });
                ui.checkbox(&mut self.show_grid, "Grid");
                ui.checkbox(&mut self.show_tile_border, "Tile borders");

                let total: usize = self.tiles.values().map(|t| t.buildings.len()).sum();
                ui.monospace(format!("Buildings: {}", total));
                ui.monospace(format!("Tiles loaded: {}", self.tiles.len()));

                if let Some(err) = &self.error {
                    ui.colored_label(Color32::RED, err);
                }
            }
        });
    }

    fn draw_map(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            let size = Vec2::new(ui.available_width(), ui.available_height());
            let (response, painter) = ui.allocate_painter(size, egui::Sense::drag());
            let rect = response.rect;
            let center_pos = rect.center();

            let shift = ui.input(|i| i.modifiers.shift);
            if response.dragged() {
                let d = response.drag_delta();
                if shift {
                    let s = self.camera.distance * 0.001;
                    let r = Vec3::new(self.camera.yaw.cos(), 0.0, -self.camera.yaw.sin());
                    let f = Vec3::new(-self.camera.yaw.sin(), 0.0, -self.camera.yaw.cos());
                    self.camera.target += r * d.x * s - f * d.y * s;
                } else {
                    self.camera.yaw += d.x * 0.005;
                    self.camera.pitch = (self.camera.pitch - d.y * 0.005).clamp(0.05, 1.48);
                }
            }
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            if scroll != 0.0 {
                self.camera.distance = (self.camera.distance * (1.0 - scroll * 0.001)).clamp(50.0, 50000.0);
            }

            let (cam_lat, cam_lon) = self.camera.camera_geo();
            let ct = mapbox::lat_lon_to_tile(cam_lat, cam_lon, self.zoom);
            if ct != self.last_camera_tile {
                self.last_camera_tile = ct;
                self.auto_load_tiles();
            }

            let aspect = rect.width() / rect.height();
            let view = Mat4::look_at_rh(self.camera.position(), self.camera.target, Vec3::Y);
            let proj = Mat4::perspective_rh(1.2, aspect, 0.1, 50000.0);
            let vp = proj * view;

            let project = |p: Vec3| -> Option<Pos2> {
                let c = vp * p.extend(1.0);
                if c.w <= 0.0 { return None; }
                Some(center_pos + Vec2::new(c.x / c.w, -c.y / c.w) * Vec2::new(rect.width() / 2.0, rect.height() / 2.0))
            };

            if self.show_grid {
                self.draw_ground(&painter, &project, rect);
            }
            if self.show_tile_border {
                self.draw_tile_borders(&painter, &project);
            }

            self.draw_buildings(&painter, &project);

            let (lat, lon) = self.camera.camera_geo();
            painter.text(rect.left_top() + Vec2::new(8.0, 8.0), egui::Align2::LEFT_TOP,
                format!("{:.5}°N  {:.5}°E  z{}", lat, lon, self.zoom),
                FontId::monospace(12.0), Color32::WHITE);
            let t: usize = self.tiles.values().map(|t| t.buildings.len()).sum();
            painter.text(rect.left_bottom() + Vec2::new(8.0, -8.0), egui::Align2::LEFT_BOTTOM,
                format!("{} buildings  {} tiles  dist {:.0}m", t, self.tiles.len(), self.camera.distance),
                FontId::monospace(11.0), Color32::from_rgba_premultiplied(200,200,200,200));
        });
    }

    fn draw_ground(&self, painter: &egui::Painter, project: &dyn Fn(Vec3) -> Option<Pos2>, _rect: Rect) {
        let step = if self.camera.distance > 5000.0 { 1000.0 } else if self.camera.distance > 1000.0 { 200.0 } else { 50.0 };
        let range = self.camera.distance * 1.5;
        let ox = (self.camera.target.x / step).floor() * step;
        let oz = (self.camera.target.z / step).floor() * step;
        let faint = Color32::from_rgba_premultiplied(60, 100, 140, 30);
        let bright = Color32::from_rgba_premultiplied(80, 140, 200, 70);

        let mut x = ox - range;
        while x < ox + range {
            let is500 = (x / step) as i64 % 5 == 0;
            let c = if is500 { bright } else { faint };
            if let (Some(a), Some(b)) = (project(Vec3::new(x, 0.0, oz - range)), project(Vec3::new(x, 0.0, oz + range))) {
                painter.line_segment([a, b], egui::Stroke::new(if is500 { 1.0 } else { 0.5 }, c));
            }
            x += step;
        }
        let mut z = oz - range;
        while z < oz + range {
            let is500 = (z / step) as i64 % 5 == 0;
            let c = if is500 { bright } else { faint };
            if let (Some(a), Some(b)) = (project(Vec3::new(ox - range, 0.0, z)), project(Vec3::new(ox + range, 0.0, z))) {
                painter.line_segment([a, b], egui::Stroke::new(if is500 { 1.0 } else { 0.5 }, c));
            }
            z += step;
        }
    }

    fn draw_tile_borders(&self, painter: &egui::Painter, project: &dyn Fn(Vec3) -> Option<Pos2>) {
        let (x_min, y_min, x_max, y_max) = self.visible_tile_range(self.zoom);
        let color = Color32::from_rgba_premultiplied(255, 180, 0, 60);
        let olat = self.camera.origin_lat;
        let olon = self.camera.origin_lon;

        for tx in x_min..=x_max {
            for ty in y_min..=y_max {
                let n = (1u32 << self.zoom) as f64;
                let lon1 = tx as f64 / n * 360.0 - 180.0;
                let lat1 = (1.0 - 2.0 * ty as f64 / n).sinh().atanh() * 180.0 / std::f64::consts::PI;
                let lon2 = (tx + 1) as f64 / n * 360.0 - 180.0;
                let lat2 = (1.0 - 2.0 * (ty + 1) as f64 / n).sinh().atanh() * 180.0 / std::f64::consts::PI;

                let (wx1, wy1) = mapbox::geo_to_world(lat1, lon1, olat, olon);
                let (wx2, wy2) = mapbox::geo_to_world(lat2, lon2, olat, olon);

                let pts = [Vec3::new(wx1, 0.0, wy1), Vec3::new(wx2, 0.0, wy1), Vec3::new(wx2, 0.0, wy2), Vec3::new(wx1, 0.0, wy2)];
                let sc: Vec<Option<Pos2>> = pts.iter().map(|p| project(*p)).collect();
                if let [Some(a), Some(b), Some(c), Some(d)] = sc.as_slice() {
                    painter.add(egui::Shape::line(vec![*a, *b, *c, *d, *a], egui::Stroke::new(0.5, color)));
                }
            }
        }
    }

    fn draw_buildings(&self, painter: &egui::Painter, project: &dyn Fn(Vec3) -> Option<Pos2>) {
        let olat = self.camera.origin_lat;
        let olon = self.camera.origin_lon;
        let cam = self.camera.position();
        let max_dist_sq = (self.camera.distance * 3.0).powi(2);

        let mut all: Vec<(Vec<Vec3>, f32)> = Vec::new();

        for tile in self.tiles.values() {
            let n = (1u32 << tile.zoom) as f64;
            let tlon1 = tile.tile_x as f64 / n * 360.0 - 180.0;
            let tlat1 = (1.0 - 2.0 * tile.tile_y as f64 / n).sinh().atan() * 180.0 / std::f64::consts::PI;
            let tlon2 = (tile.tile_x + 1) as f64 / n * 360.0 - 180.0;
            let tlat2 = (1.0 - 2.0 * (tile.tile_y + 1) as f64 / n).sinh().atan() * 180.0 / std::f64::consts::PI;
            let tw_lon = tlon2 - tlon1;
            let th_lat = tlat1 - tlat2;

            for bld in &tile.buildings {
                // Quick cull using centroid
                let centroid = bld.centroid();
                let blat = tlat1 - centroid.z as f64 * th_lat;
                let blon = tlon1 + centroid.x as f64 * tw_lon;
                let (wx, wy) = mapbox::geo_to_world(blat, blon, olat, olon);
                let bld_pos = Vec3::new(wx, 0.0, wy);
                let dist_sq = bld_pos.distance_squared(cam);
                if all.len() <= 3 {
                    eprintln!("DEBUG bld {}: centroid=({:.2},{:.2},{:.2}) geo=({:.6},{:.6}) world=({:.0},{:.0}) cam=({:.0},{:.0},{:.0}) dist={:.0} max={:.0}", 
                        bld.id, centroid.x, centroid.y, centroid.z, blat, blon, wx, wy, cam.x, cam.y, cam.z, dist_sq.sqrt(), max_dist_sq.sqrt());
                }
                if dist_sq > max_dist_sq {
                    continue;
                }

                let pts: Vec<Vec3> = bld.footprint.iter().map(|p| {
                    let blat = tlat1 - p.z as f64 * th_lat;
                    let blon = tlon1 + p.x as f64 * tw_lon;
                    let (wx, wy) = mapbox::geo_to_world(blat, blon, olat, olon);
                    Vec3::new(wx, 0.0, wy)
                }).collect();

                all.push((pts.clone(), bld.height));
                if all.len() <= 3 {
                    eprintln!("DEBUG bld {}: h={} pts={} centroid=({:.2},{:.2},{:.2}) cam_dist={:.0}", 
                        bld.id, bld.height, pts.len(), centroid.x, centroid.y, centroid.z, 
                        Vec3::new(wx, 0.0, wy).distance(cam));
                }
            }
        }
        eprintln!("DEBUG: {} buildings passed cull", all.len());

        // Sort back-to-front
        all.sort_by(|(a, _), (b, _)| {
            let ca = a.iter().fold(Vec3::ZERO, |s, p| s + *p) / a.len() as f32;
            let cb = b.iter().fold(Vec3::ZERO, |s, p| s + *p) / b.len() as f32;
            cb.distance_squared(cam).partial_cmp(&ca.distance_squared(cam)).unwrap_or(std::cmp::Ordering::Equal)
        });

        for (pts, height) in &all {
            if pts.len() < 3 { continue; }
            let h = height.max(1.0);

            let top: Vec<Pos2> = pts.iter().filter_map(|p| project(Vec3::new(p.x, h, p.z))).collect();
            if top.len() >= 3 {
                painter.add(egui::Shape::convex_polygon(
                    top, Color32::from_rgb(160, 200, 240),
                    egui::Stroke::new(0.5, Color32::from_rgb(100, 130, 160)),
                ));
            }

            for i in 0..pts.len() {
                let p1 = pts[i];
                let p2 = pts[(i + 1) % pts.len()];
                if let (Some(a), Some(b), Some(c), Some(d)) = (
                    project(Vec3::new(p1.x, 0.0, p1.z)),
                    project(Vec3::new(p2.x, 0.0, p2.z)),
                    project(Vec3::new(p1.x, h, p1.z)),
                    project(Vec3::new(p2.x, h, p2.z)),
                ) {
                    let s = if i % 2 == 0 { 150 } else { 130 };
                    painter.add(egui::Shape::convex_polygon(
                        vec![a, b, d, c],
                        Color32::from_rgb(s, s + 20, s + 40),
                        egui::Stroke::new(0.3, Color32::from_rgb(80, 100, 120)),
                    ));
                }
            }
        }
    }

    fn auto_load_tiles(&mut self) {
        if !self.api_key_confirmed { return; }
        let (x_min, y_min, x_max, y_max) = self.visible_tile_range(self.zoom);
        let mut to_load = Vec::new();
        for tx in x_min..=x_max {
            for ty in y_min..=y_max {
                let k = (tx, ty, self.zoom);
                if !self.tiles.contains_key(&k) { to_load.push(k); }
            }
        }
        if !to_load.is_empty() { self.load_tiles(&to_load); }
    }

    fn load_visible_tiles(&mut self) {
        if !self.api_key_confirmed { return; }
        self.center_on_city();
        let (lat, lon) = self.camera.camera_geo();
        let (cx, cy) = mapbox::lat_lon_to_tile(lat, lon, self.zoom);
        let _ = std::fs::write("debug_load_tiles.txt", 
            format!("load_visible_tiles: cam_geo=({:.5},{:.5}) center_tile=({}, {}) zoom={}\n", lat, lon, cx, cy, self.zoom));
        let (x_min, y_min, x_max, y_max) = self.visible_tile_range(self.zoom);
        let mut v = Vec::new();
        for tx in x_min..=x_max {
            for ty in y_min..=y_max {
                v.push((tx, ty, self.zoom));
            }
        }
        self.load_tiles(&v);
    }

    fn load_tiles(&mut self, keys: &[(i32, i32, u32)]) {
        let client = MapboxClient::new(self.api_key_input.clone());
        self.error = None;
        for &(tx, ty, tz) in keys {
            if self.tiles.contains_key(&(tx, ty, tz)) { continue; }
            eprintln!("DEBUG fetching tile: z={} x={} y={}", tz, tx, ty);
            match client.fetch_vector_tile(tz, tx, ty) {
                Ok(data) => match crate::mvt::parse_tile(&data, tx, ty, tz) {
                    Ok(tile) => { 
                        eprintln!("DEBUG loaded tile: z={} x={} y={} buildings={}", tz, tx, ty, tile.buildings.len());
                        self.tiles.insert((tx, ty, tz), tile); 
                    }
                    Err(e) => self.error = Some(format!("Parse {}/{}/{}: {}", tz, tx, ty, e)),
                },
                Err(e) => self.error = Some(format!("Fetch {}/{}/{}: {}", tz, tx, ty, e)),
            }
        }
    }

    fn center_on_city(&mut self) {
        self.camera.target = Vec3::ZERO;
        self.camera.origin_lat = self.center_lat;
        self.camera.origin_lon = self.center_lon;
        let (lat, lon) = self.camera.camera_geo();
        eprintln!("DEBUG center_on_city: origin=({},{}) camera_geo=({},{})", self.center_lat, self.center_lon, lat, lon);
    }

    fn visible_tile_range(&self, zoom: u32) -> (i32, i32, i32, i32) {
        let (lat, lon) = self.camera.camera_geo();
        let (cx, cy) = mapbox::lat_lon_to_tile(lat, lon, zoom);
        let ts = 40075016.686 / (1u32 << zoom) as f64;
        let r = (self.camera.distance as f64 / ts * 1.5) as i32 + 2;
        let result = (cx - r, cy - r, cx + r, cy + r);
        let _ = std::fs::write("debug_visible_range.txt", 
            format!("visible_tile_range: cam_geo=({:.5},{:.5}) center=({}, {}) range x={}..{} y={}..{}\n", 
                lat, lon, cx, cy, result.0, result.2, result.1, result.3));
        result
    }
}

struct Camera {
    yaw: f32,
    pitch: f32,
    distance: f32,
    target: Vec3,
    origin_lat: f64,
    origin_lon: f64,
}

impl Camera {
    fn new(lat: f64, lon: f64) -> Self {
        Self { yaw: 0.0, pitch: 1.0, distance: 2000.0, target: Vec3::ZERO, origin_lat: lat, origin_lon: lon }
    }
    fn position(&self) -> Vec3 {
        let x = self.distance * self.pitch.sin() * self.yaw.cos();
        let y = self.distance * self.pitch.cos();
        let z = self.distance * self.pitch.sin() * self.yaw.sin();
        self.target + Vec3::new(x, y, z)
    }
    fn camera_geo(&self) -> (f64, f64) {
        let result = mapbox::world_to_geo(self.target.x, self.target.z, self.origin_lat, self.origin_lon);
        // Write to file for debugging
        let _ = std::fs::write("debug_camera_geo.txt", 
            format!("camera_geo: target=({:.2},{:.2},{:.2}) origin=({},{}) -> geo=({:.5},{:.5})\n", 
                self.target.x, self.target.y, self.target.z, self.origin_lat, self.origin_lon, result.0, result.1));
        result
    }
}

impl eframe::App for AppState {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.update(ctx);
    }
}
