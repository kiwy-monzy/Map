//! Lanes: the cross-section vocabulary, the AI paths and the agent that walks
//! them.
//!
//! Ports `road_lane.gd` and `road_lane_agent.gd`, plus the enums `road_point.gd`
//! defines and every other node reads. The lane *types* are not decoration —
//! they are the column of the material trimsheet each lane samples, so they
//! decide what markings appear at the lane's edges. Keeping the enum (rather
//! than "lane 3 of 5") is what lets a segment whose two ends have different lane
//! counts still paint the right lines through the transition.

use serde::{Deserialize, Serialize};

use super::math::{len, norm, sub, V3};

/// Which column of the road trimsheet a lane samples — Godot `RoadPoint.LaneType`.
///
/// The comments are the markings that column carries, which is the reason each
/// variant exists.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LaneType {
    /// No marking. First in the enum, but the *last* UV column.
    #[default]
    NoMarking,
    /// Left edge of the sheet.
    Shoulder,
    /// Solid white one side, dotted white the other.
    Slow,
    /// Dotted on both sides.
    Middle,
    /// Double yellow one side, dotted the other.
    Fast,
    /// Solid white one side, double yellow the other.
    TwoWay,
    /// Solid white both sides.
    OneWay,
    /// Right edge of the sheet.
    SingleLine,
    /// Grey — a lane being added across this segment.
    TransitionAdd,
    /// Grey — a lane being removed across this segment.
    TransitionRem,
}

impl LaneType {
    pub const ALL: [LaneType; 10] = [
        LaneType::NoMarking,
        LaneType::Shoulder,
        LaneType::Slow,
        LaneType::Middle,
        LaneType::Fast,
        LaneType::TwoWay,
        LaneType::OneWay,
        LaneType::SingleLine,
        LaneType::TransitionAdd,
        LaneType::TransitionRem,
    ];

    /// Godot's `uv_mul` lookup: `[7, 0, 1, 2, 3, 4, 5, 6, 7, 7]`.
    ///
    /// The trimsheet has eight columns and ten lane types, because the two
    /// transition types and `NoMarking` all use the plain grey column.
    pub fn uv_column(self) -> u32 {
        match self {
            LaneType::NoMarking | LaneType::TransitionAdd | LaneType::TransitionRem => 7,
            LaneType::Shoulder => 0,
            LaneType::Slow => 1,
            LaneType::Middle => 2,
            LaneType::Fast => 3,
            LaneType::TwoWay => 4,
            LaneType::OneWay => 5,
            LaneType::SingleLine => 6,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            LaneType::NoMarking => "No marking",
            LaneType::Shoulder => "Shoulder",
            LaneType::Slow => "Slow",
            LaneType::Middle => "Middle",
            LaneType::Fast => "Fast",
            LaneType::TwoWay => "Two way",
            LaneType::OneWay => "One way",
            LaneType::SingleLine => "Single line",
            LaneType::TransitionAdd => "Transition (add)",
            LaneType::TransitionRem => "Transition (remove)",
        }
    }

    /// Whether this is one of the two grey transition columns — the lanes that
    /// exist on one end of a segment and not the other.
    pub fn is_transition(self) -> bool {
        matches!(self, LaneType::TransitionAdd | LaneType::TransitionRem)
    }

    /// The markings at this lane's **left** edge, looking along the lane.
    pub fn left_marking(self) -> Marking {
        match self {
            LaneType::Slow | LaneType::TwoWay | LaneType::OneWay => Marking::SolidWhite,
            LaneType::Fast => Marking::DoubleYellow,
            LaneType::Middle => Marking::DottedWhite,
            LaneType::SingleLine => Marking::SolidWhite,
            _ => Marking::None,
        }
    }

    /// …and at its **right** edge.
    pub fn right_marking(self) -> Marking {
        match self {
            LaneType::Slow | LaneType::Middle | LaneType::Fast => Marking::DottedWhite,
            LaneType::TwoWay => Marking::DoubleYellow,
            LaneType::OneWay | LaneType::SingleLine => Marking::SolidWhite,
            _ => Marking::None,
        }
    }
}

