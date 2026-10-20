//! The 2D plan: world-metre → screen-pixel affine camera + a `Render2D`
//! implementation over the egui painter. North is up; the map tiles shift
//! under the drawing as you pan — the drawing stays pinned to the world.

use egui::{Color32, Painter, Pos2, Shape, Stroke, Vec2};

use mapkit::draw::Render2D;

/// North-up plan camera.
#[derive(Clone, Copy)]
pub struct PlanCam {
    /// world centre at the painter centre, metres (x east, y north)
    pub center: [f64; 2],
    /// pixels per metre
    pub scale: f64,
}

impl PlanCam {
    pub fn to_screen(&self, center_px: Pos2, p: [f64; 2]) -> Pos2 {
        let dx = (p[0] - self.center[0]) as f32 * self.scale as f32;
        let dy = -(p[1] - self.center[1]) as f32 * self.scale as f32;
        center_px + Vec2::new(dx, dy)
    }

    /// screen px → world metres
    pub fn to_world(&self, center_px: Pos2, s: Pos2) -> [f64; 2] {
        let d = s - center_px;
        [
            self.center[0] + (d.x / self.scale as f32) as f64,
            self.center[1] - (d.y / self.scale as f32) as f64,
        ]
    }
}

fn col(u32c: u32) -> Color32 {
    Color32::from_rgb((u32c >> 16) as u8, (u32c >> 8) as u8, u32c as u8)
}

/// Render2D over egui — world coords converted through [`PlanCam`].
pub struct EguiRender2D<'a> {
    pub painter: &'a Painter,
    pub cam: PlanCam,
    pub center_px: Pos2,
}

impl Render2D for EguiRender2D<'_> {
    fn fill_polygon(&mut self, points: &[[f64; 2]], color: u32) {
        if points.len() < 3 {
            return;
        }
        let screen: Vec<Pos2> = points.iter().map(|p| self.cam.to_screen(self.center_px, *p)).collect();
        self.painter.add(Shape::convex_polygon(screen, col(color), Stroke::NONE));
    }

    fn stroke_polyline(&mut self, points: &[[f64; 2]], width: f32, color: u32) {
        if points.len() < 2 {
            return;
        }
        let screen: Vec<Pos2> = points.iter().map(|p| self.cam.to_screen(self.center_px, *p)).collect();
        self.painter.add(Shape::line(screen, Stroke::new(width, col(color))));
    }

    fn line_segment(&mut self, a: [f64; 2], b: [f64; 2], width: f32, color: u32) {
        let sa = self.cam.to_screen(self.center_px, a);
        let sb = self.cam.to_screen(self.center_px, b);
        self.painter.line_segment([sa, sb], Stroke::new(width, col(color)));
    }

    fn fill_circle(&mut self, center: [f64; 2], radius: f64, color: u32) {
        let s = self.cam.to_screen(self.center_px, center);
        self.painter
            .circle_filled(s, (radius * self.cam.scale) as f32, col(color));
    }
}

/// Draw the basemap tiles (the shiftable mercator reference).
pub fn draw_tiles(painter: &Painter, cam: PlanCam, center_px: Pos2, textures: &crate::tiles_ui::TileTextures) {
    for (_key, tile) in textures.iter() {
        let a = cam.to_screen(center_px, [tile.w0[0], tile.w1[1]]);
        let b = cam.to_screen(center_px, [tile.w1[0], tile.w0[1]]);
        let rect = egui::Rect::from_two_pos(a, b);
        if !rect.intersects(painter.clip_rect()) {
            continue;
        }
        painter.add(Shape::image(
            tile.texture.id(),
            rect,
            egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        ));
    }
}

/// A dim vignette so drawn content reads over the busy basemap.
pub fn draw_basemap_veil(painter: &Painter, rect: egui::Rect) {
    painter.rect_filled(rect, 0.0, Color32::from_rgba_premultiplied(244, 242, 236, 96));
}
