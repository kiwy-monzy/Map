//! A tiny software rasterizer — the headless twin of the egui painters.
//!
//! One framebuffer with a z-buffer; a perspective orbit camera for the 3D
//! views and an orthographic top-down camera for the 2D plan. Both views run
//! through mapkit's `Render2D` / `Render3D` traits, exactly like the app does
//! — same kit, same colours, two backends.
//!
//! Depth note: mapkit's 3D drawing projects world points immediately before
//! every fill/stroke, so this renderer keeps a short log of recent
//! projections and matches screen points back to their view depths. That
//! gives every road quad, deck fascia and cable real per-vertex depth — the
//! z-buffer then orders ground, roads, bridges and buildings correctly
//! without any painter sorting.

use std::collections::VecDeque;

use glam::{Mat4, Vec3, Vec4};

use mapkit::draw::{Render2D, Render3D};

pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub color: Vec<u8>,
    pub z: Vec<f32>,
}

impl Frame {
    pub fn new(w: usize, h: usize, bg: [u8; 3]) -> Self {
        let mut color = Vec::with_capacity(w * h * 3);
        for _ in 0..w * h {
            color.extend_from_slice(&bg);
        }
        Self {
            w,
            h,
            color,
            z: vec![f32::INFINITY; w * h],
        }
    }

    #[inline]
    fn put(&mut self, x: i64, y: i64, z: f32, c: [u8; 3]) {
        if x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 {
            return;
        }
        let idx = (y as usize) * self.w + x as usize;
        if z <= self.z[idx] {
            self.z[idx] = z;
            let o = idx * 3;
            self.color[o] = c[0];
            self.color[o + 1] = c[1];
            self.color[o + 2] = c[2];
        }
    }

    /// Screen-space triangle with per-vertex depth.
    ///
    /// Depth is interpolated **perspective-correctly** (linear in 1/depth) —
    /// screen-linear depth made big ground triangles occlude the roads drawn
    /// on top of them.
    pub fn tri(&mut self, v: [[f32; 2]; 3], dz: [f32; 3], c: [u8; 3]) {
        let (min_x, max_x) = (
            v[0][0].min(v[1][0]).min(v[2][0]),
            v[0][0].max(v[1][0]).max(v[2][0]),
        );
        let (min_y, max_y) = (
            v[0][1].min(v[1][1]).min(v[2][1]),
            v[0][1].max(v[1][1]).max(v[2][1]),
        );
        let x0 = min_x.floor().max(0.0) as i64;
        let x1 = (max_x.ceil() as i64).min(self.w as i64 - 1);
        let y0 = min_y.floor().max(0.0) as i64;
        let y1 = (max_y.ceil() as i64).min(self.h as i64 - 1);
        if x0 > x1 || y0 > y1 {
            return;
        }
        let area =
            (v[1][0] - v[0][0]) * (v[2][1] - v[0][1]) - (v[2][0] - v[0][0]) * (v[1][1] - v[0][1]);
        if area.abs() < 1e-9 {
            return;
        }
        let inv = 1.0 / area;
        let (d0, d1, d2) = (dz[0].max(0.1), dz[1].max(0.1), dz[2].max(0.1));
        for py in y0..=y1 {
            for px in x0..=x1 {
                let p = [px as f32 + 0.5, py as f32 + 0.5];
                let w0 = ((v[1][0] - v[0][0]) * (p[1] - v[0][1])
                    - (p[0] - v[0][0]) * (v[1][1] - v[0][1]))
                    * inv;
                let w1 = ((p[0] - v[0][0]) * (v[2][1] - v[0][1])
                    - (v[2][0] - v[0][0]) * (p[1] - v[0][1]))
                    * inv;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-6 || w1 < -1e-6 || w2 < -1e-6 {
                    continue;
                }
                let inv_d = w2 / d0 + w1 / d1 + w0 / d2;
                if inv_d <= 1e-9 {
                    continue;
                }
                let z = 1.0 / inv_d;
                self.put(px, py, z, c);
            }
        }
    }

