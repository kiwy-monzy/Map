//! `RoadGraphNode` and `RoadPoint` — the handle a road is defined by.
//!
//! A road point is *a cross-section at a place*: where the road is, which way it
//! faces, how many lanes it has in each direction, how wide they are, and what
//! the shoulder and gutter do at the edges. The line between two points is not
//! stored — [`super::segment::RoadSegment`] derives it from the two points'
//! positions and their bezier handles, which is why moving one point reshapes
//! both segments touching it without either of them being edited.
//!
//! Godot addresses connections with `NodePath`s into the scene tree. There is no
//! scene tree here, so a connection is a [`GraphId`]: which kind of node, and
//! its index in the container's arena.

use serde::{Deserialize, Serialize};

use super::lane::{Alignment, LaneDir, LaneType, PointInit, TrafficUpdate};
use super::math::{dot, sub, V3};

/// Godot `RoadPoint.DEFAULT_LANE_WIDTH`.
pub const DEFAULT_LANE_WIDTH: f64 = 4.0;

/// How many lane widths apart a newly added point is placed — Godot
/// `RoadPoint.SEG_DIST_MULT`.
pub const SEG_DIST_MULT: f64 = 8.0;

/// A reference to a node in one container's graph.
///
/// Both variants exist because a road point may be connected to *either* another
/// road point or an intersection — that is the whole reason `RoadGraphNode` is
/// an abstract base class in the addon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GraphId {
    Point(u32),
    Intersection(u32),
}

impl GraphId {
    pub fn point(&self) -> Option<u32> {
        match self {
            GraphId::Point(i) => Some(*i),
            GraphId::Intersection(_) => None,
        }
    }

    pub fn intersection(&self) -> Option<u32> {
        match self {
            GraphId::Intersection(i) => Some(*i),
            GraphId::Point(_) => None,
        }
    }

    pub fn is_intersection(&self) -> bool {
        matches!(self, GraphId::Intersection(_))
    }

    pub fn label(&self) -> String {
        match self {
            GraphId::Point(i) => format!("RP {i}"),
            GraphId::Intersection(i) => format!("intersection {i}"),
        }
    }
}

