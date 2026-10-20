//! Drawing traits and road/bridge rendering.
//!
//! mapmap-area is consumed by three apps on three incompatible egui stacks, so
//! instead of depending on egui directly we define thin [`Render2D`] /
//! [`Render3D`] traits.  Each shell implements them once with its own egui
//! version, then calls [`draw_road_2d`] / [`draw_road_3d`] which do all the
//! geometry and colour decisions.

pub mod camera;
pub mod road2d;
pub mod road3d;

use crate::model::RoadSurface;

// ── colour helpers ──────────────────────────────────────────────────────────

/// sRGB `[r, g, b]` bytes packed into a u32 for fast comparison / hashing.
pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) << 16 | (g as u32) << 8 | b as u32
}

/// Road surface → sRGB fill colour as a packed u32.
pub fn surface_fill(surf: RoadSurface) -> u32 {
    let c = surf.color_rgb();
    rgb(c[0], c[1], c[2])
}

pub const STEEL: u32 = rgb(188, 196, 204);
pub const CABLE: u32 = rgb(210, 220, 230);
pub const PIER: u32 = rgb(140, 146, 152);
pub const CENTRE_LINE: u32 = rgb(214, 180, 60);
pub const WHITE_LINE: u32 = rgb(220, 220, 215);
pub const DECK_FILL: u32 = rgb(107, 107, 117);
pub const RAIL_FILL: u32 = rgb(178, 178, 189);
pub const PILLAR_FILL: u32 = rgb(128, 128, 133);
pub const PYLON_COLOR: u32 = rgb(219, 219, 209);
pub const CABLE_COLOR: u32 = rgb(235, 240, 235);

// ── 2D trait ────────────────────────────────────────────────────────────────

/// Minimal 2D rendering surface that mapmap-area draws onto.
///
/// Coordinates are in world metres (`[x_east, y_north]`); the implementor
/// maps them to screen pixels.
pub trait Render2D {
    /// Filled polygon (convex, winding order doesn't matter).
    fn fill_polygon(&mut self, points: &[[f64; 2]], color: u32);

    /// Stroked polyline.
    fn stroke_polyline(&mut self, points: &[[f64; 2]], width: f32, color: u32);

    /// Single line segment.
    fn line_segment(&mut self, a: [f64; 2], b: [f64; 2], width: f32, color: u32);

    /// Filled circle (for road-end caps, lane arrows, etc.).
    fn fill_circle(&mut self, center: [f64; 2], radius: f64, color: u32);
}

// ── 3D trait ────────────────────────────────────────────────────────────────

/// 3D rendering surface with perspective projection.
///
/// World space is `[x_east, y_north, z_up]` metres.
pub trait Render3D {
    /// Project a world point to screen coordinates.
    /// Returns `None` if the point is behind the camera.
    fn project(&self, p: [f32; 3]) -> Option<([f32; 2], f32)>;

    /// Filled polygon from screen-space points.
    fn fill_screen_polygon(&mut self, points: &[[f32; 2]], color: u32, depth: f32);

    /// Stroked polyline in screen space.
    fn stroke_screen_polyline(&mut self, points: &[[f32; 2]], width: f32, color: u32);

    /// Single line segment in screen space.
    fn line_segment_screen(&mut self, a: [f32; 2], b: [f32; 2], width: f32, color: u32);

    /// Text label at a screen position.
    fn text(&mut self, pos: [f32; 2], label: &str, size: f32, color: u32);
}