    /// Perspective-correct textured triangle (subdivided tile quads).
    ///
    /// Screen-linear (affine) UV mapping on a ground plane in perspective
    /// smears the texels into radiating streaks — the classic PS1 warp — so
    /// `u`, `v` and `z` are interpolated depth-weighted and divided by the
    /// interpolated 1/depth, exactly like a hardware perspective-correct
    /// rasterizer.
    pub fn tri_tex(&mut self, v: [[f32; 2]; 3], uv: [[f32; 2]; 3], dz: [f32; 3], img: &TileBitmap) {
        let (min_x, max_x) = (
            v[0][0].min(v[1][0]).min(v[2][0]),
            v[0][0].max(v[1][0]).max(v[2][0]),
        );
        let (min_y, max_y) = (
            v[0][1].min(v[1][1]).min(v[2][1]),
            v[0][1].max(v[1][1]).max(v[2][1]),
        );
        let x0 = min_x.floor().max(0.0) as i64;
        let x1 = (max_x.ceil() as i64).min(self.w as i64 - 1);
        let y0 = min_y.floor().max(0.0) as i64;
        let y1 = (max_y.ceil() as i64).min(self.h as i64 - 1);
        if x0 > x1 || y0 > y1 {
            return;
        }
        let area =
            (v[1][0] - v[0][0]) * (v[2][1] - v[0][1]) - (v[2][0] - v[0][0]) * (v[1][1] - v[0][1]);
        if area.abs() < 1e-9 {
            return;
        }
        let inv = 1.0 / area;
        let affine = std::env::var("MAPDEMO_AFFINE").is_ok();
        let (d0, d1, d2) = (dz[0].max(0.1), dz[1].max(0.1), dz[2].max(0.1));
        for py in y0..=y1 {
            for px in x0..=x1 {
                let p = [px as f32 + 0.5, py as f32 + 0.5];
                let w0 = ((v[1][0] - v[0][0]) * (p[1] - v[0][1])
                    - (p[0] - v[0][0]) * (v[1][1] - v[0][1]))
                    * inv;
                let w1 = ((p[0] - v[0][0]) * (v[2][1] - v[0][1])
                    - (v[2][0] - v[0][0]) * (p[1] - v[0][1]))
                    * inv;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-6 || w1 < -1e-6 || w2 < -1e-6 {
                    continue;
                }
                // perspective-correct: interpolate u/d, v/d, 1/d
                let (u, vv, z) = if affine {
                    let lin = |a: f32, b: f32, c: f32| a * w2 + b * w1 + c * w0;
                    (
                        lin(uv[0][0], uv[1][0], uv[2][0]),
                        lin(uv[0][1], uv[1][1], uv[2][1]),
                        1.0 / (w2 / d0 + w1 / d1 + w0 / d2).max(1e-9),
                    )
                } else {
                    let inv_d = w2 / d0 + w1 / d1 + w0 / d2;
                    if inv_d.abs() < 1e-12 {
                        continue;
                    }
                    (
                        (uv[0][0] * w2 / d0 + uv[1][0] * w1 / d1 + uv[2][0] * w0 / d2) / inv_d,
                        (uv[0][1] * w2 / d0 + uv[1][1] * w1 / d1 + uv[2][1] * w0 / d2) / inv_d,
                        1.0 / inv_d,
                    )
                };
                let c = img.sample(u, vv);
                self.put(px, py, z, c);
            }
        }
    }

    /// Screen-space thick line. Depth is taken from the log (see module doc)
    /// and biased a touch toward the camera so markings read over the surface
    /// they paint.
    pub fn thick_line(&mut self, a: [f32; 2], b: [f32; 2], za: f32, zb: f32, width: f32, c: [u8; 3]) {
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let len2 = dx * dx + dy * dy;
        if len2 < 1e-9 {
            return;
        }
        let len = len2.sqrt();
        let hw = (width * 0.5).max(0.6);
        let steps = (len / 1.2).ceil().max(1.0) as i64;
        for i in 0..=steps {
            let f = i as f32 / steps as f32;
            let cx = a[0] + dx * f;
            let cy = a[1] + dy * f;
            let z = za + (zb - za) * f;
            let zb_ = (z - (z * 0.005 + 0.05)).max(0.01); // bias toward camera
            for oy in -2..=2 {
                for ox in -2..=2 {
                    let px = cx as i64 + ox;
                    let py = cy as i64 + oy;
                    let ddx = px as f32 + 0.5 - cx;
                    let ddy = py as f32 + 0.5 - cy;
                    let t = ((ddx * dx + ddy * dy) / len2).clamp(0.0, 1.0);
                    let qx = ddx - dx * t;
                    let qy = ddy - dy * t;
                    if (qx * qx + qy * qy).sqrt() <= hw {
                        self.put(px, py, zb_, c);
                    }
                }
            }
        }
    }

