//! Where roads meet — the intersection, as Egregoria builds it.
//!
//! Ported from `simulation/src/map/objects/intersection.rs` and the
//! `intersection_mesh` in `native_app/src/rendering/map_rendering/map_mesh.rs`.
//! Two roads crossing used to be two ribbons drawn over each other: the lane
//! markings of one ran across the carriageway of the other, and the corner
//! between them was whatever the two rectangles happened to overlap. What makes
//! Egregoria's junctions read as junctions is two things, and neither is
//! obvious from looking at the result:
//!
//! 1. **Every road stops short of the centre.** The distance it stops short by
//!    is the *interface*, and it is derived from the angle to its neighbours —
//!    two roads meeting at a hairpin need to stop much further back than two
//!    meeting square, or their corners overlap. So the carriageway, its
//!    markings and its edge lines all end before the junction rather than
//!    running through it.
//! 2. **The gap is filled by one polygon**, whose corners are the road ends and
//!    whose edges are splines tangent to each road — the fillet that makes a
//!    turn look turnable instead of a mitre joint.
//!
//! This module is the geometry only: it takes roads and returns junctions,
//! their polygons, and the station ranges each road should not draw. Like the
//! rest of `mapmap-area` it depends on nothing but `serde`, so all of it is
//! testable with arrays of numbers.

use crate::model::Road;

/// Two points this close are the same node, in metres.
///
/// Roads are drawn by snapping to existing nodes, so coincident points are
/// exact — but a scene loaded from a file written at another extent, or a
/// point moved onto a node by hand, lands within a few centimetres. Half a
/// metre is far below any road width and far above any rounding.
pub const NODE_EPS: f64 = 0.5;

/// Shortest distance a road may stop short of a junction centre — Egregoria's
/// `MIN_INTERFACE`.
const MIN_INTERFACE: f64 = 9.0;

/// …and the longest. Without a cap, two roads meeting at a few degrees demand
/// an interface of hundreds of metres and the junction eats both of them.
const MAX_INTERFACE: f64 = 50.0;

/// Spline shape constants, from Egregoria's `turn.rs`. They decide how round
/// the corner fillet is; the values are the ones that make its junctions look
/// the way they do.
const TURN_ANG_ADD: f64 = 0.29;
const TURN_ANG_MUL: f64 = 0.36;
const TURN_MUL: f64 = 0.46;

/// One road arriving at a junction.
#[derive(Clone, Debug, PartialEq)]
pub struct Arm {
    /// Index into the road list the junction was built from.
    pub road: usize,
    /// Station on that road where it meets the junction, metres.
    pub station: f64,
    /// Unit direction leading **away** from the junction along this road.
    pub dir: [f64; 2],
    pub width: f64,
    /// How far back from the centre this road stops.
    pub interface: f64,
    /// Whether this arm leads forward along its road (toward higher stations)
    /// rather than back toward station zero. An interior node has one of each.
    pub forward: bool,
}

/// A set of road ends meeting at one point.
#[derive(Clone, Debug, PartialEq)]
pub struct Junction {
    pub pos: [f64; 2],
    /// Sorted by heading, counter-clockwise. The polygon walk depends on it.
    pub arms: Vec<Arm>,
}

impl Junction {
    /// The station range road `road` must **not** draw, because the junction
    /// covers it. `None` if that road does not meet this junction.
    ///
    /// A road passing *through* a junction (a T, where the through road has a
    /// node in the middle) contributes two arms, so this returns the union —
    /// one gap spanning both.
    pub fn gap(&self, road: usize) -> Option<(f64, f64)> {
        let mut range: Option<(f64, f64)> = None;
        for a in self.arms.iter().filter(|a| a.road == road) {
            // The arm's direction is away from the centre, so the interface
            // extends from the station in that direction — which for a `dir`
            // pointing forward along the road is +, and backward is −. The
            // sign is recovered from the station: an arm at station 0 can only
            // extend forwards.
            let (lo, hi) = (a.station, a.station + a.interface);
            let (lo, hi) = if a.forward { (lo, hi) } else { (a.station - a.interface, a.station) };
            range = Some(match range {
                Some((l, h)) => (l.min(lo), h.max(hi)),
                None => (lo, hi),
            });
        }
        range
    }

