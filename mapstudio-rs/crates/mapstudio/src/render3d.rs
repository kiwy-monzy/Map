//! The 3D view: orbit camera + a `Render3D` implementation over the egui
//! painter — the same painter-projection style the mapbox-3d-builder used,
//! now drawing mapkit roads/bridges/railways and extracted buildings.

use egui::{Color32, Painter, Pos2, Shape, Stroke, Vec2};

use mapkit::draw::Render3D;

/// Orbit camera around `target` (world metres, z up).
#[derive(Clone, Copy)]
pub struct OrbitCam {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: glam::Vec3,
}

impl OrbitCam {
    /// Orbit camera in the kit's world axes: `x` east, `y` north, `z` up.
    pub fn position(&self) -> glam::Vec3 {
        let x = self.distance * self.pitch.sin() * self.yaw.cos();
        let y = self.distance * self.pitch.sin() * self.yaw.sin();
        let z = self.distance * self.pitch.cos();
        self.target + glam::Vec3::new(x, y, z)
    }

    pub fn view_proj(&self, aspect: f32) -> glam::Mat4 {
        let view = glam::Mat4::look_at_rh(self.position(), self.target, glam::Vec3::Z);
        let proj = glam::Mat4::perspective_rh(1.1, aspect, 1.0, 120_000.0);
        proj * view
    }
}

fn col(u32c: u32) -> Color32 {
    Color32::from_rgb((u32c >> 16) as u8, (u32c >> 8) as u8, u32c as u8)
}

/// Render3D over egui — perspective projection, painter-order 3D.
pub struct EguiRender3D<'a> {
    pub painter: &'a Painter,
    pub vp: glam::Mat4,
    pub center_px: Pos2,
    pub half_size: Vec2,
    pub cam_pos: glam::Vec3,
}

impl EguiRender3D<'_> {
    pub fn new(painter: &Painter, cam: OrbitCam, rect: egui::Rect) -> EguiRender3D<'_> {
        let aspect = rect.width() / rect.height();
        let vp = cam.view_proj(aspect);
        EguiRender3D {
            painter,
            vp,
            center_px: rect.center(),
            half_size: Vec2::new(rect.width() / 2.0, rect.height() / 2.0),
            cam_pos: cam.position(),
        }
    }
}

impl Render3D for EguiRender3D<'_> {
    fn project(&self, p: [f32; 3]) -> Option<([f32; 2], f32)> {
        let v = self.vp * glam::Vec4::new(p[0], p[1], p[2], 1.0);
        if v.w <= 0.5 {
            return None;
        }
        let ndc = Vec2::new(v.x / v.w, -v.y / v.w);
        let screen = self.center_px + ndc * self.half_size;
        let depth = (glam::Vec3::new(p[0], p[1], p[2]) - self.cam_pos).length();
        Some(([screen.x, screen.y], depth))
    }

    fn fill_screen_polygon(&mut self, points: &[[f32; 2]], color: u32, _depth: f32) {
        if points.len() < 3 {
            return;
        }
        let pts: Vec<Pos2> = points.iter().map(|p| Pos2::new(p[0], p[1])).collect();
        self.painter.add(Shape::convex_polygon(pts, col(color), Stroke::NONE));
    }

    fn stroke_screen_polyline(&mut self, points: &[[f32; 2]], width: f32, color: u32) {
        if points.len() < 2 {
            return;
        }
        let pts: Vec<Pos2> = points.iter().map(|p| Pos2::new(p[0], p[1])).collect();
        self.painter.add(Shape::line(pts, Stroke::new(width, col(color))));
    }

    fn line_segment_screen(&mut self, a: [f32; 2], b: [f32; 2], width: f32, color: u32) {
        self.painter.line_segment(
            [Pos2::new(a[0], a[1]), Pos2::new(b[0], b[1])],
            Stroke::new(width, col(color)),
        );
    }

    fn text(&mut self, pos: [f32; 2], label: &str, size: f32, color: u32) {
        self.painter.text(
            Pos2::new(pos[0], pos[1]),
            egui::Align2::CENTER_TOP,
            label,
            egui::FontId::proportional(size),
            col(color),
        );
    }
}

/// Screen-unproject: px → ray through the camera (for picking on z=0).
pub fn ground_ray(cam: OrbitCam, rect: egui::Rect, px: Pos2) -> Option<glam::Vec3> {
    let aspect = rect.width() / rect.height();
    let vp_inv = cam.view_proj(aspect).inverse();
    let ndc = Vec2::new(
        (px.x - rect.center().x) / (rect.width() / 2.0),
        (px.y - rect.center().y) / (rect.height() / 2.0),
    );
    let near = vp_inv * glam::Vec4::new(ndc.x, -ndc.y, 0.0, 1.0);
    let far = vp_inv * glam::Vec4::new(ndc.x, -ndc.y, 1.0, 1.0);
    if near.w.abs() < 1e-6 || far.w.abs() < 1e-6 {
        return None;
    }
    let near = glam::Vec3::new(near.x / near.w, near.y / near.w, near.z / near.w);
    let far = glam::Vec3::new(far.x / far.w, far.y / far.w, far.z / far.w);
    let dir = far - near;
    if dir.z.abs() < 1e-6 {
        return None;
    }
    // intersect with the ground plane z=0
    let t = -near.z / dir.z;
    if t < 0.0 {
        return None;
    }
    Some(near + dir * t)
}