/// Definition of a single road handle — Godot `RoadPoint`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoadPoint {
    pub name: String,
    /// `[x_east, y_north, z_up]`, metres — and **`z` is measured from the
    /// ground under the point**, not from sea level.
    ///
    /// The whole network is draped: a host builds it against a height function
    /// and every vertex's own `z` is added to the terrain beneath it. A point at
    /// `z = 0` therefore sits on the hillside, and one at `z = 8` sits eight
    /// metres above that hillside — which is what a bridge deck or an
    /// embankment is.
    ///
    /// Storing an absolute height here instead is the bug that made every road
    /// float at twice the terrain height, because the drape added the ground a
    /// second time.
    pub pos: V3,
    /// Heading in the ground plane, radians, `0` = east. Godot uses a full
    /// basis; a road point's meaningful orientation is where it faces, and the
    /// bank/pitch a full basis would add is derived from the terrain rather than
    /// authored.
    pub heading: f64,
    /// Climb angle, radians, positive = uphill along `heading`. Kept separate
    /// from the heading so a point on a slope produces bezier handles that leave
    /// along the grade instead of horizontally through the hillside.
    #[serde(default)]
    pub pitch: f64,

    // ── lanes ───────────────────────────────────────────────────────────────
    /// Direction of each lane, left to right when facing along `heading`.
    pub traffic_dir: Vec<LaneDir>,
    /// Recompute [`Self::lanes`] from [`Self::traffic_dir`] on every change.
    pub auto_lanes: bool,
    /// Trimsheet column per lane. Parallel to `traffic_dir`.
    pub lanes: Vec<LaneType>,
    /// Marks this point as a **non-edge** end: it is left out of the container's
    /// edge list, so nothing may connect or snap to it.
    #[serde(default)]
    pub terminated: bool,

    // ── road generation ─────────────────────────────────────────────────────
    /// Bezier handle length toward the prior point, metres.
    pub prior_mag: f64,
    /// …and toward the next one.
    pub next_mag: f64,
    pub create_geo: bool,
    pub flatten_terrain: bool,
    pub lane_width: f64,
    pub shoulder_width_l: f64,
    pub shoulder_width_r: f64,
    /// `[over, down]` — how far the gutter extends past the shoulder and how
    /// far it drops. A negative `y` sinks the edge below the surface.
    pub gutter_profile: [f64; 2],
    pub alignment: Alignment,
    /// `-1` means "inherit from the container".
    pub underside_thickness: f64,

    // ── the parts of a road that are not carriageway ────────────────────────
    //
    // The addon has shoulders and a gutter and stops there — its `Decoration`
    // group is a comment saying sidewalks belong to whatever you build on top
    // of the edge curves. A road through a town is mostly these, so they are
    // part of the cross-section here rather than something a host bolts on.
    /// **Land between the two directions**, metres. `0` is an undivided road.
    ///
    /// Not paint: it is taken out at the divider, kerbed and planted, and the
    /// lanes are laid either side of it. A dual carriageway drawn as one slab
    /// with a line down the middle is a different road and looks like one.
    #[serde(default)]
    pub median: f64,
    /// Footway outside the shoulder, metres — left and right of travel. `0` is
    /// no footway on that side, which is what a rural road has.
    #[serde(default)]
    pub sidewalk_l: f64,
    #[serde(default)]
    pub sidewalk_r: f64,
    /// How far the median and the footways stand above the carriageway — the
    /// kerb. What makes them read as land rather than as differently coloured
    /// road.
    #[serde(default = "default_kerb")]
    pub kerb_height: f64,
    /// **This way carries rails, not traffic.**
    ///
    /// One flag on the cross-section rather than a parallel `Railway` type —
    /// which is how Egregoria models it (`LaneKind::Rail`) and, more to the
    /// point, what makes every other thing here work for track by
    /// construction: the same junctions, the same grade, the same bridges, the
    /// same Select, the same undo. A second object type would be a second list
    /// to keep in step and a second set of the same bugs.
    ///
    /// A lane becomes a track: the ballast is the formation, the rails run at
    /// each lane's centre, and nothing is painted.
    #[serde(default)]
    pub rail: bool,
    /// What the carriageway is made of.
    ///
    /// The addon has one road material for everything, because it samples a
    /// trimsheet; a vertex-coloured host can afford a surface per point, and a
    /// track through a village that changes from asphalt to gravel is a road
    /// that changes surface, not two roads.
    #[serde(default)]
    pub surface: crate::model::RoadSurface,
    /// …and what the footways are. Separate because they nearly always differ:
    /// a paved footway beside an asphalt carriageway is the normal case.
    #[serde(default = "default_walk_surface")]
    pub sidewalk_surface: crate::model::RoadSurface,

    // ── internal data ───────────────────────────────────────────────────────
    /// The node connected at the prior end, if any.
    #[serde(default)]
    pub prior: Option<GraphId>,
    /// …and at the next end.
    #[serde(default)]
    pub next: Option<GraphId>,
}

impl Default for RoadPoint {
    fn default() -> Self {
        Self {
            name: String::new(),
            pos: [0.0; 3],
            heading: 0.0,
            pitch: 0.0,
            // Godot's `_init`: two reverse lanes then two forward ones.
            traffic_dir: vec![
                LaneDir::Reverse,
                LaneDir::Reverse,
                LaneDir::Forward,
                LaneDir::Forward,
            ],
            auto_lanes: true,
            lanes: vec![
                LaneType::Slow,
                LaneType::Fast,
                LaneType::Fast,
                LaneType::Slow,
            ],
            terminated: false,
            prior_mag: 5.0,
            next_mag: 5.0,
            create_geo: true,
            flatten_terrain: true,
            lane_width: DEFAULT_LANE_WIDTH,
            shoulder_width_l: 2.0,
            shoulder_width_r: 2.0,
            gutter_profile: [2.0, -0.5],
            alignment: Alignment::Geometric,
            underside_thickness: -1.0,
            median: 0.0,
            sidewalk_l: 0.0,
            sidewalk_r: 0.0,
            kerb_height: default_kerb(),
            rail: false,
            surface: crate::model::RoadSurface::Asphalt,
            sidewalk_surface: default_walk_surface(),
            prior: None,
            next: None,
        }
    }
}

