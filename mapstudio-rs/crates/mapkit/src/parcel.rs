//! Property lines — cadastral parcels traced on the mercator map reference.
//!
//! A parcel is a closed polygon in world metres with an owner label, a
//! reference number and a colour. Traced on the shiftable tile background, it
//! is the layer that turns a street map into a land registry: the map tells
//! you where you are, the parcel tells you what is whose.

use serde::{Deserialize, Serialize};

use crate::model::new_id;

/// A closed property boundary.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Parcel {
    pub id: String,
    /// Plot name / owner / registry label.
    pub label: String,
    /// Registry reference (plot number, block, LR number…).
    pub reference: String,
    /// Boundary, world metres, x east / y north. Last point joins the first.
    pub points: Vec<[f64; 2]>,
    /// Stroke + fill colour, sRGB bytes.
    #[serde(default = "default_color")]
    pub color: [u8; 3],
    /// Filled or outline-only.
    #[serde(default = "default_true")]
    pub filled: bool,
}

fn default_color() -> [u8; 3] {
    [220, 70, 60]
}

fn default_true() -> bool {
    true
}

impl Parcel {
    pub fn new(points: Vec<[f64; 2]>, label: impl Into<String>) -> Self {
        Self {
            id: new_id("parcel"),
            label: label.into(),
            reference: String::new(),
            points,
            color: default_color(),
            filled: true,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.points.len() >= 3
    }

    /// Signed area, m² (positive = counter-clockwise).
    pub fn area(&self) -> f64 {
        let n = self.points.len();
        if n < 3 {
            return 0.0;
        }
        let mut s = 0.0;
        for i in 0..n {
            let a = self.points[i];
            let b = self.points[(i + 1) % n];
            s += a[0] * b[1] - b[0] * a[1];
        }
        s * 0.5
    }

    /// Area magnitude in m².
    pub fn area_abs(&self) -> f64 {
        self.area().abs()
    }

    /// Centroid of the polygon (for the label).
    pub fn centroid(&self) -> [f64; 2] {
        let n = self.points.len();
        if n == 0 {
            return [0.0, 0.0];
        }
        let mut sx = 0.0;
        let mut sy = 0.0;
        for p in &self.points {
            sx += p[0];
            sy += p[1];
        }
        [sx / n as f64, sy / n as f64]
    }

    /// Nearest distance from `p` to the boundary — for picking.
    pub fn distance_to_boundary(&self, p: [f64; 2]) -> f64 {
        let n = self.points.len();
        if n < 2 {
            let Some(q) = self.points.first() else { return f64::INFINITY };
            return ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
        }
        let mut best = f64::INFINITY;
        for i in 0..n {
            let a = self.points[i];
            let b = self.points[(i + 1) % n];
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let seg2 = dx * dx + dy * dy;
            let f = if seg2 > 1e-12 {
                (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / seg2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let cx = a[0] + dx * f;
            let cy = a[1] + dy * f;
            let d = ((p[0] - cx).powi(2) + (p[1] - cy).powi(2)).sqrt();
            best = best.min(d);
        }
        best
    }

    /// Point-in-polygon (ray cast) — for testing whether a click lands inside.
    pub fn contains(&self, p: [f64; 2]) -> bool {
        let n = self.points.len();
        let mut inside = false;
        let mut j = n - 1;
        for i in 0..n {
            let a = self.points[i];
            let b = self.points[j];
            if (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1] + f64::MIN_POSITIVE) + a[0]
            {
                inside = !inside;
            }
            j = i;
        }
        inside
    }
}
