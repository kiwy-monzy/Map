//! Orbit camera for the 3D projected view.

use crate::draw::Render3D;

/// Simple perspective camera with orbit controls.
pub struct Camera {
    pub eye: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub fwd: [f32; 3],
    pub focal: f32,
    pub center: [f32; 2],
}

impl Camera {
    /// Build a camera from orbit parameters.
    ///
    /// * `yaw`   — rotation around +Z (radians).
    /// * `pitch` — angle above the ground plane (radians, 0 = horizon).
    /// * `dist`  — distance from the target, metres.
    /// * `target` — world point the camera orbits around `[x, y]`.
    /// * `screen_size` — `[width, height]` in pixels.
    pub fn new(yaw: f32, pitch: f32, dist: f32, target: [f32; 2], screen_size: [f32; 2]) -> Self {
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let tgt = [target[0], target[1], 0.0];
        let eye = [
            tgt[0] + dist * cp * cy,
            tgt[1] + dist * cp * sy,
            tgt[2] + dist * sp,
        ];
        let fwd = norm(sub(tgt, eye));
        let right = norm(cross(fwd, [0.0, 0.0, 1.0]));
        let up = cross(right, fwd);
        // ~55° vertical FOV
        let focal = 0.5 * screen_size[1] / (0.5f32 * 55f32.to_radians()).tan();
        Self {
            eye,
            right,
            up,
            fwd,
            focal,
            center: [screen_size[0] * 0.5, screen_size[1] * 0.5],
        }
    }

    /// Pick a ground-plane (z = 0) point from a screen position.
    /// Returns `None` if the ray doesn't hit the ground.
    pub fn pick_ground(&self, screen_x: f32, screen_y: f32) -> Option<[f64; 2]> {
        let px = (screen_x - self.center[0]) / self.focal;
        let py = (self.center[1] - screen_y) / self.focal;
        let dir = norm([
            self.fwd[0] + px * self.right[0] + py * self.up[0],
            self.fwd[1] + px * self.right[1] + py * self.up[1],
            self.fwd[2] + px * self.right[2] + py * self.up[2],
        ]);
        if dir[2] >= -1e-4 {
            return None;
        }
        let t = -self.eye[2] / dir[2];
        Some([
            (self.eye[0] + t * dir[0]) as f64,
            (self.eye[1] + t * dir[1]) as f64,
        ])
    }
}

impl Render3D for Camera {
    fn project(&self, p: [f32; 3]) -> Option<([f32; 2], f32)> {
        let v = sub(p, self.eye);
        let z = dot(v, self.fwd);
        if z < 1.0 {
            return None;
        }
        let x = dot(v, self.right) / z * self.focal;
        let y = dot(v, self.up) / z * self.focal;
        Some(([self.center[0] + x, self.center[1] - y], z))
    }

    fn fill_screen_polygon(&mut self, _points: &[[f32; 2]], _color: u32, _depth: f32) {
        // Intentionally empty — the camera only projects; the consumer's
        // Render3D impl does the actual drawing.
    }

    fn stroke_screen_polyline(&mut self, _points: &[[f32; 2]], _width: f32, _color: u32) {}
    fn line_segment_screen(&mut self, _a: [f32; 2], _b: [f32; 2], _width: f32, _color: u32) {}
    fn text(&mut self, _pos: [f32; 2], _label: &str, _size: f32, _color: u32) {}
}

// ── internal math ───────────────────────────────────────────────────────────

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: [f32; 3]) -> [f32; 3] {
    let l = dot(a, a).sqrt().max(1e-9);
    [a[0] / l, a[1] / l, a[2] / l]
}