/// Standard kerb rise, metres. 125 mm is the usual upstand on a UK/Tanzanian
/// footway — high enough to stop a wheel, low enough to step over.
pub fn default_kerb() -> f64 {
    0.125
}

/// Footways are paved by default — the surface they nearly always have.
pub fn default_walk_surface() -> crate::model::RoadSurface {
    crate::model::RoadSurface::Pavement
}

impl RoadPoint {
    pub fn new(name: impl Into<String>, pos: V3, heading: f64) -> Self {
        Self {
            name: name.into(),
            pos,
            heading,
            ..Default::default()
        }
    }

    /// Unit forward vector — Godot's `basis.z`.
    pub fn forward(&self) -> V3 {
        let (c, s) = (self.pitch.cos(), self.pitch.sin());
        [self.heading.cos() * c, self.heading.sin() * c, s]
    }

    /// Unit vector to the **left** of travel, in the ground plane. The lane
    /// offsets are measured along it.
    pub fn left(&self) -> V3 {
        [-self.heading.sin(), self.heading.cos(), 0.0]
    }

    pub fn lane_count(&self) -> usize {
        self.traffic_dir.len()
    }

    /// Distance shoulder to shoulder — Godot `get_width_without_shoulders`.
    pub fn width_without_shoulders(&self) -> f64 {
        self.lane_width * self.lanes.len() as f64
    }

    /// …plus both shoulders and the median, but not the gutters or footways.
    pub fn width_with_shoulders(&self) -> f64 {
        self.width_without_shoulders()
            + self.shoulder_width_l
            + self.shoulder_width_r
            + self.median.max(0.0)
    }

    /// The whole formation, kerb to kerb: carriageways, median, shoulders and
    /// footways. What the road actually occupies on the ground.
    pub fn formation_width(&self) -> f64 {
        self.width_with_shoulders() + self.sidewalk_l.max(0.0) + self.sidewalk_r.max(0.0)
    }

    /// The median, clamped to something the road can give up.
    ///
    /// A median wider than the road is a hedge with two kerbs, and letting the
    /// slider produce one turns the carriageways inside out.
    pub fn median_width(&self) -> f64 {
        let carriageway = self.width_without_shoulders();
        self.median.clamp(0.0, (carriageway * 0.8).max(0.0))
    }

    /// Whether this cross-section has land down the middle.
    pub fn is_divided(&self) -> bool {
        self.median_width() > 1e-6
    }

    /// Lanes running forward. Assumes reverse lanes come first, which is the
    /// same assumption `road_point.gd` documents.
    pub fn fwd_lane_count(&self) -> usize {
        let mut n = 0;
        for d in self.traffic_dir.iter().rev() {
            match d {
                LaneDir::Forward => n += 1,
                LaneDir::Reverse => break,
                _ => {}
            }
        }
        n
    }

    /// …and lanes running reverse.
    pub fn rev_lane_count(&self) -> usize {
        let mut n = 0;
        for d in &self.traffic_dir {
            match d {
                LaneDir::Reverse => n += 1,
                LaneDir::Forward => break,
                _ => {}
            }
        }
        n
    }

    /// Lateral offset of the road's centre from the point itself, metres.
    ///
    /// [`Alignment::Geometric`] centres the carriageway on the point;
    /// [`Alignment::Divider`] puts the forward/reverse divider there instead,
    /// which is what makes a road that gains a lane on one side stay put rather
    /// than sliding sideways.
    pub fn alignment_offset(&self) -> f64 {
        match self.alignment {
            Alignment::Geometric => 0.0,
            Alignment::Divider => {
                let total = self.lanes.len() as f64;
                let rev = self.rev_lane_count() as f64;
                (total * 0.5 - rev) * self.lane_width
            }
        }
    }

