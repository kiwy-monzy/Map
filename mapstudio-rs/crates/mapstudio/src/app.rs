//! MapMap Studio — the app shell: toolbar, plan view, 3D view, sidebars.

use egui::{Color32, Pos2, Rect, Shape, Stroke, Vec2};

use mapkit::draw::road3d::draw_road_3d;
use mapkit::draw::Render3D;
use mapkit::mercator::{self, TileStyle};
use mapkit::model::Bridge;

use crate::render2d::{self, PlanCam};
use crate::render3d::{self, OrbitCam};
use crate::state::{StudioState, Tool, ViewMode};
use crate::tiles_ui::TileTextures;

pub struct StudioApp {
    pub state: StudioState,
    pub textures: TileTextures,
}

impl StudioApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            state: StudioState::new(),
            textures: TileTextures::default(),
        }
    }

}

impl eframe::App for StudioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.left_panel(ctx);
        self.right_panel(ctx);
        self.central(ctx);
    }
}

impl StudioApp {
    // ── left: tools ──────────────────────────────────────────────────────
    fn left_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("tools").resizable(false).show(ctx, |ui| {
            ui.heading("MapMap Studio");
            ui.small("roads · bridges · railways · parcels");
            ui.separator();

            ui.label(egui::RichText::new("VIEW").strong());
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(self.state.view == ViewMode::Plan2D, "2D Plan")
                    .clicked()
                {
                    self.state.view = ViewMode::Plan2D;
                }
                if ui
                    .selectable_label(self.state.view == ViewMode::View3D, "3D View")
                    .clicked()
                {
                    self.state.view = ViewMode::View3D;
                }
            });

            ui.add_space(6.0);
            ui.label(egui::RichText::new("TOOLS").strong());
            for tool in Tool::ALL {
                let btn = ui.add(
                    egui::Button::new(format!("{} {}", tool.icon(), tool.label()))
                        .selected(self.state.tool == tool)
                        .min_size(Vec2::new(ui.available_width(), 26.0)),
                );
                if btn.clicked() {
                    self.state.tool = tool;
                    self.state.cancel_draft();
                    self.state.status = tool.tip().to_string();
                }
                btn.on_hover_text(tool.tip());
            }