    /// The junction pad: a closed polygon in plan, metres.
    ///
    /// Corners are the road ends at their interface distance; the edges
    /// between consecutive roads are the splines that make the fillet. With a
    /// single arm (a dead end) it is a simple cap.
    pub fn polygon(&self) -> Vec<[f64; 2]> {
        const SPLINE_STEPS: usize = 8;
        let mut out: Vec<[f64; 2]> = Vec::new();
        if self.arms.is_empty() {
            return out;
        }
        if self.arms.len() == 1 {
            // Nothing to fillet to; a rounded cap over the road end.
            let a = &self.arms[0];
            let p = self.end_of(a);
            let (l, r) = (offset(p, a.dir, a.width * 0.5), offset(p, a.dir, -a.width * 0.5));
            out.push(l);
            for k in 1..SPLINE_STEPS {
                let t = k as f64 / SPLINE_STEPS as f64;
                let ang = std::f64::consts::PI * t;
                let s = ang.sin();
                let c = ang.cos();
                let back = [-a.dir[0], -a.dir[1]];
                out.push([
                    self.pos[0] + back[0] * a.interface * (1.0 - c) * 0.5
                        + (-a.dir[1]) * a.width * 0.5 * (1.0 - 2.0 * t).signum() * s.abs(),
                    self.pos[1] + back[1] * a.interface * (1.0 - c) * 0.5
                        + a.dir[0] * a.width * 0.5 * (1.0 - 2.0 * t).signum() * s.abs(),
                ]);
            }
            out.push(r);
            return out;
        }

        for i in 0..self.arms.len() {
            let a = &self.arms[i];
            let b = &self.arms[(i + 1) % self.arms.len()];

            // `left` of this arm, looking into the junction, and `right` of the
            // next one — the two corners the fillet joins. Egregoria's
            // `perpendicular` is (y, −x), and the orientations are the road
            // direction reversed for the first and kept for the second.
            let into = [-a.dir[0], -a.dir[1]];
            let left = offset_perp(self.end_of(a), into, a.width * 0.5);
            let right = offset_perp(self.end_of(b), b.dir, b.width * 0.5);

            out.push(left);
            let ang = angle_between(into, b.dir);
            let dist = dist2(left, right).sqrt() * (TURN_ANG_ADD + ang.abs() * TURN_ANG_MUL) * TURN_MUL;
            let d0 = [into[0] * dist, into[1] * dist];
            let d1 = [b.dir[0] * dist, b.dir[1] * dist];
            for k in 1..SPLINE_STEPS {
                let t = k as f64 / SPLINE_STEPS as f64;
                out.push(hermite2(left, right, d0, d1, t));
            }
            out.push(right);
        }
        out
    }

    /// Where an arm's carriageway ends, in plan.
    pub fn end_of(&self, a: &Arm) -> [f64; 2] {
        [
            self.pos[0] + a.dir[0] * a.interface,
            self.pos[1] + a.dir[1] * a.interface,
        ]
    }

    /// The largest interface at this junction — how far its influence reaches.
    pub fn radius(&self) -> f64 {
        self.arms.iter().map(|a| a.interface).fold(0.0, f64::max)
    }
}