    /// **The whole reason `LaneType` is not just an index.**
    ///
    /// Port of `RoadPoint.assign_lanes()`: walk the traffic directions, note
    /// where the direction flips, and pick the trimsheet column whose painted
    /// edges match — a solid white line at the outside, double yellow at the
    /// divider, dotted between lanes going the same way.
    pub fn assign_lanes(&mut self) {
        self.lanes.clear();
        if self.traffic_dir.len() == 1 {
            self.lanes.push(LaneType::NoMarking);
            return;
        }
        if self.traffic_dir.is_empty() {
            return;
        }

        let fwd_rev = |d: LaneDir| matches!(d, LaneDir::Forward | LaneDir::Reverse);
        let mut flips = Vec::new();
        let mut only_fwd_rev = true;
        for i in 0..self.traffic_dir.len() - 1 {
            if !fwd_rev(self.traffic_dir[i]) || !fwd_rev(self.traffic_dir[i + 1]) {
                only_fwd_rev = false;
                break;
            }
            flips.push(self.traffic_dir[i] != self.traffic_dir[i + 1]);
        }

        if !only_fwd_rev {
            // `None`/`Both` lanes mixed in: nothing in the trimsheet describes
            // that, so mark the outsides and leave the rest plain.
            let n = self.traffic_dir.len();
            for i in 0..n {
                self.lanes.push(if i == 0 || i == n - 1 {
                    LaneType::SingleLine
                } else {
                    LaneType::NoMarking
                });
            }
            return;
        }

        let mut running_same_dir = 0usize;
        for i in 0..self.traffic_dir.len() - 1 {
            if flips[i] {
                // The next lane to the right runs the other way.
                self.lanes.push(if i == 0 {
                    LaneType::TwoWay
                } else if running_same_dir == 0 {
                    // Double yellow on both sides has no column; Godot falls
                    // back to one-way and warns.
                    LaneType::OneWay
                } else {
                    LaneType::Fast
                });
                running_same_dir = 0;
            } else {
                self.lanes.push(if i == 0 {
                    LaneType::Slow
                } else if running_same_dir == 0 {
                    LaneType::Fast
                } else {
                    LaneType::Middle
                });
                running_same_dir += 1;
            }
        }

        // The final lane, which has no flip entry of its own.
        if running_same_dir > 0 {
            if running_same_dir == flips.len() {
                // Every lane runs the same way: a one-way road.
                if self.traffic_dir.last() == Some(&LaneDir::Forward) {
                    self.lanes.push(LaneType::Slow);
                    self.lanes[0] = LaneType::NoMarking;
                } else {
                    self.lanes.push(LaneType::NoMarking);
                }
            } else {
                self.lanes.push(LaneType::Slow);
            }
        } else {
            self.lanes.push(LaneType::TwoWay);
        }
    }

    /// Add or remove a lane — Godot `update_traffic_dir`. Always leaves at
    /// least one lane.
    pub fn update_traffic_dir(&mut self, update: TrafficUpdate) {
        let fwd = self.fwd_lane_count();
        let rev = self.rev_lane_count();
        let total = fwd + rev;
        match update {
            TrafficUpdate::AddForward => {
                self.lanes.push(LaneType::Slow);
                self.traffic_dir.push(LaneDir::Forward);
            }
            TrafficUpdate::AddReverse => {
                self.lanes.insert(0, LaneType::Slow);
                self.traffic_dir.insert(0, LaneDir::Reverse);
            }
            TrafficUpdate::RemForward => {
                if total > 1 && fwd > 0 {
                    self.lanes.pop();
                    self.traffic_dir.pop();
                }
            }
            TrafficUpdate::RemReverse => {
                if total > 1 && rev > 0 {
                    self.lanes.remove(0);
                    self.traffic_dir.remove(0);
                }
            }
            // Godot leaves both of these unimplemented (`pass`); moving the
            // divider is re-labelling lanes, not adding or removing them.
            TrafficUpdate::MoveDividerLeft | TrafficUpdate::MoveDividerRight => {}
        }
        if self.auto_lanes {
            self.assign_lanes();
        }
    }