/// What is painted at a lane edge. The trimsheet encodes it in the texture; a
/// vertex-coloured renderer needs it as data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marking {
    None,
    DottedWhite,
    SolidWhite,
    DoubleYellow,
}

impl Marking {
    /// sRGB bytes, or `None` where nothing is painted.
    pub fn color_rgb(self) -> Option<[u8; 3]> {
        match self {
            Marking::None => None,
            Marking::DottedWhite | Marking::SolidWhite => Some([224, 224, 220]),
            Marking::DoubleYellow => Some([214, 180, 60]),
        }
    }

    pub fn is_dashed(self) -> bool {
        self == Marking::DottedWhite
    }
}

/// Direction of travel of one lane — Godot `RoadPoint.LaneDir`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LaneDir {
    #[default]
    None,
    Forward,
    Reverse,
    Both,
}

impl LaneDir {
    pub fn label(self) -> &'static str {
        match self {
            LaneDir::None => "none",
            LaneDir::Forward => "forward",
            LaneDir::Reverse => "reverse",
            LaneDir::Both => "both",
        }
    }

    /// Forward ↔ reverse; `None`/`Both` are their own opposites.
    pub fn flipped(self) -> LaneDir {
        match self {
            LaneDir::Forward => LaneDir::Reverse,
            LaneDir::Reverse => LaneDir::Forward,
            other => other,
        }
    }
}

/// Reverse a whole lane array: every lane flips **and** the order reverses,
/// because looking at the same road from the other end swaps left and right.
/// Godot's `SegGeo._flip_traffic_dir`.
pub fn flip_traffic_dir(lanes: &[LaneDir]) -> Vec<LaneDir> {
    let mut out: Vec<LaneDir> = lanes.iter().map(|d| d.flipped()).collect();
    out.reverse();
    out
}

/// How a point's geometry centres itself — Godot `RoadPoint.Alignment`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Alignment {
    /// Equal road either side of the point.
    #[default]
    Geometric,
    /// The forward/reverse divider sits on the point.
    Divider,
}

impl Alignment {
    pub const ALL: [Alignment; 2] = [Alignment::Geometric, Alignment::Divider];

    pub fn label(self) -> &'static str {
        match self {
            Alignment::Geometric => "Geometric",
            Alignment::Divider => "Divider",
        }
    }
}

/// Which end of a road point a connection uses — Godot `RoadPoint.PointInit`.
///
/// `Neither` is not a third slot: it is the answer when a query fails, e.g.
/// when both ends are already connected and there is no open direction.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PointInit {
    #[default]
    Next,
    Prior,
    Neither,
}

impl PointInit {
    pub fn label(self) -> &'static str {
        match self {
            PointInit::Next => "next",
            PointInit::Prior => "prior",
            PointInit::Neither => "neither",
        }
    }

    pub fn opposite(self) -> PointInit {
        match self {
            PointInit::Next => PointInit::Prior,
            PointInit::Prior => PointInit::Next,
            PointInit::Neither => PointInit::Neither,
        }
    }
}

/// The lane edits a road point offers — Godot `RoadPoint.TrafficUpdate`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrafficUpdate {
    AddForward,
    AddReverse,
    RemForward,
    RemReverse,
    MoveDividerLeft,
    MoveDividerRight,
}

/// One AI navigation path — Godot's `RoadLane` (a `Path3D`).
///
/// Generated by a segment, one per matched lane, and connected to its
/// neighbours so an agent can travel across segment boundaries and change lanes
/// without knowing anything about segments.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoadLane {
    pub name: String,
    /// The path itself, world metres.
    pub curve: Vec<V3>,
    pub direction: LaneDir,
    pub lane_type: LaneType,
    /// `F0`, `R1`, `F2a`… — see [`lane_tag`]. Matched against the neighbouring
    /// segment's tags to wire `next`/`prior` up.
    pub tag: String,
    pub next_tag: String,
    pub prior_tag: String,
    /// Indices into the network's lane list, resolved by
    /// [`super::container::RoadContainer::update_lane_seg_connections`].
    #[serde(default)]
    pub lane_next: Option<usize>,
    #[serde(default)]
    pub lane_prior: Option<usize>,
    #[serde(default)]
    pub lane_left: Option<usize>,
    #[serde(default)]
    pub lane_right: Option<usize>,
    /// A lane spanning a lane count change; drawn differently and never the
    /// preferred target of a merge.
    #[serde(default)]
    pub transition: bool,
    /// Vehicles registered to this lane. Not persisted — it is runtime
    /// occupancy, and a saved network with cars in it is a saved traffic jam.
    #[serde(skip)]
    pub vehicles: Vec<u64>,
}

