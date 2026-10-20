//! `RoadIntersection` — the centre of a junction between three or more roads.
//!
//! Ports `road_intersection.gd` and the n-gon settings from
//! `procgen/intersection_ngon.gd`. The intersection node is *the middle*: its
//! position is the centre, and it references sibling [`RoadPoint`]s as its
//! edges. The geometry is the n-gon those edges bound, with a filleted corner
//! between each consecutive pair.
//!
//! The one rule worth stating twice, because Godot pushes an error for it in
//! three separate places: **an intersection cannot connect to another
//! intersection.** Two junctions that meet must have a road point between them,
//! or there is no road for the junction geometry to end against.

use serde::{Deserialize, Serialize};

use super::lane::{lane_tag, LaneDir, RoadLane};
use super::math::{add, cross, len, mul, norm, sub, V3};
use super::point::RoadPoint;

/// Fillet shape constants, shared with [`crate::junction`] (Egregoria's
/// `turn.rs`). They decide how round the corner between two branches is.
const TURN_ANG_ADD: f64 = 0.29;
const TURN_ANG_MUL: f64 = 0.36;
const TURN_MUL: f64 = 0.46;

/// Steps per filleted corner. Eight is what the plan-view junction uses, and
/// the two should not disagree about how round a corner is.
const SPLINE_STEPS: usize = 8;

/// Which concentric outline of the pad — see [`RoadIntersection::ring`].
///
/// The three are the road's own cross-section carried round the corner: the
/// carriageway you drive on, the shoulder beside it, and the gutter that drops
/// away at the edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ring {
    /// Carriageway only — lanes, no shoulder.
    Carriageway,
    /// Carriageway plus both shoulders. The pad's kerb line.
    Formation,
    /// …plus the gutter, dropped by the gutter profile.
    Gutter,
}

impl Ring {
    /// Half-width at this ring, and how far it sits below the surface.
    fn half_width(self, p: &RoadPoint) -> (f64, f64) {
        let shoulders = (p.shoulder_width_l + p.shoulder_width_r) * 0.5;
        match self {
            // The median is land, but at a junction it has ended: the pad is
            // one surface and the two carriageways have already merged onto it.
            Ring::Carriageway => (p.width_without_shoulders() * 0.5, 0.0),
            Ring::Formation => (p.width_without_shoulders() * 0.5 + shoulders, 0.0),
            Ring::Gutter => (
                p.width_without_shoulders() * 0.5 + shoulders + p.gutter_profile[0],
                p.gutter_profile[1],
            ),
        }
    }
}

/// How an intersection's geometry is generated — Godot's `IntersectionSettings`
/// resource, of which `IntersectionNGon` is the only concrete subclass shipped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IntersectionKind {
    /// Every edge joined to its neighbours by curved shoulders, forming a
    /// filled n-gon.
    #[default]
    NGon,
}

impl IntersectionKind {
    pub const ALL: [IntersectionKind; 1] = [IntersectionKind::NGon];

    pub fn label(self) -> &'static str {
        match self {
            IntersectionKind::NGon => "N-gon",
        }
    }
}

/// Settings for one intersection's procedural generation.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IntersectionSettings {
    pub kind: IntersectionKind,
    /// Minimum distance a branch point must sit from the centre for the mesh to
    /// be generated — Godot's `get_min_distance_from_intersection_point`,
    /// which the base class leaves at zero and this raises to something a road
    /// can actually fit in.
    pub min_branch_distance: f64,
    /// Width of the stop bar painted across each branch, metres. `0` draws none.
    pub stop_row_size: f64,
}

impl Default for IntersectionSettings {
    fn default() -> Self {
        Self {
            kind: IntersectionKind::NGon,
            // A branch closer to the centre than half its own width has its
            // corners inside the pad, and the fillet folds through itself.
            min_branch_distance: 4.0,
            // Godot's `IntersectionNGon.STOP_ROW_SIZE`.
            stop_row_size: 2.0,
        }
    }
}