    pub fn save_png(&self, path: impl AsRef<std::path::Path>) -> anyhow::Result<()> {
        let mut rgba = Vec::with_capacity(self.w * self.h * 4);
        for px in self.color.chunks(3) {
            rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
        }
        let mut png = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(std::io::Cursor::new(&mut png));
        image::ImageEncoder::write_image(
            encoder,
            &rgba,
            self.w as u32,
            self.h as u32,
            image::ExtendedColorType::Rgba8,
        )?;
        std::fs::write(path, png)?;
        Ok(())
    }
}

/// Decoded RGBA tile.
pub struct TileBitmap {
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<u8>,
}

impl TileBitmap {
    pub fn from(img: &mapkit::tiles::TileImage) -> Self {
        Self {
            w: img.width,
            h: img.height,
            pixels: img.pixels.clone(),
        }
    }

    #[inline]
    pub fn sample(&self, u: f32, v: f32) -> [u8; 3] {
        let x = ((u.clamp(0.0, 1.0)) * (self.w as f32 - 1.0)) as u32;
        let y = ((v.clamp(0.0, 1.0)) * (self.h as f32 - 1.0)) as u32;
        let o = ((y * self.w + x) * 4) as usize;
        [self.pixels[o], self.pixels[o + 1], self.pixels[o + 2]]
    }
}

// ── 3D camera ───────────────────────────────────────────────────────────────

pub struct Cam3 {
    pub vp: Mat4,
    pub pos: Vec3,
    pub target: Vec3,
    pub w: f32,
    pub h: f32,
}

impl Cam3 {
    /// Orbit camera in the kit's world axes: `x` east, `y` north, `z` up.
    /// `pitch` is measured from the zenith (0 = straight down, π/2 = horizon);
    /// `yaw` turns around the up axis. Looking from the south (yaw = -π/2)
    /// gives a north-up map in near-top-down views.
    pub fn orbit(target: Vec3, yaw: f32, pitch: f32, distance: f32, w: usize, h: usize) -> Self {
        let pos = target
            + Vec3::new(
                distance * pitch.sin() * yaw.cos(),
                distance * pitch.sin() * yaw.sin(),
                distance * pitch.cos(),
            );
        let view = Mat4::look_at_rh(pos, target, Vec3::Z);
        let proj = Mat4::perspective_rh(1.05, w as f32 / h as f32, 1.0, 200_000.0);
        Self {
            vp: proj * view,
            pos,
            target,
            w: w as f32,
            h: h as f32,
        }
    }

    pub fn project(&self, p: [f32; 3]) -> Option<([f32; 2], f32)> {
        let v = self.vp * Vec4::new(p[0], p[1], p[2], 1.0);
        if v.w <= 1.0 {
            return None; // at/behind the near plane — projection would explode
        }
        let sx = (v.x / v.w * 0.5 + 0.5) * self.w;
        let sy = (-v.y / v.w * 0.5 + 0.5) * self.h;
        let depth = (Vec3::new(p[0], p[1], p[2]) - self.pos).length();
        Some(([sx, sy], depth))
    }
}

// ── Render3D over the framebuffer ───────────────────────────────────────────

pub struct SwRender3D<'a> {
    pub frame: &'a mut Frame,
    pub cam: Cam3,
    /// unit view direction (pos → target), the near-clip normal
    view_dir: Vec3,
    /// log of recent projections: screen point → view depth (RefCell so the
    /// trait's `&self` project can record — the mapkit kit projects each
    /// world point immediately before drawing it).
    log: std::cell::RefCell<VecDeque<([f32; 2], f32)>>,
}

const LOG_LEN: usize = 256;

impl<'a> SwRender3D<'a> {
    pub fn new(frame: &'a mut Frame, cam: Cam3) -> Self {
        let view_dir = (cam.target - cam.pos).normalize_or_zero();
        Self {
            frame,
            cam,
            view_dir,
            log: std::cell::RefCell::new(VecDeque::with_capacity(LOG_LEN)),
        }
    }