impl RoadLane {
    pub fn length(&self) -> f64 {
        self.curve.windows(2).map(|w| len(sub(w[1], w[0]))).sum()
    }

    /// Position at `dist` metres along the lane, clamped to both ends.
    pub fn point_at(&self, dist: f64) -> Option<V3> {
        let first = *self.curve.first()?;
        if dist <= 0.0 {
            return Some(first);
        }
        let mut walked = 0.0;
        for w in self.curve.windows(2) {
            let seg = len(sub(w[1], w[0]));
            if seg > 1e-9 && walked + seg >= dist {
                let f = (dist - walked) / seg;
                return Some(super::math::lerp3(w[0], w[1], f));
            }
            walked += seg;
        }
        self.curve.last().copied()
    }

    /// `(distance along the lane, distance from it)` of the closest point.
    pub fn nearest(&self, p: V3) -> Option<(f64, f64)> {
        if self.curve.is_empty() {
            return None;
        }
        if self.curve.len() == 1 {
            return Some((0.0, len(sub(p, self.curve[0]))));
        }
        let mut walked = 0.0;
        let mut best: Option<(f64, f64)> = None;
        for w in self.curve.windows(2) {
            let d = sub(w[1], w[0]);
            let seg2 = super::math::dot(d, d);
            let seg = seg2.sqrt();
            let f = if seg2 > 1e-12 {
                (super::math::dot(sub(p, w[0]), d) / seg2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let c = super::math::add(w[0], super::math::mul(d, f));
            let dist = len(sub(p, c));
            if best.map_or(true, |(_, bd)| dist < bd) {
                best = Some((walked + seg * f, dist));
            }
            walked += seg;
        }
        best
    }

    /// Unit direction of travel at `dist`.
    pub fn direction_at(&self, dist: f64) -> Option<V3> {
        if self.curve.len() < 2 {
            return None;
        }
        let a = self.point_at((dist - 0.5).max(0.0))?;
        let b = self.point_at(dist + 0.5)?;
        let d = norm(sub(b, a));
        (len(d) > 0.5).then_some(d)
    }

    pub fn register_vehicle(&mut self, id: u64) {
        if !self.vehicles.contains(&id) {
            self.vehicles.push(id);
        }
    }

    pub fn unregister_vehicle(&mut self, id: u64) {
        self.vehicles.retain(|v| *v != id);
    }

    pub fn vehicle_count(&self) -> usize {
        self.vehicles.len()
    }
}

/// The `F#`/`R#` tag convention that connects lanes across a segment boundary.
///
/// `F0` is the first forward lane out from the centre, `R1` the second reverse
/// one. The suffix marks a lane count change: `a` where the neighbouring
/// segment *adds* a lane onto this one, `r` where it *removes* one — the two
/// names that let a merge find its target without either segment knowing the
/// other's lane count.
pub fn lane_tag(dir: LaneDir, index: usize, suffix: &str) -> String {
    let d = match dir {
        LaneDir::Reverse => 'R',
        _ => 'F',
    };
    format!("{d}{index}{suffix}")
}

/// Which way an agent is travelling along its lane — Godot `MoveDir`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MoveDir {
    #[default]
    Forward,
    Stop,
    Backward,
}

impl MoveDir {
    pub fn sign(self) -> f64 {
        match self {
            MoveDir::Forward => 1.0,
            MoveDir::Stop => 0.0,
            MoveDir::Backward => -1.0,
        }
    }
}

/// Which neighbouring lane to change into — Godot `LaneChangeDir`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LaneChangeDir {
    Left,
    #[default]
    Current,
    Right,
}