    /// Whether this point is an **open edge** of its container: at least one of
    /// its two ends is free. A terminated point is never an edge — that is what
    /// `terminated` means.
    pub fn is_on_edge(&self) -> bool {
        if self.terminated {
            return false;
        }
        !(self.prior.is_some() && self.next.is_some())
    }

    pub fn is_prior_connected(&self) -> bool {
        self.prior.is_some()
    }

    pub fn is_next_connected(&self) -> bool {
        self.next.is_some()
    }

    /// Whether both ends are taken — the state that refuses a new connection.
    pub fn is_fully_connected(&self) -> bool {
        self.prior.is_some() && self.next.is_some()
    }

    /// The end that should be used to reach `target_pos` — Godot
    /// `get_facing_open_dir`.
    ///
    /// With both ends free it is whichever the point is *facing*; with one end
    /// taken it is the other one; with both taken there is no answer, and
    /// [`PointInit::Neither`] is how the caller finds out rather than by
    /// silently overwriting a connection.
    pub fn facing_open_dir(&self, target_pos: V3) -> PointInit {
        match (self.is_prior_connected(), self.is_next_connected()) {
            (false, false) => {
                if dot(self.forward(), sub(target_pos, self.pos)) > 0.0 {
                    PointInit::Next
                } else {
                    PointInit::Prior
                }
            }
            (true, false) => PointInit::Next,
            (false, true) => PointInit::Prior,
            (true, true) => PointInit::Neither,
        }
    }

    /// What is connected at `dir`.
    pub fn connection(&self, dir: PointInit) -> Option<GraphId> {
        match dir {
            PointInit::Prior => self.prior,
            PointInit::Next => self.next,
            PointInit::Neither => None,
        }
    }

    pub(crate) fn set_connection(&mut self, dir: PointInit, to: Option<GraphId>) {
        match dir {
            PointInit::Prior => self.prior = to,
            PointInit::Next => self.next = to,
            PointInit::Neither => {}
        }
    }

    /// Turn the point round — the addon's **Flip** button.
    ///
    /// Everything that has a side has to swap at once: the heading reverses,
    /// the two ends trade places, the lane array mirrors (both its order and
    /// each lane's direction), and so do the shoulders and the handle lengths.
    /// Flipping only the heading is what makes a road change which side its
    /// traffic drives on halfway along.
    pub fn flip(&mut self) {
        self.heading = normalise_angle(self.heading + std::f64::consts::PI);
        self.pitch = -self.pitch;
        std::mem::swap(&mut self.prior, &mut self.next);
        std::mem::swap(&mut self.prior_mag, &mut self.next_mag);
        std::mem::swap(&mut self.shoulder_width_l, &mut self.shoulder_width_r);
        std::mem::swap(&mut self.sidewalk_l, &mut self.sidewalk_r);
        self.traffic_dir = super::lane::flip_traffic_dir(&self.traffic_dir);
        if self.auto_lanes {
            self.assign_lanes();
        } else {
            self.lanes.reverse();
        }
    }