    /// Sutherland–Hodgman clip of a world polygon against the near plane
    /// (20 m in front of the camera) — kills the projection explosions the
    /// streak artefacts came from.
    pub fn clip_near(&self, pts3: &[[f32; 3]]) -> Vec<[f32; 3]> {
        const NEAR: f32 = 20.0;
        let plane = self.cam.pos + self.view_dir * NEAR;
        let n = self.view_dir;
        let side = |p: &[f32; 3]| -> f32 {
            (p[0] - plane.x) * n.x + (p[1] - plane.y) * n.y + (p[2] - plane.z) * n.z
        };
        let mut out = Vec::with_capacity(pts3.len() + 2);
        let k = pts3.len();
        for i in 0..k {
            let a = pts3[i];
            let b = pts3[(i + 1) % k];
            let da = side(&a);
            let db = side(&b);
            if da >= 0.0 {
                out.push(a);
            }
            if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
                let t = da / (da - db);
                out.push([
                    a[0] + (b[0] - a[0]) * t,
                    a[1] + (b[1] - a[1]) * t,
                    a[2] + (b[2] - a[2]) * t,
                ]);
            }
        }
        out
    }

    fn remember(&self, s: [f32; 2], d: f32) {
        let mut log = self.log.borrow_mut();
        if log.len() >= LOG_LEN {
            log.pop_front();
        }
        log.push_back((s, d));
    }

    /// Kit stroke widths assume a street-level view; from kilometres away a
    /// fixed 1 px centre line is wider than the whole road. Shrink strokes
    /// with distance (floor 0.6 px so lane markings stay visible at all).
    fn scaled_width(&self, width: f32, depth: f32) -> f32 {
        let scale = (500.0 / depth.max(1.0)).min(1.0);
        (width * scale).max(0.6)
    }

    /// Depth of the most recent projection within half a pixel of `s`.
    fn logged_depth(&self, s: [f32; 2]) -> Option<f32> {
        self.log
            .borrow()
            .iter()
            .rev()
            .find(|(q, _)| (q[0] - s[0]).abs() < 0.75 && (q[1] - s[1]).abs() < 0.75)
            .map(|(_, d)| *d)
    }

    /// Resolve depths for a screen polygon: logged where possible, otherwise
    /// the caller's depth, otherwise the mean of the found ones.
    fn resolve(&self, points: &[[f32; 2]], fallback: f32) -> Vec<f32> {
        let mut out = Vec::with_capacity(points.len());
        let mut sum = 0.0;
        let mut n = 0;
        for p in points {
            match self.logged_depth(*p) {
                Some(d) => {
                    out.push(d);
                    sum += d;
                    n += 1;
                }
                None => out.push(fallback),
            }
        }
        let mean = if n > 0 { sum / n as f32 } else { fallback };
        for d in out.iter_mut() {
            if *d <= 0.0 {
                *d = mean.max(1.0);
            }
        }
        out
    }

    /// Texture-mapped ground quad: a tile (or a piece of one).
    pub fn ground_quad(&mut self, corners: [[f32; 3]; 4], uv: [[f32; 2]; 4], img: &TileBitmap) {
        let mut s = [[0.0f32; 2]; 4];
        let mut d = [0.0f32; 4];
        for i in 0..4 {
            let Some((p, dep)) = self.cam.project(corners[i]) else { return };
            s[i] = p;
            d[i] = dep;
        }
        self.frame
            .tri_tex([s[0], s[1], s[2]], [uv[0], uv[1], uv[2]], [d[0], d[1], d[2]], img);
        self.frame
            .tri_tex([s[0], s[2], s[3]], [uv[0], uv[2], uv[3]], [d[0], d[2], d[3]], img);
    }
}