/// Centre point of an intersection — Godot `RoadIntersection`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoadIntersection {
    pub name: String,
    pub pos: V3,
    pub create_geo: bool,
    pub flatten_terrain: bool,
    /// Indices into the container's point arena, sorted clockwise about the
    /// centre. The order is load-bearing: the polygon walk and the fillets both
    /// assume consecutive entries are neighbours.
    pub edge_points: Vec<u32>,
    pub settings: IntersectionSettings,
    /// Set when the geometry no longer matches the state.
    #[serde(skip, default = "yes")]
    pub is_dirty: bool,
}

fn yes() -> bool {
    true
}

/// Why an intersection refused a branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchError {
    /// A branch that is itself an intersection.
    IntersectionToIntersection,
    /// Already an edge of this intersection.
    AlreadyConnected,
    /// The point has neither end free.
    PointFullyConnected(String),
    /// No such point in this container.
    NotFound(u32),
    /// Not currently an edge of this intersection.
    NotABranch(u32),
}

impl BranchError {
    /// The message to show the user. Kept close to Godot's `push_error` text,
    /// because the wording is the explanation of the rule.
    pub fn message(&self) -> String {
        match self {
            BranchError::IntersectionToIntersection => {
                "an intersection cannot connect directly to another intersection — \
                 put a road point between them"
                    .into()
            }
            BranchError::AlreadyConnected => "already connected to this intersection".into(),
            BranchError::PointFullyConnected(name) => {
                format!("cannot connect road point {name}: already fully connected")
            }
            BranchError::NotFound(i) => format!("no road point {i} in this container"),
            BranchError::NotABranch(i) => {
                format!("road point {i} is not an edge of this intersection")
            }
        }
    }
}

impl RoadIntersection {
    pub fn new(name: impl Into<String>, pos: V3) -> Self {
        Self {
            name: name.into(),
            pos,
            create_geo: true,
            flatten_terrain: true,
            edge_points: Vec::new(),
            settings: IntersectionSettings::default(),
            is_dirty: true,
        }
    }

    pub fn branch_count(&self) -> usize {
        self.edge_points.len()
    }

    pub fn has_branch(&self, point: u32) -> bool {
        self.edge_points.contains(&point)
    }