    /// Copy the cross-section from another point — Godot `copy_settings_from`.
    /// Connections are deliberately *not* copied: a copy of a point's shape is
    /// not a copy of its place in the graph.
    pub fn copy_settings_from(&mut self, other: &RoadPoint, copy_transform: bool) {
        self.traffic_dir = other.traffic_dir.clone();
        self.lanes = other.lanes.clone();
        self.auto_lanes = other.auto_lanes;
        self.lane_width = other.lane_width;
        self.shoulder_width_l = other.shoulder_width_l;
        self.shoulder_width_r = other.shoulder_width_r;
        self.gutter_profile = other.gutter_profile;
        self.median = other.median;
        self.sidewalk_l = other.sidewalk_l;
        self.sidewalk_r = other.sidewalk_r;
        self.kerb_height = other.kerb_height;
        self.rail = other.rail;
        self.surface = other.surface;
        self.sidewalk_surface = other.sidewalk_surface;
        self.create_geo = other.create_geo;
        self.alignment = other.alignment;
        self.underside_thickness = other.underside_thickness;
        self.flatten_terrain = other.flatten_terrain;
        if copy_transform {
            self.prior_mag = other.prior_mag;
            self.next_mag = other.next_mag;
            self.pos = other.pos;
            self.heading = other.heading;
            self.pitch = other.pitch;
        }
    }
}