impl Render3D for SwRender3D<'_> {
    fn project(&self, p: [f32; 3]) -> Option<([f32; 2], f32)> {
        let hit = self.cam.project(p)?;
        self.remember(hit.0, hit.1);
        Some(hit)
    }

    fn fill_screen_polygon(&mut self, points: &[[f32; 2]], color: u32, fallback: f32) {
        if points.len() < 3 {
            return;
        }
        let c = [(color >> 16) as u8, (color >> 8) as u8, color as u8];
        let depths = self.resolve(points, fallback);
        let v0 = points[0];
        let d0 = depths[0];
        for i in 1..points.len() - 1 {
            self.frame
                .tri([v0, points[i], points[i + 1]], [d0, depths[i], depths[i + 1]], c);
        }
    }

    fn stroke_screen_polyline(&mut self, points: &[[f32; 2]], width: f32, color: u32) {
        if points.len() < 2 {
            return;
        }
        let c = [(color >> 16) as u8, (color >> 8) as u8, color as u8];
        for w in points.windows(2) {
            let za = self.logged_depth(w[0]).unwrap_or(1.0);
            let zb = self.logged_depth(w[1]).unwrap_or(1.0);
            let w_eff = self.scaled_width(width, (za + zb) * 0.5);
            self.frame.thick_line(w[0], w[1], za, zb, w_eff, c);
        }
    }

    fn line_segment_screen(&mut self, a: [f32; 2], b: [f32; 2], width: f32, color: u32) {
        let c = [(color >> 16) as u8, (color >> 8) as u8, color as u8];
        let za = self.logged_depth(a).unwrap_or(1.0);
        let zb = self.logged_depth(b).unwrap_or(1.0);
        let w_eff = self.scaled_width(width, (za + zb) * 0.5);
        self.frame.thick_line(a, b, za, zb, w_eff, c);
    }

    fn text(&mut self, _pos: [f32; 2], _label: &str, _size: f32, _color: u32) {
        // no fonts in the headless renderer
    }
}

// ── 2D ortho camera + Render2D over the framebuffer ────────────────────────

pub struct OrthoCam {
    pub center: [f64; 2],
    pub scale: f64,
    pub w: usize,
    pub h: usize,
}

impl OrthoCam {
    pub fn project(&self, p: [f64; 2]) -> [f32; 2] {
        let sx = ((p[0] - self.center[0]) * self.scale) as f32 + self.w as f32 / 2.0;
        let sy = (-(p[1] - self.center[1]) * self.scale) as f32 + self.h as f32 / 2.0;
        [sx, sy]
    }
}

pub struct SwRender2D<'a> {
    pub frame: &'a mut Frame,
    pub cam: OrthoCam,
}

impl Render2D for SwRender2D<'_> {
    fn fill_polygon(&mut self, points: &[[f64; 2]], color: u32) {
        if points.len() < 3 {
            return;
        }
        let c = [(color >> 16) as u8, (color >> 8) as u8, color as u8];
        let screen: Vec<[f32; 2]> = points.iter().map(|p| self.cam.project(*p)).collect();
        for t in mapkit::geom::triangulate(points) {
            let (ia, ib, ic) = (t[0], t[1], t[2]);
            if ia < screen.len() && ib < screen.len() && ic < screen.len() {
                self.frame
                    .tri([screen[ia], screen[ib], screen[ic]], [1.0; 3], c);
            }
        }
    }

    fn stroke_polyline(&mut self, points: &[[f64; 2]], width: f32, color: u32) {
        if points.len() < 2 {
            return;
        }
        let c = [(color >> 16) as u8, (color >> 8) as u8, color as u8];
        let screen: Vec<[f32; 2]> = points.iter().map(|p| self.cam.project(*p)).collect();
        for w in screen.windows(2) {
            self.frame.thick_line(w[0], w[1], 1.0, 1.0, width.max(1.0), c);
        }
    }

    fn line_segment(&mut self, a: [f64; 2], b: [f64; 2], width: f32, color: u32) {
        let c = [(color >> 16) as u8, (color >> 8) as u8, color as u8];
        let (sa, sb) = (self.cam.project(a), self.cam.project(b));
        self.frame.thick_line(sa, sb, 1.0, 1.0, width.max(1.0), c);
    }

    fn fill_circle(&mut self, center: [f64; 2], radius: f64, color: u32) {
        let c = [(color >> 16) as u8, (color >> 8) as u8, color as u8];
        let s = self.cam.project(center);
        let r = (radius * self.cam.scale).max(2.0);
        for dy in -(r as i64)..=(r as i64) {
            for dx in -(r as i64)..=(r as i64) {
                if (dx * dx + dy * dy) as f64 <= r * r {
                    self.frame.put(s[0] as i64 + dx, s[1] as i64 + dy, 1.0, c);
                }
            }
        }
    }
}
