//! The three vector operations the road generator needs.
//!
//! `mapmap-area` deliberately has no math dependency (see the crate docs: three
//! shells, three incompatible egui stacks, one data crate), and the port of
//! Godot's `segment_geo.gd` needs exactly cross, dot and normalise. A `glam`
//! dependency for that would be the first non-serde dependency in the crate.
//!
//! World space matches the rest of `mapmap-area`: `[x_east, y_north, z_up]`,
//! metres. Godot's road generator is Y-up with `basis.z` forward, so the port
//! reads "up" as `+z` and "forward" as the point's heading in the ground plane.

/// `[x_east, y_north, z_up]`, metres.
pub type V3 = [f64; 3];

pub const UP: V3 = [0.0, 0.0, 1.0];

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn mul(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn len(a: V3) -> f64 {
    dot(a, a).sqrt()
}

/// Unit vector, or `[0, 0, 0]` for a zero-length input — a normalise that
/// returns NaN puts NaN in the vertex buffer, and a NaN vertex takes the whole
/// mesh with it rather than one triangle.
pub fn norm(a: V3) -> V3 {
    let l = len(a);
    if l < 1e-12 {
        [0.0, 0.0, 0.0]
    } else {
        mul(a, 1.0 / l)
    }
}

pub fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub fn lerp3(a: V3, b: V3, t: f64) -> V3 {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}

/// Godot's `ease(t, -2)` — the S-curve `RoadSegment` uses to blend the two
/// endpoints' cross-sections along a segment.
pub fn ease_smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        0.5 * (2.0 * t) * (2.0 * t)
    } else {
        1.0 - 0.5 * (2.0 * (1.0 - t)) * (2.0 * (1.0 - t))
    }
}

/// A cubic bezier sampled by **arc length**, like Godot's `Curve3D` with its
/// baked cache.
///
/// Sampling a bezier by its parameter `t` puts the loop cuts closer together
/// where the curve is tight, which is the opposite of what a road wants: the
/// density setting is a distance in metres, so the cuts have to be evenly
/// spaced along the road, not along the parameter.
#[derive(Clone, Debug)]
pub struct BakedCurve {
    /// `(arc length so far, position)`.
    samples: Vec<(f64, V3)>,
    total: f64,
}

impl BakedCurve {
    /// `p0`/`p1` are the endpoints, `out0`/`in1` the bezier control points —
    /// the endpoints displaced by their `next_mag`/`prior_mag` handles.
    pub fn new(p0: V3, out0: V3, in1: V3, p1: V3) -> Self {
        const SEGS: usize = 64;
        let mut samples = Vec::with_capacity(SEGS + 1);
        let mut acc = 0.0;
        let mut prev = p0;
        samples.push((0.0, p0));
        for i in 1..=SEGS {
            let t = i as f64 / SEGS as f64;
            let inv = 1.0 - t;
            let p = add(
                add(mul(p0, inv * inv * inv), mul(out0, 3.0 * inv * inv * t)),
                add(mul(in1, 3.0 * inv * t * t), mul(p1, t * t * t)),
            );
            acc += len(sub(p, prev));
            samples.push((acc, p));
            prev = p;
        }
        Self { samples, total: acc }
    }

    pub fn total(&self) -> f64 {
        self.total
    }

    /// Position at `dist` metres along the curve (clamped to both ends).
    pub fn sample(&self, dist: f64) -> V3 {
        let d = dist.clamp(0.0, self.total);
        let idx = self.samples.partition_point(|(l, _)| *l < d);
        if idx == 0 {
            return self.samples[0].1;
        }
        if idx >= self.samples.len() {
            return self.samples[self.samples.len() - 1].1;
        }
        let (l0, p0) = self.samples[idx - 1];
        let (l1, p1) = self.samples[idx];
        let f = if l1 > l0 { (d - l0) / (l1 - l0) } else { 0.0 };
        lerp3(p0, p1, f)
    }

    /// Position at fraction `t` of the total length.
    pub fn sample_t(&self, t: f64) -> V3 {
        self.sample(t.clamp(0.0, 1.0) * self.total)
    }

    /// Unit tangent at `dist`, by central difference.
    pub fn tangent(&self, dist: f64) -> V3 {
        const H: f64 = 0.05;
        let a = self.sample((dist - H).max(0.0));
        let b = self.sample((dist + H).min(self.total));
        let t = norm(sub(b, a));
        if len(t) < 0.5 {
            [1.0, 0.0, 0.0]
        } else {
            t
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A straight bezier is sampled at even metre intervals, which is the whole
    /// point of baking: `density` is metres, not parameter.
    #[test]
    fn a_baked_curve_samples_by_arc_length() {
        let c = BakedCurve::new([0.0; 3], [10.0, 0.0, 0.0], [90.0, 0.0, 0.0], [100.0, 0.0, 0.0]);
        assert!((c.total() - 100.0).abs() < 1e-6);
        assert!((c.sample(25.0)[0] - 25.0).abs() < 1e-3);
        assert!((c.sample(75.0)[0] - 75.0).abs() < 1e-3);
        // Off both ends clamps rather than extrapolating.
        assert!((c.sample(-5.0)[0]).abs() < 1e-9);
        assert!((c.sample(500.0)[0] - 100.0).abs() < 1e-6);
    }

    #[test]
    fn the_tangent_follows_the_curve_round_a_corner() {
        let c = BakedCurve::new(
            [0.0, 0.0, 0.0],
            [50.0, 0.0, 0.0],
            [100.0, 50.0, 0.0],
            [100.0, 100.0, 0.0],
        );
        let a = c.tangent(0.0);
        let b = c.tangent(c.total());
        assert!(a[0] > 0.9, "{a:?} should leave heading east");
        assert!(b[1] > 0.9, "{b:?} should arrive heading north");
    }

    #[test]
    fn normalising_zero_does_not_produce_nan() {
        assert_eq!(norm([0.0, 0.0, 0.0]), [0.0, 0.0, 0.0]);
    }
}