/// Follows a chain of [`RoadLane`]s — Godot's `RoadLaneAgent`.
///
/// Deliberately **does not move anything**: `move_along_lane` returns where the
/// actor should be and the caller applies it, exactly as the GDScript does. An
/// agent that wrote positions would need to own the vehicle, and the whole
/// point is that the vehicle owns the agent.
#[derive(Debug, Clone, Default)]
pub struct RoadLaneAgent {
    /// A stable id for the actor, used for lane registration.
    pub id: u64,
    /// Index into the lane list.
    pub current_lane: Option<usize>,
    /// How far along `current_lane` the actor is, metres.
    pub distance: f64,
    pub auto_register: bool,
}

/// What happened on the last agent call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentResult {
    Ok,
    /// No lane assigned, or none within range.
    NoLane,
    /// Reached the end of the chain — no `lane_next`/`lane_prior` to continue on.
    EndOfLine,
}

impl RoadLaneAgent {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            current_lane: None,
            distance: 0.0,
            auto_register: true,
        }
    }

    /// Put the agent on `lane`, unregistering from the previous one.
    pub fn assign_lane(&mut self, lanes: &mut [RoadLane], lane: usize) {
        self.unassign_lane(lanes);
        if lane < lanes.len() {
            if self.auto_register {
                lanes[lane].register_vehicle(self.id);
            }
            self.current_lane = Some(lane);
            self.distance = 0.0;
        }
    }

    pub fn unassign_lane(&mut self, lanes: &mut [RoadLane]) -> Option<usize> {
        let old = self.current_lane.take()?;
        if let Some(l) = lanes.get_mut(old) {
            l.unregister_vehicle(self.id);
        }
        Some(old)
    }

    /// Nearest lane to `pos` within `max_dist`, and how far along it that is.
    pub fn find_nearest_lane(
        lanes: &[RoadLane],
        pos: V3,
        max_dist: f64,
    ) -> Option<(usize, f64)> {
        let mut best: Option<(usize, f64, f64)> = None;
        for (i, l) in lanes.iter().enumerate() {
            let Some((along, dist)) = l.nearest(pos) else {
                continue;
            };
            if dist > max_dist {
                continue;
            }
            if best.map_or(true, |(_, _, bd)| dist < bd) {
                best = Some((i, along, dist));
            }
        }
        best.map(|(i, along, _)| (i, along))
    }

    /// Find and take the nearest lane.
    pub fn assign_nearest_lane(
        &mut self,
        lanes: &mut [RoadLane],
        pos: V3,
        max_dist: f64,
    ) -> AgentResult {
        match Self::find_nearest_lane(lanes, pos, max_dist) {
            Some((i, along)) => {
                self.assign_lane(lanes, i);
                self.distance = along;
                AgentResult::Ok
            }
            None => AgentResult::NoLane,
        }
    }

    /// Advance `by` metres, hopping to the next lane at the end of this one.
    ///
    /// Returns the new position; `None` when there is no lane, or when the
    /// chain runs out — the caller decides whether that means "despawn" or
    /// "stop", which is not something the road network can know.
    pub fn move_along_lane(&mut self, lanes: &mut [RoadLane], by: f64) -> Option<V3> {
        let mut remaining = by;
        // Bounded rather than `loop`: a network whose lanes point at each other
        // in a cycle would otherwise hang the frame, and a vehicle crossing more
        // than 32 lanes in one tick is a bug in the caller's timestep.
        for _ in 0..32 {
            let cur = self.current_lane?;
            let length = lanes.get(cur)?.length();
            let want = self.distance + remaining;
            if want >= 0.0 && want <= length {
                self.distance = want;
                return lanes[cur].point_at(self.distance);
            }
            if want > length {
                remaining = want - length;
                let Some(next) = lanes[cur].lane_next else {
                    self.distance = length;
                    return lanes[cur].point_at(length);
                };
                self.assign_lane(lanes, next);
                self.distance = 0.0;
            } else {
                remaining = want;
                let Some(prior) = lanes[cur].lane_prior else {
                    self.distance = 0.0;
                    return lanes[cur].point_at(0.0);
                };
                let plen = lanes.get(prior)?.length();
                self.assign_lane(lanes, prior);
                self.distance = plen;
            }
        }
        self.current_lane.and_then(|c| lanes[c].point_at(self.distance))
    }

    /// Where `by` metres of travel *would* put the actor, without moving it or
    /// changing lanes.
    pub fn test_move_along_lane(&self, lanes: &[RoadLane], by: f64) -> Option<V3> {
        let cur = self.current_lane?;
        let lane = lanes.get(cur)?;
        let want = self.distance + by;
        if want >= 0.0 && want <= lane.length() {
            return lane.point_at(want);
        }
        if want > lane.length() {
            let next = lane.lane_next?;
            return lanes.get(next)?.point_at(want - lane.length());
        }
        let prior = lane.lane_prior?;
        let p = lanes.get(prior)?;
        p.point_at(p.length() + want)
    }

    /// Move sideways into the neighbouring lane, keeping the same distance
    /// along (clamped to the new lane's length).
    pub fn change_lane(&mut self, lanes: &mut [RoadLane], dir: LaneChangeDir) -> AgentResult {
        let Some(cur) = self.current_lane else {
            return AgentResult::NoLane;
        };
        let target = match dir {
            LaneChangeDir::Left => lanes[cur].lane_left,
            LaneChangeDir::Right => lanes[cur].lane_right,
            LaneChangeDir::Current => Some(cur),
        };
        let Some(t) = target else {
            return AgentResult::NoLane;
        };
        let keep = self.distance.min(lanes[t].length());
        self.assign_lane(lanes, t);
        self.distance = keep;
        AgentResult::Ok
    }

    /// Whether the actor is within `proximity` metres of the end it is heading
    /// for — the question a vehicle asks before deciding to turn.
    pub fn close_to_lane_end(&self, lanes: &[RoadLane], proximity: f64, dir: MoveDir) -> bool {
        let Some(cur) = self.current_lane else {
            return false;
        };
        let Some(lane) = lanes.get(cur) else {
            return false;
        };
        match dir {
            MoveDir::Forward => lane.length() - self.distance <= proximity,
            MoveDir::Backward => self.distance <= proximity,
            MoveDir::Stop => false,
        }
    }

    /// How many vehicles are on the current or an adjacent lane.
    pub fn cars_in_lane(&self, lanes: &[RoadLane], dir: LaneChangeDir) -> usize {
        let Some(cur) = self.current_lane else {
            return 0;
        };
        let target = match dir {
            LaneChangeDir::Left => lanes[cur].lane_left,
            LaneChangeDir::Right => lanes[cur].lane_right,
            LaneChangeDir::Current => Some(cur),
        };
        target.and_then(|t| lanes.get(t)).map_or(0, |l| l.vehicle_count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn straight(name: &str, from: f64, to: f64) -> RoadLane {
        RoadLane {
            name: name.into(),
            curve: vec![[from, 0.0, 0.0], [to, 0.0, 0.0]],
            direction: LaneDir::Forward,
            ..Default::default()
        }
    }

    /// Flipping a lane array reverses it **and** each lane, because the same
    /// road seen from the far end has its left and right swapped.
    #[test]
    fn flipping_a_lane_array_reverses_order_and_direction() {
        let a = [LaneDir::Reverse, LaneDir::Reverse, LaneDir::Forward];
        assert_eq!(
            flip_traffic_dir(&a),
            vec![LaneDir::Reverse, LaneDir::Forward, LaneDir::Forward]
        );
    }

    #[test]
    fn the_trimsheet_columns_match_godots_uv_mul() {
        let got: Vec<u32> = LaneType::ALL.iter().map(|t| t.uv_column()).collect();
        assert_eq!(got, vec![7, 0, 1, 2, 3, 4, 5, 6, 7, 7]);
    }

    /// **The hop.** An agent that runs off the end of a lane continues on the
    /// next one rather than stopping at the segment boundary — which is the
    /// only reason lanes are connected at all.
    #[test]
    fn an_agent_crosses_into_the_next_lane_at_the_end_of_this_one() {
        let mut lanes = vec![straight("a", 0.0, 100.0), straight("b", 100.0, 200.0)];
        lanes[0].lane_next = Some(1);
        lanes[1].lane_prior = Some(0);

        let mut agent = RoadLaneAgent::new(7);
        agent.assign_lane(&mut lanes, 0);
        assert_eq!(lanes[0].vehicle_count(), 1);

        let p = agent.move_along_lane(&mut lanes, 60.0).unwrap();
        assert!((p[0] - 60.0).abs() < 1e-6);
        assert_eq!(agent.current_lane, Some(0));

        let p = agent.move_along_lane(&mut lanes, 60.0).unwrap();
        assert!((p[0] - 120.0).abs() < 1e-6, "{p:?}");
        assert_eq!(agent.current_lane, Some(1));
        // …and it stopped occupying the lane it left.
        assert_eq!(lanes[0].vehicle_count(), 0);
        assert_eq!(lanes[1].vehicle_count(), 1);
    }

    #[test]
    fn an_agent_at_the_end_of_the_chain_stops_rather_than_running_on() {
        let mut lanes = vec![straight("a", 0.0, 100.0)];
        let mut agent = RoadLaneAgent::new(1);
        agent.assign_lane(&mut lanes, 0);
        let p = agent.move_along_lane(&mut lanes, 500.0).unwrap();
        assert!((p[0] - 100.0).abs() < 1e-6);
        assert_eq!(agent.current_lane, Some(0));
    }

    /// A cycle in the lane graph must not hang the frame.
    #[test]
    fn a_looping_lane_chain_terminates() {
        let mut lanes = vec![straight("a", 0.0, 10.0), straight("b", 10.0, 20.0)];
        lanes[0].lane_next = Some(1);
        lanes[1].lane_next = Some(0);
        let mut agent = RoadLaneAgent::new(1);
        agent.assign_lane(&mut lanes, 0);
        assert!(agent.move_along_lane(&mut lanes, 10_000.0).is_some());
    }

    #[test]
    fn the_nearest_lane_is_the_one_assigned() {
        let mut lanes = vec![straight("a", 0.0, 100.0)];
        lanes.push(RoadLane {
            name: "b".into(),
            curve: vec![[0.0, 40.0, 0.0], [100.0, 40.0, 0.0]],
            ..Default::default()
        });
        let mut agent = RoadLaneAgent::new(1);
        assert_eq!(
            agent.assign_nearest_lane(&mut lanes, [50.0, 38.0, 0.0], 10.0),
            AgentResult::Ok
        );
        assert_eq!(agent.current_lane, Some(1));
        assert!((agent.distance - 50.0).abs() < 1e-6);

        // Out of range assigns nothing rather than the least-bad lane.
        let mut far = RoadLaneAgent::new(2);
        assert_eq!(
            far.assign_nearest_lane(&mut lanes, [50.0, 900.0, 0.0], 10.0),
            AgentResult::NoLane
        );
        assert_eq!(far.current_lane, None);
    }

    #[test]
    fn changing_lane_keeps_the_distance_travelled() {
        let mut lanes = vec![straight("a", 0.0, 100.0), straight("b", 0.0, 100.0)];
        lanes[0].lane_right = Some(1);
        let mut agent = RoadLaneAgent::new(1);
        agent.assign_lane(&mut lanes, 0);
        agent.move_along_lane(&mut lanes, 40.0);
        assert_eq!(agent.change_lane(&mut lanes, LaneChangeDir::Right), AgentResult::Ok);
        assert_eq!(agent.current_lane, Some(1));
        assert!((agent.distance - 40.0).abs() < 1e-6);
        // There is no lane to the left, so the change is refused rather than
        // silently keeping the current one.
        assert_eq!(agent.change_lane(&mut lanes, LaneChangeDir::Left), AgentResult::NoLane);
    }

    #[test]
    fn lane_tags_follow_the_f_and_r_convention() {
        assert_eq!(lane_tag(LaneDir::Forward, 0, ""), "F0");
        assert_eq!(lane_tag(LaneDir::Reverse, 1, ""), "R1");
        assert_eq!(lane_tag(LaneDir::Forward, 2, "a"), "F2a");
    }
}