/// Wrap an angle into `(-π, π]`, so a flipped heading reads the way a slider
/// expects rather than accumulating turns.
fn normalise_angle(a: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    let mut a = a % TAU;
    if a > PI {
        a -= TAU;
    } else if a <= -PI {
        a += TAU;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_point_is_a_four_lane_two_way_road() {
        let p = RoadPoint::default();
        assert_eq!(p.fwd_lane_count(), 2);
        assert_eq!(p.rev_lane_count(), 2);
        assert_eq!(p.width_without_shoulders(), 16.0);
        assert_eq!(p.width_with_shoulders(), 20.0);
    }

    /// A two-lane road has one `TwoWay` lane each side of the divider — the
    /// column with a solid white line outside and double yellow inside.
    #[test]
    fn two_opposing_lanes_get_the_two_way_column() {
        let mut p = RoadPoint::default();
        p.traffic_dir = vec![LaneDir::Reverse, LaneDir::Forward];
        p.assign_lanes();
        assert_eq!(p.lanes, vec![LaneType::TwoWay, LaneType::TwoWay]);
    }

    /// …and a one-way road has no divider to mark, so the inside lane is plain.
    #[test]
    fn a_one_way_road_has_no_divider_marking() {
        let mut p = RoadPoint::default();
        p.traffic_dir = vec![LaneDir::Forward, LaneDir::Forward];
        p.assign_lanes();
        assert_eq!(p.lanes, vec![LaneType::NoMarking, LaneType::Slow]);
    }

    #[test]
    fn a_single_lane_is_unmarked() {
        let mut p = RoadPoint::default();
        p.traffic_dir = vec![LaneDir::Forward];
        p.assign_lanes();
        assert_eq!(p.lanes, vec![LaneType::NoMarking]);
    }

    #[test]
    fn the_default_four_lane_layout_reassigns_to_itself() {
        let mut p = RoadPoint::default();
        let before = p.lanes.clone();
        p.assign_lanes();
        assert_eq!(p.lanes, before);
    }

    /// Lanes can be added and removed, but the last one cannot be taken away —
    /// a road with no lanes is not a road.
    #[test]
    fn a_road_point_never_runs_out_of_lanes() {
        let mut p = RoadPoint::default();
        for _ in 0..10 {
            p.update_traffic_dir(TrafficUpdate::RemForward);
            p.update_traffic_dir(TrafficUpdate::RemReverse);
        }
        assert_eq!(p.lane_count(), 1);
        assert_eq!(p.lanes.len(), 1);
    }

    #[test]
    fn adding_a_lane_keeps_lanes_and_directions_parallel() {
        let mut p = RoadPoint::default();
        p.update_traffic_dir(TrafficUpdate::AddForward);
        assert_eq!(p.traffic_dir.len(), 5);
        assert_eq!(p.lanes.len(), 5);
        assert_eq!(p.fwd_lane_count(), 3);
    }

    /// **The open-end rule.** A point facing a target with both ends free
    /// connects on the end it faces; with one end taken it uses the other; with
    /// both taken it refuses.
    #[test]
    fn the_facing_open_direction_follows_godots_rule() {
        let mut p = RoadPoint::new("rp", [0.0, 0.0, 0.0], 0.0); // faces east
        assert_eq!(p.facing_open_dir([100.0, 0.0, 0.0]), PointInit::Next);
        assert_eq!(p.facing_open_dir([-100.0, 0.0, 0.0]), PointInit::Prior);

        p.next = Some(GraphId::Point(3));
        assert_eq!(p.facing_open_dir([100.0, 0.0, 0.0]), PointInit::Prior);

        p.prior = Some(GraphId::Point(4));
        assert_eq!(p.facing_open_dir([100.0, 0.0, 0.0]), PointInit::Neither);
        assert!(!p.is_on_edge());
    }

    /// A terminated point is not an edge even with both ends free — that is the
    /// entire purpose of the flag.
    #[test]
    fn a_terminated_point_is_never_an_edge() {
        let mut p = RoadPoint::default();
        assert!(p.is_on_edge());
        p.terminated = true;
        assert!(!p.is_on_edge());
    }

    /// **Flip turns the whole cross-section round, not just the arrow.**
    ///
    /// A road driven the other way has its lanes in the other order and each
    /// running the other way; flipping only the heading gives a road that
    /// changes which side its traffic drives on halfway along.
    #[test]
    fn flipping_a_point_reverses_everything_that_has_a_side() {
        let mut p = RoadPoint::new("rp", [0.0, 0.0, 0.0], 0.0);
        p.traffic_dir = vec![LaneDir::Reverse, LaneDir::Forward, LaneDir::Forward];
        p.assign_lanes();
        p.shoulder_width_l = 1.0;
        p.shoulder_width_r = 4.0;
        p.prior_mag = 5.0;
        p.next_mag = 20.0;
        p.prior = Some(GraphId::Point(1));
        p.next = Some(GraphId::Intersection(2));

        p.flip();

        assert!((p.heading.abs() - std::f64::consts::PI).abs() < 1e-9, "{}", p.heading);
        assert_eq!(p.prior, Some(GraphId::Intersection(2)));
        assert_eq!(p.next, Some(GraphId::Point(1)));
        assert_eq!(p.shoulder_width_l, 4.0);
        assert_eq!(p.shoulder_width_r, 1.0);
        assert_eq!(p.prior_mag, 20.0);
        assert_eq!(p.next_mag, 5.0);
        assert_eq!(
            p.traffic_dir,
            vec![LaneDir::Reverse, LaneDir::Reverse, LaneDir::Forward]
        );
        // Two flips are the identity.
        let before = p.clone();
        p.flip();
        p.flip();
        assert_eq!(p.traffic_dir, before.traffic_dir);
        assert!((p.heading - before.heading).abs() < 1e-9);
    }

    #[test]
    fn a_flipped_heading_stays_in_range() {
        let mut p = RoadPoint::new("rp", [0.0; 3], 3.0);
        p.flip();
        assert!(p.heading > -std::f64::consts::PI && p.heading <= std::f64::consts::PI);
    }

    #[test]
    fn copying_settings_does_not_copy_connections() {
        let mut src = RoadPoint::new("a", [10.0, 20.0, 5.0], 1.0);
        src.lane_width = 3.25;
        src.next = Some(GraphId::Point(9));
        let mut dst = RoadPoint::new("b", [0.0, 0.0, 0.0], 0.0);
        dst.copy_settings_from(&src, true);
        assert_eq!(dst.lane_width, 3.25);
        assert_eq!(dst.pos, [10.0, 20.0, 5.0]);
        assert_eq!(dst.next, None);
    }

    #[test]
    fn divider_alignment_shifts_an_asymmetric_road_off_the_point() {
        let mut p = RoadPoint::default();
        p.traffic_dir = vec![LaneDir::Reverse, LaneDir::Forward, LaneDir::Forward];
        p.assign_lanes();
        p.alignment = Alignment::Geometric;
        assert_eq!(p.alignment_offset(), 0.0);
        p.alignment = Alignment::Divider;
        // Three lanes, one reverse: the divider is half a lane off centre.
        assert!((p.alignment_offset() - 2.0).abs() < 1e-9);
    }
}