            ui.add_space(8.0);
            ui.separator();
            ui.label(egui::RichText::new("MAP REFERENCE").strong());
            ui.checkbox(&mut self.state.show_tiles, "Tile basemap (shiftable)");
            egui::ComboBox::from_label("style")
                .selected_text(self.state.tile_style.label())
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.state.tile_style, TileStyle::Osm, "OSM");
                    ui.selectable_value(
                        &mut self.state.tile_style,
                        TileStyle::MapboxStreets,
                        "Mapbox Streets",
                    );
                    ui.selectable_value(
                        &mut self.state.tile_style,
                        TileStyle::MapboxSatellite,
                        "Mapbox Satellite",
                    );
                    ui.selectable_value(&mut self.state.tile_style, TileStyle::None, "None");
                });
            ui.horizontal(|ui| {
                ui.label("tile z");
                if ui.button("-").clicked() && self.state.tile_zoom > 13 {
                    self.state.tile_zoom -= 1;
                }
                ui.monospace(format!("{}", self.state.tile_zoom));
                if ui.button("+").clicked() && self.state.tile_zoom < 18 {
                    self.state.tile_zoom += 1;
                }
            });
            if ui.button("Refresh tiles").clicked() {
                self.state.ensure_tile_textures(ctx, &mut self.textures);
            }

            ui.add_space(6.0);
            ui.separator();
            ui.label(egui::RichText::new("EXTRACTION").strong());
            ui.small("Pull buildings + roads of a place out of Mapbox vector tiles.");
            if ui.button("Extract Sinza 3×3").clicked() {
                self.state.begin_extraction(1);
                self.state.ensure_tile_textures(ctx, &mut self.textures);
            }
            if ui.button("Extract wider 5×5").clicked() {
                self.state.begin_extraction(2);
                self.state.ensure_tile_textures(ctx, &mut self.textures);
            }
            ui.checkbox(&mut self.state.show_buildings, "Show extracted buildings");
            ui.checkbox(&mut self.state.show_osm_roads, "Show OSM roads");
        });
    }

    // ── right: properties ────────────────────────────────────────────────
    fn right_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("props").resizable(false).show(ctx, |ui| {
            ui.heading(egui::RichText::new(self.state.tool.label()).strong());
            ui.small(self.state.tool.tip());
            ui.separator();

            match self.state.tool {
                Tool::Road | Tool::Railway => {
                    ui.add(egui::Slider::new(&mut self.state.road_width, 3.0..=30.0).text("width m"));
                    ui.add(egui::Slider::new(&mut self.state.road_lanes, 1..=6).text("lanes"));
                    egui::ComboBox::from_label("surface")
                        .selected_text(self.state.road_surface.label())
                        .show_ui(ui, |ui| {
                            for s in mapkit::model::RoadSurface::ALL {
                                ui.selectable_value(&mut self.state.road_surface, s, s.label());
                            }
                        });
                }
                Tool::Bridge => {
                    ui.small("Click two points ALONG a drawn road: the road between them rises onto a deck with pylons, cables and piers.");
                    if ui.button("Undo last bridge").clicked() {
                        if let Some(road) = self.state.scene.roads.last_mut() {
                            road.bridges.pop();
                        }
                    }
                }
                Tool::Parcel => {
                    ui.label("Parcel label:");
                    ui.text_edit_singleline(&mut self.state.parcel_label);
                }
                Tool::Ground => {
                    ui.small("Click an outline; Enter closes it and fills it with the cover.");
                    egui::ComboBox::from_label("cover")
                        .selected_text("Grass")
                        .show_ui(ui, |_ui| {});
                }
                Tool::Measure => {
                    if let Some((a, b)) = self.state.measure {
                        let d = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
                        ui.monospace(format!("{d:.1} m"));
                        let (lat, lon) = self.state.world_to_geo(b);
                        ui.small(format!("end {lat:.5}, {lon:.5}"));
                    }
                }
                _ => {}
            }

            ui.add_space(8.0);
            ui.separator();
            ui.label(egui::RichText::new("SCENE").strong());
            ui.monospace(format!("{}", self.state.scene.name));
            ui.monospace(format!("drawn ways: {}", self.state.scene.roads.len()));
            ui.monospace(format!("parcels: {}", self.scene_parcel_count()));
            ui.monospace(format!("ground: {}", self.scene_ground_count()));
            ui.monospace(format!(
                "buildings: {}",
                self.state.scene.extracted.buildings.len()
            ));
            ui.monospace(format!("OSM roads: {}", self.state.scene.extracted.roads.len()));

            let (lat, lon) = self.state.world_to_geo(self.state.plan_center);
            ui.small(format!("{lat:.5}, {lon:.5}"));

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Save JSON").clicked() {
                    match self.state.scene.save_json("scene.json") {
                        Ok(()) => self.state.status = "Saved scene.json".into(),
                        Err(e) => self.state.error = format!("save: {e}"),
                    }
                }
                if ui.button("Load").clicked() {
                    match mapkit::scene::MapScene::load_json("scene.json") {
                        Ok(scene) => {
                            self.state.scene = scene;
                            self.state.status = "Loaded scene.json".into();
                        }
                        Err(e) => self.state.error = format!("load: {e}"),
                    }
                }
            });
            if ui.button("Export GeoJSON").clicked() {
                match self.state.scene.save_geojson("scene.geojson") {
                    Ok(()) => self.state.status = "Saved scene.geojson".into(),
                    Err(e) => self.state.error = format!("export: {e}"),
                }
            }

            if !self.state.error.is_empty() {
                ui.colored_label(Color32::RED, &self.state.error);
            }
        });
    }

    fn scene_parcel_count(&self) -> usize {
        self.state.scene.parcels.len()
    }

    fn scene_ground_count(&self) -> usize {
        self.state.scene.ground.len()
    }

    // ── central: the two views ───────────────────────────────────────────
    fn central(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ctx, |ui| {
            self.state.ensure_tile_textures(ctx, &mut self.textures);
            let size = Vec2::new(ui.available_width(), ui.available_height());
            let (response, painter) = ui.allocate_painter(size, egui::Sense::click_and_drag());
            let rect = response.rect;
            let center_px = rect.center();

            match self.state.view {
                ViewMode::Plan2D => self.plan_view(ui, &response, &painter, rect, center_px),
                ViewMode::View3D => self.view_3d(ui, &response, &painter, rect, center_px),
            }

            // status bar
            painter.text(
                rect.left_bottom() + Vec2::new(10.0, -8.0),
                egui::Align2::LEFT_BOTTOM,
                &self.state.status,
                egui::FontId::proportional(13.0),
                Color32::from_rgb(40, 40, 45),
            );
            if !self.state.error.is_empty() {
                painter.text(
                    rect.left_top() + Vec2::new(10.0, 8.0),
                    egui::Align2::LEFT_TOP,
                    &self.state.error,
                    egui::FontId::proportional(12.0),
                    Color32::RED,
                );
            }
        });
    }

    // ── 2D plan ──────────────────────────────────────────────────────────
    fn plan_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        painter: &egui::Painter,
        rect: Rect,
        center_px: Pos2,
    ) {
        let cam = PlanCam {
            center: self.state.plan_center,
            scale: self.state.plan_scale,
        };

        // basemap first, then a light veil so drawn content reads
        render2d::draw_tiles(painter, cam, center_px, &self.textures);
        if self.state.show_tiles {
            render2d::draw_basemap_veil(painter, rect);
        }

        // ground cover
        for area in &self.state.scene.ground {
            let c = area.cover.color_rgb();
            painter.add(Shape::convex_polygon(
                area.points.iter().map(|p| cam.to_screen(center_px, *p)).collect(),
                Color32::from_rgba_premultiplied(c[0], c[1], c[2], 130),
                Stroke::NONE,
            ));
        }

        // OSM extracted roads (under drawn roads)
        if self.state.show_osm_roads {
            for road in &self.state.scene.extracted.roads {
                if road.points.len() < 2 {
                    continue;
                }
                let w = (road.width as f32 * cam.scale as f32).clamp(1.0, 30.0);
                painter.add(Shape::line(
                    road.points.iter().map(|p| cam.to_screen(center_px, *p)).collect(),
                    Stroke::new(w, Color32::from_rgb(255, 255, 255)),
                ));
                painter.add(Shape::line(
                    road.points.iter().map(|p| cam.to_screen(center_px, *p)).collect(),
                    Stroke::new(w * 0.55, Color32::from_rgb(252, 200, 90)),
                ));
            }
        }

        // extracted building footprints
        if self.state.show_buildings {
            for b in &self.state.scene.extracted.buildings {
                if b.footprint.len() < 3 {
                    continue;
                }
                painter.add(Shape::convex_polygon(
                    b.footprint
                        .iter()
                        .map(|p| cam.to_screen(center_px, *p))
                        .collect(),
                    Color32::from_rgba_premultiplied(176, 168, 158, 170),
                    Stroke::new(0.5_f32, Color32::from_rgb(120, 112, 104)),
                ));
            }
        }

        // drawn roads via the kit
        {
            let mut r = render2d::EguiRender2D {
                painter,
                cam,
                center_px,
            };
            let roads = self.state.scene.roads.clone();
            mapkit::draw::road2d::draw_roads_2d(&mut r, &roads);
        }

        // parcels
        for parcel in &self.state.scene.parcels {
            let [cr, cg, cb] = parcel.color;
            if parcel.filled && parcel.is_valid() {
                painter.add(Shape::convex_polygon(
                    parcel.points.iter().map(|p| cam.to_screen(center_px, *p)).collect(),
                    Color32::from_rgba_premultiplied(cr, cg, cb, 46),
                    Stroke::NONE,
                ));
            }
            let mut ring = parcel.points.clone();
            if !ring.is_empty() {
                ring.push(ring[0]);
            }
            painter.add(Shape::line(
                ring.iter().map(|p| cam.to_screen(center_px, *p)).collect(),
                Stroke::new(2.0_f32, Color32::from_rgb(cr, cg, cb)),
            ));
            if parcel.is_valid() {
                let c = parcel.centroid();
                let s = cam.to_screen(center_px, c);
                painter.text(
                    s,
                    egui::Align2::CENTER_CENTER,
                    &parcel.label,
                    egui::FontId::proportional(12.0),
                    Color32::from_rgb(cr, cg, cb),
                );
            }
        }

        // draft preview (ghost)
        self.draw_draft_2d(painter, cam, center_px);

        // measure
        if let Some((a, b)) = self.state.measure {
            let sa = cam.to_screen(center_px, a);
            let sb = cam.to_screen(center_px, b);
            painter.line_segment([sa, sb], Stroke::new(1.5_f32, Color32::from_rgb(150, 60, 200)));
            painter.text(
                sa + (sb - sa) * 0.5,
                egui::Align2::CENTER_BOTTOM,
                format!("{:.1} m", ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()),
                egui::FontId::monospace(12.0),
                Color32::from_rgb(150, 60, 200),
            );
        }

        // ── input ──
        self.handle_input_2d(ui, response, rect, center_px, cam);
    }

    fn draw_draft_2d(&mut self, painter: &egui::Painter, cam: PlanCam, center_px: Pos2) {
        if self.state.draft.points.is_empty() {
            return;
        }
        let color = match self.state.tool {
            Tool::Parcel => Color32::from_rgb(220, 70, 60),
            Tool::Ground => Color32::from_rgb(90, 160, 80),
            Tool::Railway => Color32::from_rgb(110, 90, 60),
            _ => Color32::from_rgb(30, 30, 30),
        };
        let pts: Vec<Pos2> = self
            .state
            .draft
            .points
            .iter()
            .map(|p| cam.to_screen(center_px, *p))
            .collect();
        for p in &pts {
            painter.circle_filled(*p, 4.0, color);
        }
        if pts.len() >= 2 {
            painter.add(Shape::line(pts, Stroke::new(2.0_f32, color)));
        }
    }

    fn handle_input_2d(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        rect: Rect,
        center_px: Pos2,
        cam: PlanCam,
    ) {
        // pan
        if response.dragged() && self.state.tool == Tool::Select {
            let d = response.drag_delta();
            self.state.plan_center[0] -= (d.x / cam.scale as f32) as f64;
            self.state.plan_center[1] += (d.y / cam.scale as f32) as f64;
        }
        // zoom
        let scroll = ui.input(|i| i.raw_scroll_delta.y);
        if scroll != 0.0 && response.hovered() {
            let f = (1.0 - scroll * 0.0015).clamp(0.5, 2.0);
            self.state.plan_scale = (self.state.plan_scale * f as f64).clamp(0.05, 40.0);
        }
        // finish / cancel keys
        if response.clicked() {
            let world = cam.to_world(center_px, response.interact_pointer_pos().unwrap_or(center_px));
            self.click_world_2d(world);
        }
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            match self.state.tool {
                Tool::Road | Tool::Railway => self.state.commit_draft_as_road(),
                Tool::Parcel => self.state.commit_draft_as_parcel(),
                Tool::Ground => self.state.commit_draft_as_ground(),
                _ => {}
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.state.cancel_draft();
            self.state.measure = None;
        }
        // double click finishes too
        if response.double_clicked() {
            match self.state.tool {
                Tool::Road | Tool::Railway => self.state.commit_draft_as_road(),
                Tool::Parcel => self.state.commit_draft_as_parcel(),
                Tool::Ground => self.state.commit_draft_as_ground(),
                _ => {}
            }
        }
        let _ = rect;
    }

    fn click_world_2d(&mut self, world: [f64; 2]) {
        match self.state.tool {
            Tool::Road | Tool::Railway | Tool::Parcel | Tool::Ground => {
                // snap to nearby draft endpoints for easy drawing
                let snap = 12.0 / self.state.plan_scale.max(0.01);
                let mut snapped = world;
                if let Some(first) = self.state.draft.points.first() {
                    let d = ((first[0] - world[0]).powi(2) + (first[1] - world[1]).powi(2)).sqrt();
                    if d < snap && self.state.draft.points.len() >= 3 {
                        // clicked near the start → close the draft
                        match self.state.tool {
                            Tool::Road | Tool::Railway => self.state.commit_draft_as_road(),
                            Tool::Parcel => self.state.commit_draft_as_parcel(),
                            Tool::Ground => self.state.commit_draft_as_ground(),
                            _ => {}
                        }
                        return;
                    }
                }
                for road in &self.state.scene.roads {
                    if let Some((_, d)) = mapkit::geom::nearest(&road.points, world) {
                        if d < snap {
                            if let Some((t, _)) = mapkit::geom::nearest(&road.points, world) {
                                if let Some(p) = mapkit::geom::point_at(&road.points, t) {
                                    snapped = p;
                                }
                            }
                            break;
                        }
                    }
                }
                self.state.draft.points.push(snapped);
                self.state.status = format!(
                    "{} point {} — Enter to finish, Esc to cancel.",
                    self.state.tool.label(),
                    self.state.draft.points.len()
                );
            }
            Tool::Bridge => {
                // pick the nearest road + station
                let mut best: Option<(usize, f64, f64)> = None; // (road idx, t, dist)
                for (i, road) in self.state.scene.roads.iter().enumerate() {
                    if road.is_rail() {
                        continue;
                    }
                    if let Some((t, d)) = mapkit::geom::nearest(&road.points, world) {
                        if best.map_or(true, |(_, _, bd)| d < bd) {
                            best = Some((i, t, d));
                        }
                    }
                }
                if let Some((i, t, d)) = best {
                    if d < 25.0 {
                        self.state.draft.points.push([i as f64, t]);
                        if self.state.draft.points.len() == 2 {
                            let a = self.state.draft.points.remove(0);
                            let b = self.state.draft.points.remove(0);
                            let (ri, t0, t1) = (a[0] as usize, a[1], b[1]);
                            let (t0, t1) = (t0.min(t1), t0.max(t1));
                            let span = t1 - t0;
                            if span > 20.0 {
                                let mut br = Bridge::new(t0, t1);
                                br.deck_start = 9.0;
                                br.deck_end = 9.0;
                                self.state.scene.roads[ri].bridges.push(br);
                                self.state.status = format!("Bridge raised over {span:.0} m.");
                            } else {
                                self.state.status = "Span too short (min 20 m).".into();
                            }
                        } else {
                            self.state.status = "Bridge: now click the far end.".into();
                        }
                    }
                }
            }
            Tool::Bulldoze => {
                // nearest road / parcel / ground within range
                if let Some((i, _)) = self.state.scene.roads.iter().enumerate().find_map(|(i, road)| {
                    mapkit::geom::nearest(&road.points, world)
                        .filter(|(_, d)| *d < road.width.max(8.0))
                        .map(|(_, d)| (i, d))
                }) {
                    self.state.scene.roads.remove(i);
                    self.state.status = "Road removed.".into();
                    return;
                }
                if let Some(i) = self.state.scene.parcels.iter().position(|p| {
                    p.distance_to_boundary(world) < 8.0 || (p.is_valid() && p.contains(world))
                }) {
                    self.state.scene.parcels.remove(i);
                    self.state.status = "Parcel removed.".into();
                    return;
                }
                if let Some(i) = self.state.scene.ground.iter().position(|g| {
                    // point in ground polygon
                    let n = g.points.len();
                    if n < 3 {
                        return false;
                    }
                    let mut inside = false;
                    let mut j = n - 1;
                    for k in 0..n {
                        let a = g.points[k];
                        let b = g.points[j];
                        if (a[1] > world[1]) != (b[1] > world[1])
                            && world[0]
                                < (b[0] - a[0]) * (world[1] - a[1]) / (b[1] - a[1] + f64::MIN_POSITIVE)
                                    + a[0]
                        {
                            inside = !inside;
                        }
                        j = k;
                    }
                    inside
                }) {
                    self.state.scene.ground.remove(i);
                    self.state.status = "Ground cover removed.".into();
                }
            }
            Tool::Measure => {
                match self.state.measure {
                    None => self.state.measure = Some((world, world)),
                    Some((a, _)) => self.state.measure = Some((a, world)),
                }
            }
            Tool::Select => {
                self.state.status = format!(
                    "Panned to {:.5}, {:.5} — pick a tool to draw.",
                    self.state.world_to_geo(world).0,
                    self.state.world_to_geo(world).1
                );
            }
        }
    }

    // ── 3D view ──────────────────────────────────────────────────────────
    fn view_3d(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        painter: &egui::Painter,
        rect: Rect,
        _center_px: Pos2,
    ) {
        let cam = OrbitCam {
            yaw: self.state.cam_yaw,
            pitch: self.state.cam_pitch,
            distance: self.state.cam_distance,
            target: self.state.cam_target,
        };

        // sky
        painter.rect_filled(rect, 0.0, Color32::from_rgb(174, 202, 222));
        // ground plane
        {
            let r = render3d::EguiRender3D::new(painter, cam, rect);
            let ext = cam.distance * 6.0;
            let t = self.state.cam_target;
            let corners = [
                [t.x - ext, t.y - ext, 0.0],
                [t.x + ext, t.y - ext, 0.0],
                [t.x + ext, t.y + ext, 0.0],
                [t.x - ext, t.y + ext, 0.0],
            ];
            let screen: Vec<Pos2> = corners
                .iter()
                .filter_map(|p| r.project(*p).map(|(s, _)| Pos2::new(s[0], s[1])))
                .collect();
            if screen.len() == 4 {
                painter.add(Shape::convex_polygon(
                    screen,
                    Color32::from_rgb(196, 204, 188),
                    Stroke::NONE,
                ));
            }
        }

        // depth-sorted draw list: ground areas, roads (incl. bridges),
        // extracted buildings — everything back-to-front.
        let cam_pos = cam.position();
        let mut items: Vec<(f32, char, usize)> = Vec::new();
        for (i, g) in self.state.scene.ground.iter().enumerate() {
            let c = centroid_of(&g.points);
            let d = dist3(c[0], 0.0, c[1], cam_pos);
            items.push((d, 'g', i));
        }
        for (i, road) in self.state.scene.roads.iter().enumerate() {
            let c = centroid_of(&road.points);
            let d = dist3(c[0], road.elevation as f32, c[1], cam_pos);
            items.push((d, 'r', i));
        }
        for (i, b) in self.state.scene.extracted.buildings.iter().enumerate() {
            let c = centroid_of(&b.footprint);
            let d = dist3(c[0], b.height, c[1], cam_pos);
            items.push((d, 'b', i));
        }
        let _ = cam_pos;
        items.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        let max_d = self.state.cam_distance * 6.0;
        let mut r3 = render3d::EguiRender3D::new(painter, cam, rect);

        for (_, kind, i) in &items {
            match kind {
                'g' => {
                    let g = &self.state.scene.ground[*i];
                    let c = g.cover.color_rgb();
                    let pts: Vec<Pos2> = g
                        .points
                        .iter()
                        .filter_map(|p| {
                            r3.project([p[0] as f32, p[1] as f32, 0.08])
                                .map(|(s, _)| Pos2::new(s[0], s[1]))
                        })
                        .collect();
                    if pts.len() >= 3 {
                        painter.add(Shape::convex_polygon(
                            pts,
                            Color32::from_rgb(c[0], c[1], c[2]),
                            Stroke::NONE,
                        ));
                    }
                }
                'r' => {
                    let road = self.state.scene.roads[*i].clone();
                    draw_road_3d(&mut r3, &road);
                }
                'b' => {
                    if !self.state.show_buildings {
                        continue;
                    }
                    let b = &self.state.scene.extracted.buildings[*i];
                    draw_building(&mut r3, b, cam_pos, max_d);
                }
                _ => {}
            }
        }

        // OSM roads as thin lines over the ground (below buildings is fine)
        if self.state.show_osm_roads {
            for road in &self.state.scene.extracted.roads {
                for w in road.points.windows(2) {
                    let a = r3.project([w[0][0] as f32, w[0][1] as f32, 0.12]);
                    let b = r3.project([w[1][0] as f32, w[1][1] as f32, 0.12]);
                    if let (Some(a), Some(b)) = (a, b) {
                        r3.line_segment_screen(a.0, b.0, 1.2, mapkit::draw::rgb(250, 246, 238));
                    }
                }
            }
        }

        // draft preview in 3D
        if !self.state.draft.points.is_empty() && self.state.draft.points.len() < 3 {
            let pts: Vec<Pos2> = self
                .state
                .draft
                .points
                .iter()
                .filter_map(|p| {
                    r3.project([p[0] as f32, p[1] as f32, 0.5])
                        .map(|(s, _)| Pos2::new(s[0], s[1]))
                })
                .collect();
            if pts.len() >= 2 {
                painter.add(Shape::line(pts, Stroke::new(2.0_f32, Color32::WHITE)));
            }
        }

        // measure in 3D
        if let Some((a, b)) = self.state.measure {
            let d = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
            let sa = r3.project([a[0] as f32, a[1] as f32, 1.0]);
            let sb = r3.project([b[0] as f32, b[1] as f32, 1.0]);
            if let (Some(sa), Some(sb)) = (sa, sb) {
                painter.line_segment(
                    [Pos2::from(sa.0), Pos2::from(sb.0)],
                    Stroke::new(1.5_f32, Color32::from_rgb(150, 60, 200)),
                );
                painter.text(
                    Pos2::from(sa.0) + (Pos2::from(sb.0) - Pos2::from(sa.0)) * 0.5,
                    egui::Align2::CENTER_BOTTOM,
                    format!("{d:.0} m"),
                    egui::FontId::monospace(13.0),
                    Color32::WHITE,
                );
            }
        }

        // coords readout
        let (lat, lon) = mercator::world_to_geo(
            self.state.cam_target.x as f64,
            self.state.cam_target.y as f64,
            self.state.scene.origin_lat,
            self.state.scene.origin_lon,
        );
        painter.text(
            rect.left_top() + Vec2::new(10.0, 10.0),
            egui::Align2::LEFT_TOP,
            format!("{lat:.5}, {lon:.5} · 3D · dist {:.0} m", cam.distance),
            egui::FontId::monospace(12.0),
            Color32::WHITE,
        );

        // ── input ──
        if response.dragged() {
            let d = response.drag_delta();
            if ui.input(|i| i.modifiers.shift) {
                // pan target on the ground plane
                let s = cam.distance * 0.0012;
                // facing dir on the ground plane is -(cos yaw, sin yaw)
                let right = glam::Vec3::new(-cam.yaw.sin(), cam.yaw.cos(), 0.0);
                let fwd = glam::Vec3::new(-cam.yaw.cos(), -cam.yaw.sin(), 0.0);
                self.state.cam_target += right * d.x * s - fwd * d.y * s;
            } else {
                self.state.cam_yaw += d.x * 0.005;
                self.state.cam_pitch = (self.state.cam_pitch - d.y * 0.005).clamp(0.08, 1.5);
            }
        }
        let scroll = ui.input(|i| i.raw_scroll_delta.y);
        if scroll != 0.0 && response.hovered() {
            self.state.cam_distance =
                (self.state.cam_distance * (1.0 - scroll * 0.001)).clamp(40.0, 40000.0);
        }
        if response.clicked() {
            if let Some(px) = response.interact_pointer_pos() {
                if let Some(hit) = render3d::ground_ray(cam, rect, px) {
                    self.click_world_2d([hit.x as f64, hit.y as f64]);
                }
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            match self.state.tool {
                Tool::Road | Tool::Railway => self.state.commit_draft_as_road(),
                Tool::Parcel => self.state.commit_draft_as_parcel(),
                Tool::Ground => self.state.commit_draft_as_ground(),
                _ => {}
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.state.cancel_draft();
        }
    }
}

fn centroid_of(points: &[[f64; 2]]) -> [f64; 2] {
    if points.is_empty() {
        return [0.0, 0.0];
    }
    let mut s = [0.0, 0.0];
    for p in points {
        s[0] += p[0];
        s[1] += p[1];
    }
    [s[0] / points.len() as f64, s[1] / points.len() as f64]
}

fn dist3(x: f64, y: f32, z: f64, cam: glam::Vec3) -> f32 {
    let dx = (x as f32 - cam.x).powi(2);
    let dy = (y - cam.y).powi(2);
    let dz = (z as f32 - cam.z).powi(2);
    (dx + dy + dz).sqrt()
}

/// One extruded building: shaded walls + roof, drawn through `Render3D`.
fn draw_building(
    r: &mut impl mapkit::draw::Render3D,
    b: &mapkit::scene::ExtractedBuildingData,
    cam_pos: glam::Vec3,
    max_d: f32,
) {
    let pts = &b.footprint;
    if pts.len() < 3 {
        return;
    }
    let n = pts.len();
    let h = b.height.max(1.5).min(150.0);
    let h0 = b.min_height.max(0.0).min(h - 1.0);

    // walls — shade by orientation: north/south lighter than east/west
    for i in 0..n {
        let a = pts[i];
        let c = pts[(i + 1) % n];
        // quick depth reject
        let mid = [(a[0] + c[0]) * 0.5, (a[1] + c[1]) * 0.5];
        let dx = mid[0] as f32 - cam_pos.x;
        let dz = mid[1] as f32 - cam_pos.y;
        if (dx * dx + dz * dz).sqrt() > max_d {
            continue;
        }
        let shade = if (c[1] - a[1]).abs() > (c[0] - a[0]).abs() {
            168 // north/south facing
        } else {
            138 // east/west facing
        };
        let corners = [
            [a[0] as f32, a[1] as f32, h0],
            [c[0] as f32, c[1] as f32, h0],
            [c[0] as f32, c[1] as f32, h],
            [a[0] as f32, a[1] as f32, h],
        ];
        let screen: Vec<[f32; 2]> = corners
            .iter()
            .filter_map(|p| r.project(*p).map(|(s, _)| s))
            .collect();
        if screen.len() == 4 {
            r.fill_screen_polygon(&screen, mapkit::draw::rgb(shade, shade - 6, shade - 12), 0.0);
        }
    }

    // roof
    let roof: Vec<[f32; 2]> = pts
        .iter()
        .filter_map(|p| r.project([p[0] as f32, p[1] as f32, h]).map(|(s, _)| s))
        .collect();
    if roof.len() >= 3 {
        r.fill_screen_polygon(&roof, mapkit::draw::rgb(196, 190, 180), 0.0);
    }
}