/// Find every junction in a road list.
///
/// A junction is any point where two different roads share a node, or where one
/// road's end lands on another road's interior node. Roads are drawn with
/// snapping, so "share a node" is an exact test in practice and [`NODE_EPS`]
/// only covers files and hand-moved points.
pub fn junctions(roads: &[Road]) -> Vec<Junction> {
    // Collect every node of every road, then cluster.
    struct Node {
        road: usize,
        idx: usize,
        pos: [f64; 2],
        station: f64,
    }
    let mut nodes: Vec<Node> = Vec::new();
    for (ri, r) in roads.iter().enumerate() {
        if r.points.len() < 2 {
            continue;
        }
        let stations = r.node_stations();
        for (i, p) in r.points.iter().enumerate() {
            nodes.push(Node { road: ri, idx: i, pos: *p, station: stations[i] });
        }
    }

    let mut used = vec![false; nodes.len()];
    let mut out = Vec::new();
    for i in 0..nodes.len() {
        if used[i] {
            continue;
        }
        let mut cluster = vec![i];
        for j in (i + 1)..nodes.len() {
            if used[j] {
                continue;
            }
            if dist2(nodes[i].pos, nodes[j].pos) <= NODE_EPS * NODE_EPS {
                cluster.push(j);
                used[j] = true;
            }
        }
        used[i] = true;

        // A node shared by only one road, in the middle of it, is just a bend;
        // at its end it is a dead end. Neither is a junction.
        let distinct_roads: std::collections::BTreeSet<usize> =
            cluster.iter().map(|&k| nodes[k].road).collect();
        if distinct_roads.len() < 2 {
            continue;
        }

        let pos = nodes[cluster[0]].pos;
        let mut arms = Vec::new();
        for &k in &cluster {
            let n = &nodes[k];
            let road = &roads[n.road];
            // One arm per direction the road leaves in: an end node leaves one
            // way, an interior node two.
            if n.idx > 0 {
                if let Some(dir) = unit(road.points[n.idx - 1], n.pos) {
                    arms.push(Arm {
                        road: n.road,
                        station: n.station,
                        dir,
                        width: road.width,
                        interface: 0.0,
                        forward: false,
                    });
                }
            }
            if n.idx + 1 < road.points.len() {
                if let Some(dir) = unit(road.points[n.idx + 1], n.pos) {
                    arms.push(Arm {
                        road: n.road,
                        station: n.station,
                        dir,
                        width: road.width,
                        interface: 0.0,
                        forward: true,
                    });
                }
            }
        }
        if arms.len() < 2 {
            continue;
        }
        // Counter-clockwise by heading. The polygon walk assumes it, and so
        // does the neighbour-pair interface calculation.
        arms.sort_by(|a, b| {
            let (x, y) = (a.dir[1].atan2(a.dir[0]), b.dir[1].atan2(b.dir[0]));
            x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut j = Junction { pos, arms };
        update_interfaces(&mut j);
        out.push(j);
    }
    out
}

/// Egregoria's `update_interface_radius`, for the general case.
///
/// Each road starts at its own minimum, then every neighbouring pair raises
/// both of them to whatever their angle demands. The `clamp(0, 1)` on the dot
/// product is load-bearing: two arms pointing opposite ways (a road passing
/// straight through) would otherwise divide by a sine of zero and demand the
/// 50 m cap, putting a 100 m hole in a straight road.
fn update_interfaces(j: &mut Junction) {
    for a in &mut j.arms {
        a.interface = empty_interface(a.width);
    }
    let n = j.arms.len();
    for i in 0..n {
        let k = (i + 1) % n;
        let (w1, d1) = (j.arms[i].width, j.arms[i].dir);
        let (w2, d2) = (j.arms[k].width, j.arms[k].dir);
        let min_dist = interface_formula(w1, w2, d1, d2);
        j.arms[i].interface = j.arms[i].interface.max(min_dist);
        j.arms[k].interface = j.arms[k].interface.max(min_dist);
    }
}

fn empty_interface(width: f64) -> f64 {
    (width * 0.8).max(MIN_INTERFACE)
}

fn interface_formula(w1: f64, w2: f64, d1: [f64; 2], d2: [f64; 2]) -> f64 {
    let (h1, h2) = (w1 * 0.5, w2 * 0.5);
    let w = (h1 * h1 + h2 * h2).sqrt();
    let d = (d1[0] * d2[0] + d1[1] * d2[1]).clamp(0.0, 1.0);
    let sin = (1.0 - d * d).sqrt();
    if sin < 1e-6 {
        return MAX_INTERFACE;
    }
    (w * 1.1 / sin).min(MAX_INTERFACE)
}

fn unit(from: [f64; 2], at: [f64; 2]) -> Option<[f64; 2]> {
    let (dx, dy) = (from[0] - at[0], from[1] - at[1]);
    let len = (dx * dx + dy * dy).sqrt();
    (len > 1e-6).then(|| [dx / len, dy / len])
}

fn dist2(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

fn angle_between(a: [f64; 2], b: [f64; 2]) -> f64 {
    let dot = (a[0] * b[0] + a[1] * b[1]).clamp(-1.0, 1.0);
    dot.acos()
}

/// Offset along the direction itself.
fn offset(p: [f64; 2], dir: [f64; 2], by: f64) -> [f64; 2] {
    [p[0] + dir[0] * by, p[1] + dir[1] * by]
}

/// Offset by `by` along the perpendicular of `dir` — Egregoria's `(y, −x)`.
fn offset_perp(p: [f64; 2], dir: [f64; 2], by: f64) -> [f64; 2] {
    [p[0] + dir[1] * by, p[1] - dir[0] * by]
}

fn hermite2(p0: [f64; 2], p1: [f64; 2], m0: [f64; 2], m1: [f64; 2], t: f64) -> [f64; 2] {
    let (t2, t3) = (t * t, t * t * t);
    let a = 2.0 * t3 - 3.0 * t2 + 1.0;
    let b = t3 - 2.0 * t2 + t;
    let c = -2.0 * t3 + 3.0 * t2;
    let d = t3 - t2;
    [
        a * p0[0] + b * m0[0] + c * p1[0] + d * m1[0],
        a * p0[1] + b * m0[1] + c * p1[1] + d * m1[1],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn road(points: Vec<[f64; 2]>, width: f64) -> Road {
        Road::with_points(points, width)
    }

    #[test]
    fn two_roads_that_never_touch_have_no_junction() {
        let rs = vec![
            road(vec![[0.0, 0.0], [100.0, 0.0]], 12.0),
            road(vec![[0.0, 500.0], [100.0, 500.0]], 12.0),
        ];
        assert!(junctions(&rs).is_empty());
    }

    #[test]
    fn a_bend_in_one_road_is_not_a_junction() {
        let rs = vec![road(vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]], 12.0)];
        assert!(junctions(&rs).is_empty());
    }

    /// Two roads sharing an end node: a corner. Two arms, and both stop short.
    #[test]
    fn two_roads_meeting_end_to_end_make_a_two_arm_junction() {
        let rs = vec![
            road(vec![[-100.0, 0.0], [0.0, 0.0]], 12.0),
            road(vec![[0.0, 0.0], [0.0, 100.0]], 12.0),
        ];
        let js = junctions(&rs);
        assert_eq!(js.len(), 1);
        assert_eq!(js[0].arms.len(), 2);
        assert_eq!(js[0].pos, [0.0, 0.0]);
        // Square corner: the interface is the width-derived minimum, not the cap.
        for a in &js[0].arms {
            assert!(a.interface >= MIN_INTERFACE, "{}", a.interface);
            assert!(a.interface < MAX_INTERFACE, "{}", a.interface);
        }
    }

    /// **The T.** One road ends on another road's interior node, so the through
    /// road contributes two arms and the junction has three.
    #[test]
    fn a_road_ending_on_another_road_makes_a_three_arm_junction() {
        let rs = vec![
            road(vec![[-100.0, 0.0], [0.0, 0.0], [100.0, 0.0]], 12.0),
            road(vec![[0.0, 0.0], [0.0, 100.0]], 12.0),
        ];
        let js = junctions(&rs);
        assert_eq!(js.len(), 1, "{js:#?}");
        assert_eq!(js[0].arms.len(), 3);

        // The through road is gapped on both sides of the node, in one range.
        let (lo, hi) = js[0].gap(0).expect("through road is gapped");
        assert!(lo < 100.0 && hi > 100.0, "gap {lo}..{hi} does not straddle the node");
        // The side road is gapped from its start only.
        let (lo, hi) = js[0].gap(1).expect("side road is gapped");
        assert_eq!(lo, 0.0);
        assert!(hi > 0.0);
    }

    /// The straight-through pair must not demand the 50 m cap — the
    /// `clamp(0, 1)` on the dot product is what prevents it, and losing it puts
    /// a 100 m hole in every crossroads.
    #[test]
    fn opposite_arms_do_not_blow_the_interface_up() {
        let d = interface_formula(12.0, 12.0, [1.0, 0.0], [-1.0, 0.0]);
        assert!(d < 20.0, "opposite arms demanded {d} m");
    }

    /// A hairpin does: two roads leaving at a few degrees genuinely need to
    /// stop a long way back or their carriageways overlap.
    #[test]
    fn a_shallow_fork_needs_a_long_interface() {
        let d = interface_formula(12.0, 12.0, [1.0, 0.0], [0.996, 0.087]);
        assert!(d > 50.0 - 1e-6, "shallow fork only asked for {d} m");
    }

    #[test]
    fn the_pad_is_a_closed_ring_around_the_centre() {
        let rs = vec![
            road(vec![[-100.0, 0.0], [0.0, 0.0], [100.0, 0.0]], 12.0),
            road(vec![[0.0, 0.0], [0.0, 100.0]], 12.0),
        ];
        let js = junctions(&rs);
        let poly = js[0].polygon();
        assert!(poly.len() >= 9, "only {} points", poly.len());
        // Every point is within the junction's reach, and the ring encloses the
        // centre — a polygon that misses the middle leaves a hole in the road.
        let r = js[0].radius();
        for p in &poly {
            assert!(dist2(*p, js[0].pos).sqrt() <= r * 2.0 + 1.0);
        }
        assert!(encloses(&poly, js[0].pos), "the pad does not cover the centre");
    }

    /// Winding number, so the ring is tested rather than its bounding box.
    fn encloses(poly: &[[f64; 2]], p: [f64; 2]) -> bool {
        let mut inside = false;
        let n = poly.len();
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            if (a[1] > p[1]) != (b[1] > p[1]) {
                let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                if p[0] < x {
                    inside = !inside;
                }
            }
        }
        inside
    }
}