    /// Sort the branches clockwise about the centre, seen from above.
    ///
    /// Godot's `_sort_edges_clockwise`. Everything downstream — the pad
    /// polygon, the corner fillets, which branch is "the next one round" —
    /// assumes this order, so it runs after every add and remove rather than
    /// being something a caller can forget.
    pub fn sort_edges_clockwise(&mut self, points: &[RoadPoint]) {
        let centre = self.pos;
        self.edge_points.retain(|i| (*i as usize) < points.len());
        self.edge_points.sort_by(|a, b| {
            let ang = |i: &u32| {
                let d = sub(points[*i as usize].pos, centre);
                // Negated so the sweep runs clockwise in a north-up plan.
                -d[1].atan2(d[0])
            };
            ang(a)
                .partial_cmp(&ang(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    /// Whether every branch is far enough out for the geometry to close —
    /// Godot's `can_generate_mesh`.
    pub fn can_generate_mesh(&self, points: &[RoadPoint]) -> bool {
        if self.edge_points.is_empty() {
            return false;
        }
        self.edge_points.iter().all(|i| {
            points.get(*i as usize).is_some_and(|p| {
                let d = len(sub(p.pos, self.pos));
                d >= self.settings.min_branch_distance.max(p.width_with_shoulders() * 0.5)
            })
        })
    }

    /// The intersection pad as a closed polygon of world points.
    ///
    /// Each branch contributes its two corners; between consecutive branches a
    /// hermite fillet rounds the corner off. With fewer than two branches there
    /// is nothing to fill and the polygon is empty — a one-branch intersection
    /// is a dead end, which is a road-point problem.
    pub fn polygon(&self, points: &[RoadPoint]) -> Vec<V3> {
        self.ring(points, Ring::Formation)
    }

    /// One concentric outline of the pad.
    ///
    /// **The junction is a cross-section too.** A road arrives with a
    /// carriageway, a shoulder either side and a gutter beyond that; a pad built
    /// only to the formation width ends those three at the kerb line and the
    /// shoulders simply stop, which is what makes a junction read as a hole
    /// somebody dropped the roads into. Three concentric rings, built the same
    /// way at three widths, carry the whole section round the corner.
    ///
    /// All rings have the same vertex count and ordering, so the caller can zip
    /// consecutive ones into strips.
    pub fn ring(&self, points: &[RoadPoint], which: Ring) -> Vec<V3> {
        let mut out = Vec::new();
        if self.edge_points.len() < 2 {
            return out;
        }
        let n = self.edge_points.len();
        for k in 0..n {
            let Some(a) = points.get(self.edge_points[k] as usize) else {
                continue;
            };
            let Some(b) = points.get(self.edge_points[(k + 1) % n] as usize) else {
                continue;
            };
            // The two corners the fillet joins: the corner of `a` on the side
            // facing `b`, and the corner of `b` facing back.
            let (a_l, a_r) = branch_corners(a, self.pos, which);
            let (b_l, _) = branch_corners(b, self.pos, which);
            // Clockwise order: leaving `a` we are on its right corner and we
            // arrive at `b`'s left one.
            let from = a_r;
            let to = b_l;
            out.push(a_l);
            out.push(from);

            // **The corner curves inward, not outward.**
            //
            // The tangent at `a`'s corner runs back down `a`'s own carriageway
            // edge — that is, *toward* the centre — and the tangent at `b`'s
            // corner runs back out along `b`. Pointing them sideways instead
            // (the perpendicular) bows the fillet away from the junction, and
            // since the bulge scales with the distance between the two corners
            // it turned a 10 m crossroads into a 60 m blob.
            let da = norm(sub(a.pos, self.pos));
            let db = norm(sub(b.pos, self.pos));
            let ang = angle_between(da, db);
            // Bounded by the branch distances as well as by the gap: a corner
            // fillet cannot be longer than the arms it joins.
            let reach = len(sub(a.pos, self.pos)).min(len(sub(b.pos, self.pos)));
            let dist = (len(sub(to, from)) * (TURN_ANG_ADD + ang.abs() * TURN_ANG_MUL) * TURN_MUL)
                .min(reach * 0.8);
            let m0 = mul(da, -dist);
            let m1 = mul(db, dist);
            for s in 1..SPLINE_STEPS {
                let t = s as f64 / SPLINE_STEPS as f64;
                out.push(hermite(from, to, m0, m1, t));
            }
        }
        out
    }

    /// Whether every branch has a gutter worth drawing.
    pub fn has_gutter(&self, points: &[RoadPoint]) -> bool {
        self.edge_points.iter().any(|i| {
            points
                .get(*i as usize)
                .is_some_and(|p| p.gutter_profile[0].abs() > 1e-6 || p.gutter_profile[1].abs() > 1e-6)
        })
    }

    /// A stop bar across the mouth of each branch: `(left end, right end)` in
    /// world metres, plus the bar's width.
    ///
    /// Godot's `IntersectionNGon.STOP_ROW_SIZE`. A junction with no bar at each
    /// approach reads as a hole in the road rather than a place where traffic
    /// gives way — it is the one marking that says the pad is a junction and
    /// not just untextured ground.
    pub fn stop_bars(&self, points: &[RoadPoint]) -> Vec<([V3; 2], f64)> {
        if self.settings.stop_row_size <= 0.0 {
            return Vec::new();
        }
        let z = self.deck_height(points);
        self.edge_points
            .iter()
            .filter_map(|i| {
                let p = points.get(*i as usize)?;
                let out = norm(sub(p.pos, self.pos));
                let side = norm(cross(out, [0.0, 0.0, 1.0]));
                // The carriageway only — a stop bar does not cross the shoulder.
                let half = p.width_without_shoulders() * 0.5;
                // Set back inside the pad by its own width, so it sits on the
                // junction side of where the lane markings stop.
                let at = add(p.pos, mul(out, -self.settings.stop_row_size));
                let at = [at[0], at[1], z];
                Some((
                    [add(at, mul(side, -half)), add(at, mul(side, half))],
                    self.settings.stop_row_size * 0.25,
                ))
            })
            .collect()
    }

    /// Mean height of the branch ends.
    ///
    /// One flat pad, like Egregoria's single `inter.pos.z`: the branches may
    /// arrive at slightly different levels, and a pad that followed each of them
    /// would be a saddle rather than a junction.
    pub fn deck_height(&self, points: &[RoadPoint]) -> f64 {
        let mut sum = 0.0;
        let mut n = 0;
        for i in &self.edge_points {
            if let Some(p) = points.get(*i as usize) {
                sum += p.pos[2];
                n += 1;
            }
        }
        if n == 0 {
            self.pos[2]
        } else {
            sum / n as f64
        }
    }

    /// The AI lanes crossing this intersection — a simplified port of
    /// `IntersectionNGon.generate_lanes`.
    ///
    /// Every lane entering from one branch is routed to every branch that has an
    /// exit lane, as a hermite curve through the centre. Godot distinguishes the
    /// *primary* (straight through) target from turn lanes so it can merge
    /// surplus lanes; here every movement gets its own path, which produces the
    /// same navigable graph with more lanes in it.
    pub fn generate_lanes(&self, points: &[RoadPoint]) -> Vec<RoadLane> {
        let mut out = Vec::new();
        if self.edge_points.len() < 2 {
            return out;
        }
        for (i, from_idx) in self.edge_points.iter().enumerate() {
            let Some(from) = points.get(*from_idx as usize) else {
                continue;
            };
            // Entering lanes are the ones running **toward** the centre. A
            // branch point faces away from the intersection when its `next` end
            // is the one pointing outward, so "entering" is the reverse set.
            let inward = norm(sub(self.pos, from.pos));
            let facing_in = super::math::dot(from.forward(), inward) > 0.0;
            let entering_dir = if facing_in {
                LaneDir::Forward
            } else {
                LaneDir::Reverse
            };
            let entries: Vec<usize> = from
                .traffic_dir
                .iter()
                .enumerate()
                .filter(|(_, d)| **d == entering_dir)
                .map(|(k, _)| k)
                .collect();
            if entries.is_empty() {
                continue;
            }

            for (j, to_idx) in self.edge_points.iter().enumerate() {
                if i == j {
                    continue;
                }
                let Some(to) = points.get(*to_idx as usize) else {
                    continue;
                };
                let outward = norm(sub(to.pos, self.pos));
                let to_facing_in = super::math::dot(to.forward(), norm(sub(self.pos, to.pos))) > 0.0;
                let exiting_dir = if to_facing_in {
                    LaneDir::Reverse
                } else {
                    LaneDir::Forward
                };
                let exits: Vec<usize> = to
                    .traffic_dir
                    .iter()
                    .enumerate()
                    .filter(|(_, d)| **d == exiting_dir)
                    .map(|(k, _)| k)
                    .collect();
                if exits.is_empty() {
                    continue;
                }

                for (k, entry_lane) in entries.iter().enumerate() {
                    // Surplus entering lanes merge onto the outermost exit.
                    let exit_lane = exits[k.min(exits.len() - 1)];
                    let start = lane_centre(from, *entry_lane);
                    let end = lane_centre(to, exit_lane);
                    let d = len(sub(end, start));
                    let m0 = mul(inward, d * 0.55);
                    let m1 = mul(outward, d * 0.55);
                    let mut curve = Vec::with_capacity(SPLINE_STEPS + 1);
                    for s in 0..=SPLINE_STEPS {
                        let t = s as f64 / SPLINE_STEPS as f64;
                        curve.push(hermite(start, end, m0, m1, t));
                    }
                    out.push(RoadLane {
                        name: format!("{}_{}_{}", self.name, from.name, to.name),
                        curve,
                        direction: LaneDir::Forward,
                        lane_type: from.lanes.get(*entry_lane).copied().unwrap_or_default(),
                        tag: lane_tag(entering_dir, k, ""),
                        prior_tag: lane_tag(entering_dir, k, ""),
                        next_tag: lane_tag(exiting_dir, exit_lane, ""),
                        transition: false,
                        ..Default::default()
                    });
                }
            }
        }
        out
    }
}

/// The two corners of a branch at the given ring, `(left, right)` seen from the
/// intersection looking outward.
fn branch_corners(p: &RoadPoint, centre: V3, which: Ring) -> (V3, V3) {
    let out = norm(sub(p.pos, centre));
    // Perpendicular in the ground plane.
    let side = norm(cross(out, [0.0, 0.0, 1.0]));
    let (half, drop) = which.half_width(p);
    let at = [p.pos[0], p.pos[1], p.pos[2] + drop];
    (add(at, mul(side, -half)), add(at, mul(side, half)))
}

/// Centre of lane `k` on a branch, in world metres.
///
/// Lane 0 is the leftmost, and an offset is left-positive, so the walk runs
/// down from the left edge — the same convention the segment cross-section
/// uses.
fn lane_centre(p: &RoadPoint, k: usize) -> V3 {
    let off = p.width_without_shoulders() * 0.5 - (k as f64 + 0.5) * p.lane_width
        + p.alignment_offset();
    add(p.pos, mul(p.left(), off))
}

fn angle_between(a: V3, b: V3) -> f64 {
    super::math::dot(a, b).clamp(-1.0, 1.0).acos()
}

fn hermite(p0: V3, p1: V3, m0: V3, m1: V3, t: f64) -> V3 {
    let (t2, t3) = (t * t, t * t * t);
    let a = 2.0 * t3 - 3.0 * t2 + 1.0;
    let b = t3 - 2.0 * t2 + t;
    let c = -2.0 * t3 + 3.0 * t2;
    let d = t3 - t2;
    [
        a * p0[0] + b * m0[0] + c * p1[0] + d * m1[0],
        a * p0[1] + b * m0[1] + c * p1[1] + d * m1[1],
        a * p0[2] + b * m0[2] + c * p1[2] + d * m1[2],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four branches, one per compass direction, each 20 m out.
    fn crossroads() -> (RoadIntersection, Vec<RoadPoint>) {
        let pts = vec![
            RoadPoint::new("E", [20.0, 0.0, 0.0], std::f64::consts::PI),
            RoadPoint::new("N", [0.0, 20.0, 0.0], -std::f64::consts::FRAC_PI_2),
            RoadPoint::new("W", [-20.0, 0.0, 0.0], 0.0),
            RoadPoint::new("S", [0.0, -20.0, 0.0], std::f64::consts::FRAC_PI_2),
        ];
        let mut x = RoadIntersection::new("X", [0.0, 0.0, 0.0]);
        x.edge_points = vec![0, 1, 2, 3];
        x.sort_edges_clockwise(&pts);
        (x, pts)
    }

    #[test]
    fn branches_sort_clockwise_from_the_centre() {
        let (x, pts) = crossroads();
        // Clockwise from wherever it starts: consecutive headings decrease.
        let angs: Vec<f64> = x
            .edge_points
            .iter()
            .map(|i| {
                let d = sub(pts[*i as usize].pos, x.pos);
                d[1].atan2(d[0])
            })
            .collect();
        for w in angs.windows(2) {
            assert!(w[1] < w[0] + 1e-9, "{angs:?} is not clockwise");
        }
    }

    /// The pad has to actually enclose the middle, or the junction is a ring of
    /// corners with a hole where the roads meet.
    #[test]
    fn the_pad_encloses_the_centre() {
        let (x, pts) = crossroads();
        let poly = x.polygon(&pts);
        assert!(poly.len() >= 4 * (SPLINE_STEPS + 1), "only {} points", poly.len());
        assert!(encloses(&poly, x.pos), "the pad does not cover the centre");
    }

    /// **The pad is the size of the junction, not a blob around it.**
    ///
    /// The fillet used to leave each corner along the *perpendicular*, which
    /// bows it away from the centre by a fraction of the distance between two
    /// corners — so the wider apart the branches, the further out it bulged. A
    /// 10 m crossroads came out nearly 60 m across.
    #[test]
    fn the_pad_does_not_bulge_past_its_branches() {
        let (x, pts) = crossroads();
        let reach = 20.0; // branches are 20 m out
        let half_width = pts[0].width_with_shoulders() * 0.5;
        // Nothing may sit further from the centre than a branch corner does.
        let corner = (reach * reach + half_width * half_width).sqrt();
        for p in x.polygon(&pts) {
            let d = len(sub(p, x.pos));
            assert!(
                d <= corner + 0.5,
                "pad point {d:.1} m out, corners are at {corner:.1} m"
            );
        }
    }

    /// Every branch gets a stop bar, and it spans the carriageway rather than
    /// the whole formation.
    #[test]
    fn each_branch_gets_a_stop_bar_across_its_carriageway() {
        let (x, pts) = crossroads();
        let bars = x.stop_bars(&pts);
        assert_eq!(bars.len(), 4);
        for ([l, r], w) in bars {
            let span = len(sub(r, l));
            assert!((span - pts[0].width_without_shoulders()).abs() < 1e-6, "{span}");
            assert!(w > 0.0);
            // …and it sits inside the pad, not out on the approach road.
            let mid = [(l[0] + r[0]) * 0.5, (l[1] + r[1]) * 0.5, 0.0];
            assert!(len(sub(mid, x.pos)) < 20.0);
        }
    }

    #[test]
    fn a_junction_with_no_stop_row_paints_no_bars() {
        let (mut x, pts) = crossroads();
        x.settings.stop_row_size = 0.0;
        assert!(x.stop_bars(&pts).is_empty());
    }

    #[test]
    fn a_pad_needs_at_least_two_branches() {
        let (mut x, pts) = crossroads();
        x.edge_points = vec![0];
        assert!(x.polygon(&pts).is_empty());
    }

    /// A branch sitting on top of the centre cannot produce sane geometry, and
    /// saying so is better than emitting a folded polygon.
    #[test]
    fn a_branch_too_close_to_the_centre_refuses_to_generate() {
        let (mut x, mut pts) = crossroads();
        assert!(x.can_generate_mesh(&pts));
        pts[0].pos = [0.5, 0.0, 0.0];
        x.sort_edges_clockwise(&pts);
        assert!(!x.can_generate_mesh(&pts));
    }

    /// Every branch can reach every other branch — the property that makes the
    /// junction navigable at all.
    #[test]
    fn every_branch_pair_gets_a_lane() {
        let (x, pts) = crossroads();
        let lanes = x.generate_lanes(&pts);
        assert!(!lanes.is_empty());
        for l in &lanes {
            assert!(l.curve.len() >= 2);
            assert!(l.length() > 1.0, "{} is {} m long", l.name, l.length());
        }
        // Four branches, two entering lanes each, three destinations each.
        assert_eq!(lanes.len(), 4 * 2 * 3);
    }

    #[test]
    fn the_pad_height_is_the_mean_of_its_branches() {
        let (x, mut pts) = crossroads();
        pts[0].pos[2] = 10.0;
        pts[1].pos[2] = 20.0;
        pts[2].pos[2] = 30.0;
        pts[3].pos[2] = 40.0;
        assert!((x.deck_height(&pts) - 25.0).abs() < 1e-9);
    }

    #[test]
    fn the_intersection_to_intersection_error_says_what_to_do() {
        let msg = BranchError::IntersectionToIntersection.message();
        assert!(msg.contains("road point"), "{msg}");
    }

    fn encloses(poly: &[V3], p: V3) -> bool {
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
