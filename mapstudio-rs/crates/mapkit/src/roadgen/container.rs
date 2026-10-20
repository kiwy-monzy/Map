//! `RoadContainer` — the graph of road points, and the rules for connecting them.
//!
//! Ports `road_container.gd`. The container owns the points, the intersections
//! and the segments generated between them; it is also where **every connection
//! rule lives**, which is the part worth reading:
//!
//! * A road point has exactly two ends, `prior` and `next`. Each holds at most
//!   one connection. Adding a third is refused, not silently overwritten.
//! * A `terminated` point is not an edge: nothing connects or snaps to it.
//! * An intersection cannot connect to another intersection.
//! * A connection is reciprocal or it is not a connection —
//!   [`RoadContainer::validate_junctions`] clears any half of a pair that the
//!   other half does not agree with, exactly as `validate_junctions()` does.
//!
//! Godot enforces these with `push_error` and a `false` return. Here they are
//! [`ConnectError`]s carrying the same wording, so a shell can put the reason on
//! screen instead of the user finding out by nothing happening.

use serde::{Deserialize, Serialize};

use super::bridge::SegmentBridge;
use super::intersection::{BranchError, RoadIntersection};
use super::lane::{PointInit, RoadLane};
use super::math::{len, norm as unit, sub, V3};
use super::point::{GraphId, RoadPoint, SEG_DIST_MULT};
use super::segment::{self, RoadSegment, SegmentMesh};

/// Why a connection was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectError {
    NotFound(GraphId),
    /// A node cannot connect to itself.
    SameNode,
    /// One end is a terminated point, which is not eligible for connections.
    Terminated(String),
    /// Both ends are intersections.
    IntersectionToIntersection,
    /// That end of that point is already taken.
    AlreadyConnected {
        node: String,
        dir: PointInit,
        to: String,
    },
    /// Both ends of the point are taken, so there is nothing to connect with.
    NoOpenDirection(String),
    /// Asked to disconnect an end that was not connected.
    NotConnected { node: String, dir: PointInit },
}

impl ConnectError {
    /// The message to show the user. Same wording as the addon's `push_error`
    /// calls, because the wording *is* the rule.
    pub fn message(&self) -> String {
        match self {
            ConnectError::NotFound(g) => format!("no such node: {}", g.label()),
            ConnectError::SameNode => "a road point cannot connect to itself".into(),
            ConnectError::Terminated(n) => {
                format!("{n} is terminated — it is not an edge and cannot be connected")
            }
            ConnectError::IntersectionToIntersection => {
                "an intersection cannot connect directly to another intersection — \
                 put a road point between them"
                    .into()
            }
            ConnectError::AlreadyConnected { node, dir, to } => format!(
                "{node}'s {} point is already set to {to}",
                dir.label()
            ),
            ConnectError::NoOpenDirection(n) => {
                format!("cannot connect {n}: already fully connected at both ends")
            }
            ConnectError::NotConnected { node, dir } => {
                format!("{node} has nothing connected at its {} end", dir.label())
            }
        }
    }
}

impl From<BranchError> for ConnectError {
    fn from(b: BranchError) -> Self {
        match b {
            BranchError::IntersectionToIntersection => ConnectError::IntersectionToIntersection,
            BranchError::PointFullyConnected(n) => ConnectError::NoOpenDirection(n),
            BranchError::NotFound(i) => ConnectError::NotFound(GraphId::Point(i)),
            BranchError::AlreadyConnected => ConnectError::AlreadyConnected {
                node: "intersection".into(),
                dir: PointInit::Neither,
                to: "this road point".into(),
            },
            BranchError::NotABranch(i) => ConnectError::NotConnected {
                node: format!("RP {i}"),
                dir: PointInit::Neither,
            },
        }
    }
}

/// Container for road points — Godot `RoadContainer`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoadContainer {
    pub name: String,

    // ── road generation ─────────────────────────────────────────────────────
    pub create_geo: bool,
    /// Loop-cut spacing, metres. `-1` inherits the manager's.
    pub density: f64,
    /// Coarser cuts while a point is being dragged.
    pub use_lowpoly_preview: bool,
    pub flatten_terrain: bool,
    /// `-1` inherits the manager's; `<= 0` means no underside at all.
    pub underside_thickness: f64,

    // ── lanes and AI ────────────────────────────────────────────────────────
    pub generate_ai_lanes: bool,
    pub ai_lane_group: String,
    pub auto_free_vehicles: bool,
    pub draw_lanes_editor: bool,
    pub draw_lanes_game: bool,

    // ── decoration ──────────────────────────────────────────────────────────
    pub create_edge_curves: bool,

    // ── internal ────────────────────────────────────────────────────────────
    pub debug: bool,
    pub points: Vec<RoadPoint>,
    pub intersections: Vec<RoadIntersection>,
    /// Bridges carrying segments over gaps.
    ///
    /// On the container, not on the segment: segments are derived and thrown
    /// away on every rebuild, and a bridge is something the user made. Each one
    /// names the two points whose segment it spans.
    #[serde(default)]
    pub bridges: Vec<SegmentBridge>,
    /// Generated, never authored — rebuilt from the connections.
    #[serde(skip)]
    pub segments: Vec<RoadSegment>,
    /// Generated AI paths, when [`Self::generate_ai_lanes`] is on.
    #[serde(skip)]
    pub lanes: Vec<RoadLane>,
    /// Set when the segments no longer match the points.
    #[serde(skip, default = "yes")]
    pub dirty: bool,
    /// Rebuild on every change. Off while a batch of edits is applied, exactly
    /// like `_auto_refresh`.
    #[serde(skip, default = "yes")]
    pub auto_refresh: bool,
    /// Next number for auto-generated point names.
    #[serde(default)]
    counter: u32,
}

fn yes() -> bool {
    true
}

impl Default for RoadContainer {
    fn default() -> Self {
        Self {
            name: "Road".into(),
            create_geo: true,
            density: -1.0,
            use_lowpoly_preview: false,
            flatten_terrain: true,
            underside_thickness: -1.0,
            generate_ai_lanes: false,
            ai_lane_group: String::new(),
            auto_free_vehicles: true,
            draw_lanes_editor: false,
            draw_lanes_game: false,
            create_edge_curves: false,
            debug: false,
            points: Vec::new(),
            intersections: Vec::new(),
            bridges: Vec::new(),
            segments: Vec::new(),
            lanes: Vec::new(),
            dirty: true,
            auto_refresh: true,
            counter: 0,
        }
    }
}

impl RoadContainer {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Default::default()
        }
    }

    // ── population ──────────────────────────────────────────────────────────

    /// Add a free-standing road point and return its index.
    pub fn add_point(&mut self, mut point: RoadPoint) -> u32 {
        self.counter += 1;
        if point.name.is_empty() {
            point.name = format!("RP_{:03}", self.counter);
        }
        self.points.push(point);
        self.dirty = true;
        (self.points.len() - 1) as u32
    }

    pub fn add_intersection(&mut self, mut x: RoadIntersection) -> u32 {
        self.counter += 1;
        if x.name.is_empty() {
            x.name = format!("Intersection_{:03}", self.counter);
        }
        self.intersections.push(x);
        self.dirty = true;
        (self.intersections.len() - 1) as u32
    }

    /// Add a point **off an existing one**, connected to it — Godot
    /// `RoadPoint.add_road_point`.
    ///
    /// The new point copies the source's cross-section and lands
    /// [`SEG_DIST_MULT`] lane widths along the source's heading, so a road grows
    /// by clicking rather than by placing a point and then wiring it up.
    pub fn add_road_point(&mut self, from: u32, dir: PointInit) -> Result<u32, ConnectError> {
        let src = self
            .points
            .get(from as usize)
            .ok_or(ConnectError::NotFound(GraphId::Point(from)))?;
        if src.terminated {
            return Err(ConnectError::Terminated(src.name.clone()));
        }
        if let Some(existing) = src.connection(dir) {
            return Err(ConnectError::AlreadyConnected {
                node: src.name.clone(),
                dir,
                to: existing.label(),
            });
        }

        let mut np = RoadPoint::default();
        np.copy_settings_from(src, true);
        let reach = SEG_DIST_MULT * src.lane_width;
        let f = src.forward();
        let sign = if dir == PointInit::Next { 1.0 } else { -1.0 };
        np.pos = [
            src.pos[0] + f[0] * reach * sign,
            src.pos[1] + f[1] * reach * sign,
            src.pos[2] + f[2] * reach * sign,
        ];
        // Godot overrides the handles to match the road's width, so a wide road
        // gets a correspondingly wide sweep instead of a kink.
        let mag = src.lane_width * src.lanes.len() as f64;
        np.prior_mag = mag;
        np.next_mag = mag;
        np.name = String::new();

        let new_i = self.add_point(np);
        self.connect(
            GraphId::Point(from),
            dir,
            GraphId::Point(new_i),
            dir.opposite(),
        )?;
        Ok(new_i)
    }

    // ── connection rules ────────────────────────────────────────────────────

    fn node_name(&self, g: GraphId) -> String {
        match g {
            GraphId::Point(i) => self
                .points
                .get(i as usize)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| g.label()),
            GraphId::Intersection(i) => self
                .intersections
                .get(i as usize)
                .map(|x| x.name.clone())
                .unwrap_or_else(|| g.label()),
        }
    }

    fn exists(&self, g: GraphId) -> bool {
        match g {
            GraphId::Point(i) => (i as usize) < self.points.len(),
            GraphId::Intersection(i) => (i as usize) < self.intersections.len(),
        }
    }

    /// Position of a node, whichever kind it is.
    pub fn node_pos(&self, g: GraphId) -> Option<V3> {
        match g {
            GraphId::Point(i) => self.points.get(i as usize).map(|p| p.pos),
            GraphId::Intersection(i) => self.intersections.get(i as usize).map(|x| x.pos),
        }
    }

    /// **The whole rule set, without changing anything.**
    ///
    /// Answers "may these two be connected, and at which ends" — the question a
    /// shell needs before the click, so the cursor can say no rather than the
    /// click doing nothing. [`Self::connect_facing`] is this plus the mutation.
    pub fn can_connect(
        &self,
        a: GraphId,
        b: GraphId,
    ) -> Result<(PointInit, PointInit), ConnectError> {
        if a == b {
            return Err(ConnectError::SameNode);
        }
        if !self.exists(a) {
            return Err(ConnectError::NotFound(a));
        }
        if !self.exists(b) {
            return Err(ConnectError::NotFound(b));
        }
        if a.is_intersection() && b.is_intersection() {
            return Err(ConnectError::IntersectionToIntersection);
        }
        let (pa, pb) = (self.node_pos(a).unwrap(), self.node_pos(b).unwrap());

        let dir_for = |g: GraphId, toward: V3| -> Result<PointInit, ConnectError> {
            match g {
                // An intersection has no prior/next of its own; it takes any
                // number of branches.
                GraphId::Intersection(_) => Ok(PointInit::Neither),
                GraphId::Point(i) => {
                    let p = &self.points[i as usize];
                    if p.terminated {
                        return Err(ConnectError::Terminated(p.name.clone()));
                    }
                    match p.facing_open_dir(toward) {
                        PointInit::Neither => {
                            Err(ConnectError::NoOpenDirection(p.name.clone()))
                        }
                        d => Ok(d),
                    }
                }
            }
        };
        Ok((dir_for(a, pb)?, dir_for(b, pa)?))
    }

    /// Connect two nodes at their open ends, picking the ends the way Godot's
    /// `get_facing_open_dir` does.
    pub fn connect_facing(
        &mut self,
        a: GraphId,
        b: GraphId,
    ) -> Result<(PointInit, PointInit), ConnectError> {
        let (da, db) = self.can_connect(a, b)?;
        self.connect(a, da, b, db)?;
        Ok((da, db))
    }

    /// Connect `a`'s `a_dir` end to `b`'s `b_dir` end — Godot
    /// `connect_roadpoint`.
    ///
    /// Every check runs **before** anything is written, so a refused connection
    /// leaves the graph exactly as it was. The addon short-circuits the target's
    /// checks first for the same reason: half a connection is worse than none.
    pub fn connect(
        &mut self,
        a: GraphId,
        a_dir: PointInit,
        b: GraphId,
        b_dir: PointInit,
    ) -> Result<(), ConnectError> {
        if a == b {
            return Err(ConnectError::SameNode);
        }
        if !self.exists(a) {
            return Err(ConnectError::NotFound(a));
        }
        if !self.exists(b) {
            return Err(ConnectError::NotFound(b));
        }
        if a.is_intersection() && b.is_intersection() {
            return Err(ConnectError::IntersectionToIntersection);
        }

        // ── checks ──────────────────────────────────────────────────────────
        for (node, dir, other) in [(a, a_dir, b), (b, b_dir, a)] {
            let GraphId::Point(i) = node else { continue };
            let p = &self.points[i as usize];
            if p.terminated {
                return Err(ConnectError::Terminated(p.name.clone()));
            }
            if dir == PointInit::Neither {
                return Err(ConnectError::NoOpenDirection(p.name.clone()));
            }
            if let Some(existing) = p.connection(dir) {
                if existing != other {
                    return Err(ConnectError::AlreadyConnected {
                        node: p.name.clone(),
                        dir,
                        to: self.node_name(existing),
                    });
                }
            }
        }

        // ── writes ──────────────────────────────────────────────────────────
        if let GraphId::Point(i) = a {
            self.points[i as usize].set_connection(a_dir, Some(b));
        }
        if let GraphId::Point(i) = b {
            self.points[i as usize].set_connection(b_dir, Some(a));
        }
        // A point connected to an intersection is one of its branches, and the
        // intersection has to know: its geometry is the n-gon of its branches.
        if let (GraphId::Intersection(x), GraphId::Point(p))
        | (GraphId::Point(p), GraphId::Intersection(x)) = (a, b)
        {
            let inter = &mut self.intersections[x as usize];
            if !inter.edge_points.contains(&p) {
                inter.edge_points.push(p);
            }
            inter.is_dirty = true;
            let pts = self.points.clone();
            self.intersections[x as usize].sort_edges_clockwise(&pts);
        }

        self.dirty = true;
        if self.auto_refresh {
            self.rebuild_segments();
        }
        Ok(())
    }

    /// Break the connection at `a`'s `dir` end, and the matching end of
    /// whatever was there — Godot `disconnect_roadpoint`.
    pub fn disconnect(&mut self, a: GraphId, dir: PointInit) -> Result<(), ConnectError> {
        let GraphId::Point(i) = a else {
            return Err(ConnectError::NotConnected {
                node: self.node_name(a),
                dir,
            });
        };
        let point = self
            .points
            .get(i as usize)
            .ok_or(ConnectError::NotFound(a))?;
        let Some(other) = point.connection(dir) else {
            return Err(ConnectError::NotConnected {
                node: point.name.clone(),
                dir,
            });
        };

        self.points[i as usize].set_connection(dir, None);
        match other {
            GraphId::Point(j) => {
                let p = &mut self.points[j as usize];
                if p.prior == Some(a) {
                    p.prior = None;
                }
                if p.next == Some(a) {
                    p.next = None;
                }
            }
            GraphId::Intersection(x) => {
                let inter = &mut self.intersections[x as usize];
                inter.edge_points.retain(|k| *k != i);
                inter.is_dirty = true;
            }
        }
        self.dirty = true;
        if self.auto_refresh {
            self.rebuild_segments();
        }
        Ok(())
    }

    /// Add a road point as a branch of an intersection — Godot
    /// `RoadIntersection.add_branch`.
    pub fn add_branch(&mut self, x: u32, point: u32) -> Result<(), BranchError> {
        if self.intersections.get(x as usize).is_none() {
            return Err(BranchError::NotFound(point));
        }
        if self.points.get(point as usize).is_none() {
            return Err(BranchError::NotFound(point));
        }
        if self.intersections[x as usize].has_branch(point) {
            return Err(BranchError::AlreadyConnected);
        }
        let centre = self.intersections[x as usize].pos;
        let p = &self.points[point as usize];
        if p.terminated || p.is_fully_connected() {
            return Err(BranchError::PointFullyConnected(p.name.clone()));
        }
        let dir = p.facing_open_dir(centre);
        if dir == PointInit::Neither {
            return Err(BranchError::PointFullyConnected(p.name.clone()));
        }
        self.points[point as usize].set_connection(dir, Some(GraphId::Intersection(x)));
        self.intersections[x as usize].edge_points.push(point);
        let pts = self.points.clone();
        self.intersections[x as usize].sort_edges_clockwise(&pts);
        self.intersections[x as usize].is_dirty = true;
        self.dirty = true;
        Ok(())
    }

    /// Remove a branch — Godot `remove_branch`.
    pub fn remove_branch(&mut self, x: u32, point: u32) -> Result<(), BranchError> {
        let inter = self
            .intersections
            .get_mut(x as usize)
            .ok_or(BranchError::NotFound(point))?;
        if !inter.edge_points.contains(&point) {
            return Err(BranchError::NotABranch(point));
        }
        inter.edge_points.retain(|k| *k != point);
        inter.is_dirty = true;
        if let Some(p) = self.points.get_mut(point as usize) {
            if p.prior == Some(GraphId::Intersection(x)) {
                p.prior = None;
            }
            if p.next == Some(GraphId::Intersection(x)) {
                p.next = None;
            }
        }
        self.dirty = true;
        Ok(())
    }

    /// **Clear every connection the other end does not agree with** — Godot
    /// `validate_junctions`.
    ///
    /// A connection is a *pair* of references. One that points at a node which
    /// points somewhere else is not a road, it is a dangling edge, and the only
    /// safe reading is that it was left behind by an edit that half-succeeded.
    /// Returns how many were cleared.
    pub fn validate_junctions(&mut self) -> usize {
        let mut cleared = 0;
        for i in 0..self.points.len() {
            for dir in [PointInit::Prior, PointInit::Next] {
                let Some(other) = self.points[i].connection(dir) else {
                    continue;
                };
                let ok = match other {
                    GraphId::Point(j) => self.points.get(j as usize).is_some_and(|p| {
                        p.prior == Some(GraphId::Point(i as u32))
                            || p.next == Some(GraphId::Point(i as u32))
                    }),
                    GraphId::Intersection(x) => self
                        .intersections
                        .get(x as usize)
                        .is_some_and(|inter| inter.edge_points.contains(&(i as u32))),
                };
                if !ok {
                    self.points[i].set_connection(dir, None);
                    cleared += 1;
                }
            }
        }
        // The mirror image: a branch listed by an intersection whose point does
        // not point back.
        for x in 0..self.intersections.len() {
            let before = self.intersections[x].edge_points.len();
            let xid = GraphId::Intersection(x as u32);
            let points = &self.points;
            self.intersections[x].edge_points.retain(|p| {
                points
                    .get(*p as usize)
                    .is_some_and(|pt| pt.prior == Some(xid) || pt.next == Some(xid))
            });
            cleared += before - self.intersections[x].edge_points.len();
        }
        if cleared > 0 {
            self.dirty = true;
        }
        cleared
    }

    // ── queries ─────────────────────────────────────────────────────────────

    /// Points with a free end — the ones something may still connect to.
    /// Terminated points are excluded, which is what `terminated` is for.
    pub fn open_edges(&self) -> Vec<u32> {
        self.points
            .iter()
            .enumerate()
            .filter(|(_, p)| p.is_on_edge())
            .map(|(i, _)| i as u32)
            .collect()
    }

    /// Nearest node to `pos` within `max_dist` — Godot `get_closest_graphnode`.
    ///
    /// `open_only` restricts the answer to nodes that could actually take a
    /// connection, which is what the drawing tool wants: offering the nearest
    /// node and then refusing it is worse than not offering it.
    pub fn closest_node(
        &self,
        pos: V3,
        max_dist: f64,
        include_intersections: bool,
        open_only: bool,
        ignore: Option<GraphId>,
    ) -> Option<GraphId> {
        let mut best: Option<(GraphId, f64)> = None;
        for (i, p) in self.points.iter().enumerate() {
            let g = GraphId::Point(i as u32);
            if Some(g) == ignore {
                continue;
            }
            if open_only && !p.is_on_edge() {
                continue;
            }
            let d = len(sub(p.pos, pos));
            if d <= max_dist && best.map_or(true, |(_, bd)| d < bd) {
                best = Some((g, d));
            }
        }
        if include_intersections {
            for (i, x) in self.intersections.iter().enumerate() {
                let g = GraphId::Intersection(i as u32);
                if Some(g) == ignore {
                    continue;
                }
                let d = len(sub(x.pos, pos));
                if d <= max_dist && best.map_or(true, |(_, bd)| d < bd) {
                    best = Some((g, d));
                }
            }
        }
        best.map(|(g, _)| g)
    }

    /// The connected pairs, as `(a, b, start_flip, end_flip)`.
    ///
    /// Only point-to-point pairs: a point connected to an intersection has no
    /// segment, because the intersection's own n-gon covers that ground.
    fn connected_pairs(&self) -> Vec<(u32, u32, bool, bool)> {
        let mut seen: Vec<String> = Vec::new();
        let mut out = Vec::new();
        for i in 0..self.points.len() {
            for dir in [PointInit::Next, PointInit::Prior] {
                let Some(GraphId::Point(j)) = self.points[i].connection(dir) else {
                    continue;
                };
                let Some(other) = self.points.get(j as usize) else {
                    continue;
                };
                let a = GraphId::Point(i as u32);
                // Reciprocal or it does not exist.
                if other.prior != Some(a) && other.next != Some(a) {
                    continue;
                }
                let id = RoadSegment::id(a, GraphId::Point(j));
                if seen.contains(&id) {
                    continue;
                }
                seen.push(id);
                // Godot's `_process_seg`: the start is flipped when the segment
                // leaves it by the *prior* end, the end when it arrives at the
                // *next* one.
                let start_flip = dir == PointInit::Prior;
                let end_flip = other.prior != Some(a);
                out.push((i as u32, j, start_flip, end_flip));
            }
        }
        out
    }

    /// Rebuild the segment list from the connections — Godot
    /// `rebuild_segments`.
    ///
    /// Segments are derived, never authored: this is the only thing that
    /// creates them, and it runs after every edit that could change a
    /// connection. Also regenerates the AI lanes when the container asks for
    /// them.
    pub fn rebuild_segments(&mut self) {
        self.segments = self
            .connected_pairs()
            .into_iter()
            .map(|(a, b, sf, ef)| {
                RoadSegment::new(GraphId::Point(a), GraphId::Point(b), sf, ef)
            })
            .collect();
        self.dirty = false;
        self.validate_bridges();
        self.lanes.clear();
        if self.generate_ai_lanes {
            self.regenerate_lanes();
        }
    }

    /// **Turn a road point that is already full into a junction, in place.**
    ///
    /// This is what makes an intersection something the *joining* produces
    /// rather than a node you place first and wire up afterwards. A point with
    /// both ends taken cannot accept a third road — that is the rule, and it
    /// stays the rule — but the thing the user meant by clicking it is "a road
    /// meets here", and a junction is exactly what a road meeting a road is.
    ///
    /// The through road `A — P — B` becomes:
    ///
    /// ```text
    ///        A —— P ——[X]—— S —— B
    /// ```
    ///
    /// `P` keeps its connection to `A` and steps back to stand off the new
    /// intersection `X`; a new stub `S` takes over the arm to `B`. Both are
    /// ordinary road points, because an intersection connects to road points
    /// and never to another intersection. `X` is then free to take a third
    /// branch, which is what the caller wanted.
    ///
    /// Returns the intersection's index.
    pub fn make_junction(&mut self, p: u32) -> Result<u32, ConnectError> {
        let point = self
            .points
            .get(p as usize)
            .ok_or(ConnectError::NotFound(GraphId::Point(p)))?;
        if point.terminated {
            return Err(ConnectError::Terminated(point.name.clone()));
        }
        // Already a branch of one: that intersection is the junction here.
        for dir in [PointInit::Prior, PointInit::Next] {
            if let Some(GraphId::Intersection(x)) = point.connection(dir) {
                return Ok(x);
            }
        }
        let centre = point.pos;
        let template = point.clone();
        // Far enough out that the pad closes round the widest branch without
        // its corners folding through each other.
        let reach = (template.width_with_shoulders() * 0.9).max(6.0);

        let mut inter = RoadIntersection::new(String::new(), centre);
        inter.settings.min_branch_distance = reach * 0.5;
        inter.settings.stop_row_size =
            (template.width_with_shoulders() * 0.2).clamp(1.0, 3.0);
        let x = self.add_intersection(inter);

        // Suspend the rebuild: the graph is briefly inconsistent while the
        // through road is taken apart and put back through the junction.
        let refresh = std::mem::replace(&mut self.auto_refresh, false);

        // The arm that keeps `p`: whichever end still has a neighbour after the
        // other is handed to the new stub.
        for dir in [PointInit::Next, PointInit::Prior] {
            let Some(other) = self.points[p as usize].connection(dir) else {
                continue;
            };
            let Some(opos) = self.node_pos(other) else { continue };
            let d = unit(sub(opos, centre));
            // The first arm is re-used by `p` itself; the second gets a stub.
            let keeping = dir == PointInit::Next;
            if keeping {
                let pt = &mut self.points[p as usize];
                pt.pos = [
                    centre[0] + d[0] * reach,
                    centre[1] + d[1] * reach,
                    centre[2] + d[2] * reach,
                ];
                pt.heading = d[1].atan2(d[0]);
                continue;
            }
            self.disconnect(GraphId::Point(p), dir)?;
            let mut stub = template.clone();
            stub.name = String::new();
            stub.prior = None;
            stub.next = None;
            stub.terminated = false;
            stub.pos = [
                centre[0] + d[0] * reach,
                centre[1] + d[1] * reach,
                centre[2] + d[2] * reach,
            ];
            stub.heading = d[1].atan2(d[0]);
            let s = self.add_point(stub);
            self.connect_facing(GraphId::Point(s), other)?;
            self.connect_facing(GraphId::Point(s), GraphId::Intersection(x))?;
        }

        // `p`'s freed end now looks at the junction.
        self.connect_facing(GraphId::Point(p), GraphId::Intersection(x))?;

        self.auto_refresh = refresh;
        self.dirty = true;
        if self.auto_refresh {
            self.rebuild_segments();
        }
        Ok(x)
    }

    /// Point a road point along the road that runs through it.
    ///
    /// **The heading is what a segment's bezier leaves along**, so a point that
    /// faces the wrong way puts a kink in a road that is otherwise straight.
    /// With both ends connected the answer is the line through the neighbours;
    /// with one, it is the line to that neighbour. With none there is nothing to
    /// derive it from and the authored heading stands.
    ///
    /// Returns whether the heading changed.
    pub fn face_along_road(&mut self, i: u32) -> bool {
        let Some(p) = self.points.get(i as usize) else {
            return false;
        };
        let (prior, next) = (p.prior, p.next);
        let here = p.pos;
        let at = |g: Option<GraphId>| g.and_then(|g| self.node_pos(g));
        let d = match (at(prior), at(next)) {
            // Through the point: the chord between its neighbours, which is the
            // tangent a road actually has there.
            (Some(a), Some(b)) => unit(sub(b, a)),
            (None, Some(b)) => unit(sub(b, here)),
            (Some(a), None) => unit(sub(here, a)),
            (None, None) => return false,
        };
        if len(d) < 0.5 {
            return false;
        }
        let heading = d[1].atan2(d[0]);
        let p = &mut self.points[i as usize];
        if (p.heading - heading).abs() < 1e-9 {
            return false;
        }
        p.heading = heading;
        self.dirty = true;
        true
    }

    /// Move a node, keeping the roads through it pointing the right way.
    ///
    /// Moving a point without re-facing it — and without re-facing its
    /// *neighbours* — is what leaves a road kinked at both ends of the segment
    /// you just dragged: the bezier still leaves along the old heading.
    pub fn move_node(&mut self, g: GraphId, to: [f64; 2]) -> bool {
        let moved = match g {
            GraphId::Point(i) => match self.points.get_mut(i as usize) {
                Some(p) => {
                    p.pos[0] = to[0];
                    p.pos[1] = to[1];
                    true
                }
                None => false,
            },
            GraphId::Intersection(x) => match self.intersections.get_mut(x as usize) {
                Some(inter) => {
                    inter.pos[0] = to[0];
                    inter.pos[1] = to[1];
                    inter.is_dirty = true;
                    true
                }
                None => false,
            },
        };
        if !moved {
            return false;
        }
        // Re-face the point and everything it touches.
        let mut touched: Vec<u32> = Vec::new();
        match g {
            GraphId::Point(i) => {
                touched.push(i);
                for dir in [PointInit::Prior, PointInit::Next] {
                    if let Some(GraphId::Point(n)) = self.points[i as usize].connection(dir) {
                        touched.push(n);
                    }
                }
            }
            GraphId::Intersection(x) => {
                touched.extend(self.intersections[x as usize].edge_points.iter().copied());
            }
        }
        for i in touched {
            self.face_along_road(i);
        }
        // A moved branch changes the order round the pad.
        let pts = self.points.clone();
        for inter in &mut self.intersections {
            inter.sort_edges_clockwise(&pts);
            inter.is_dirty = true;
        }
        self.dirty = true;
        if self.auto_refresh {
            self.rebuild_segments();
        }
        true
    }

    /// A road point standing just off intersection `x`, facing the point
    /// `toward`, already connected to the intersection.
    ///
    /// Every arm of a junction ends in one of these. The pad's corners are its
    /// branches, so a branch has to sit at the pad's edge — a distant road point
    /// used as a branch directly stretches the junction out to meet it.
    pub fn branch_stub(&mut self, x: u32, toward: u32) -> Result<u32, ConnectError> {
        let centre = self
            .intersections
            .get(x as usize)
            .ok_or(ConnectError::NotFound(GraphId::Intersection(x)))?
            .pos;
        let template = self
            .points
            .get(toward as usize)
            .ok_or(ConnectError::NotFound(GraphId::Point(toward)))?
            .clone();
        let d = unit(sub(template.pos, centre));
        let reach = (template.width_with_shoulders() * 0.9).max(6.0);
        let mut stub = template.clone();
        stub.name = String::new();
        stub.prior = None;
        stub.next = None;
        stub.terminated = false;
        stub.pos = [
            centre[0] + d[0] * reach,
            centre[1] + d[1] * reach,
            centre[2] + d[2] * reach,
        ];
        stub.heading = d[1].atan2(d[0]);
        let s = self.add_point(stub);
        self.connect_facing(GraphId::Point(s), GraphId::Intersection(x))?;
        Ok(s)
    }

    /// Connect `a` to `b`, **making a junction where one is needed**.
    ///
    /// The plain [`Self::connect_facing`] refuses when an end is full, which is
    /// the right answer for a graph edit and the wrong one for a drawing tool:
    /// a user clicking a road that is already a road means "join here", and
    /// joining a third road to a through road is a junction. This is that
    /// intent — the rules are not bent, a node is added that satisfies them.
    ///
    /// Returns whether a junction had to be built.
    pub fn connect_or_junction(&mut self, a: GraphId, b: GraphId) -> Result<bool, ConnectError> {
        match self.connect_facing(a, b) {
            Ok(_) => Ok(false),
            Err(ConnectError::NoOpenDirection(_)) => {
                // Whichever end is full becomes the junction. If both are, the
                // one being joined *to* is the one the user pointed at.
                let full = |g: GraphId, c: &Self| match g {
                    GraphId::Point(i) => c
                        .points
                        .get(i as usize)
                        .is_some_and(|p| p.is_fully_connected()),
                    GraphId::Intersection(_) => false,
                };
                let target = if full(b, self) { b } else { a };
                let GraphId::Point(i) = target else {
                    return Err(ConnectError::IntersectionToIntersection);
                };
                let x = self.make_junction(i)?;
                let other = if target == b { a } else { b };
                // **Through a stub, not straight onto the pad.** Connecting the
                // arriving road directly to the intersection would make *it* a
                // branch — and a branch is where the pad's corner is, so a road
                // point 200 m away would stretch the junction 200 m across with
                // no road in between. Every arm ends in a stub standing just
                // off the centre, and the road runs from there.
                let GraphId::Point(o) = other else {
                    return Err(ConnectError::IntersectionToIntersection);
                };
                let s = self.branch_stub(x, o)?;
                self.connect_facing(GraphId::Point(s), GraphId::Point(o))?;
                Ok(true)
            }
            Err(e) => Err(e),
        }
    }

    // ── bridges ─────────────────────────────────────────────────────────────

    /// The bridge on the segment joining `a` and `b`, if there is one.
    pub fn bridge_for(&self, a: u32, b: u32) -> Option<&SegmentBridge> {
        self.bridges.iter().find(|br| br.joins(a, b))
    }

    pub fn bridge_for_mut(&mut self, a: u32, b: u32) -> Option<&mut SegmentBridge> {
        self.bridges.iter_mut().find(|br| br.joins(a, b))
    }

    /// The arc length of the segment joining `a` and `b` — what a bridge's
    /// stations are measured along.
    pub fn segment_length(&self, a: u32, b: u32) -> Option<f64> {
        let seg = self
            .segments
            .iter()
            .find(|s| s.joins(GraphId::Point(a), GraphId::Point(b)))?;
        let (pa, pb) = (
            self.points.get(seg.start.point()? as usize)?,
            self.points.get(seg.end.point()? as usize)?,
        );
        Some(segment::segment_curve(pa, pb, seg.start_flip, seg.end_flip).total())
    }

    /// Bridge the segment joining `a` and `b`, or return the one already there.
    ///
    /// The span defaults to the middle 70% of the segment, leaving room at each
    /// end for the approach ramps — a deck that starts at the road point has
    /// nowhere to climb from and meets the junction at a step.
    pub fn add_bridge(&mut self, a: u32, b: u32, deck: f64) -> Option<usize> {
        if self.bridge_for(a, b).is_some() {
            return self.bridges.iter().position(|br| br.joins(a, b));
        }
        let length = self.segment_length(a, b)?;
        if length < 12.0 {
            return None;
        }
        // **A deck must not reach into a junction.** The pad is flat and sits
        // at the branches' level; a bridge running into it either lifts the
        // junction with it or steps down into it, and both read as broken. So
        // the span is held clear of whichever end is a branch by that
        // junction's own reach, and by an ordinary margin at a plain end.
        let clearance = |p: u32| -> f64 {
            let Some(pt) = self.points.get(p as usize) else {
                return length * 0.15;
            };
            let branch = [pt.prior, pt.next].into_iter().flatten().any(|g| {
                matches!(g, GraphId::Intersection(_))
            });
            if branch {
                // Clear of the pad, plus enough road to ramp down onto.
                (pt.width_with_shoulders() * 1.5).max(length * 0.2)
            } else {
                length * 0.15
            }
        };
        let (head, tail) = (clearance(a), clearance(b));
        if head + tail >= length * 0.9 {
            // The segment is all junction approach — there is no crossing left
            // to bridge, and a deck squeezed into what remains is a bump.
            return None;
        }
        let mut br = SegmentBridge::new(a, b, head, length - tail, deck);
        br.sync_piers();
        self.bridges.push(br);
        self.dirty = true;
        Some(self.bridges.len() - 1)
    }

    pub fn remove_bridge(&mut self, i: usize) {
        if i < self.bridges.len() {
            self.bridges.remove(i);
            self.dirty = true;
        }
    }

    /// Drop bridges whose points went away, and re-plan every pier list.
    ///
    /// Runs with the segment rebuild: a bridge whose road was deleted is a deck
    /// hanging in the air, and a pier list left at the old length puts supports
    /// where there is no longer a span.
    fn validate_bridges(&mut self) {
        let n = self.points.len() as u32;
        self.bridges.retain(|br| br.a < n && br.b < n);
        let live: Vec<(u32, u32)> = self
            .segments
            .iter()
            .filter_map(|s| Some((s.start.point()?, s.end.point()?)))
            .collect();
        self.bridges
            .retain(|br| live.iter().any(|(a, b)| br.joins(*a, *b)));
        for br in &mut self.bridges {
            br.sync_piers();
        }
    }

    /// Effective loop-cut spacing, given the manager's default.
    pub fn effective_density(&self, manager_density: f64) -> f64 {
        if self.density > 0.0 {
            self.density
        } else if manager_density > 0.0 {
            manager_density
        } else {
            segment::DEFAULT_DENSITY
        }
    }

    /// Effective underside thickness, given the manager's default. `<= 0` means
    /// no underside.
    pub fn effective_thickness(&self, point: &RoadPoint, manager_thickness: f64) -> f64 {
        if point.underside_thickness >= 0.0 {
            point.underside_thickness
        } else if self.underside_thickness >= 0.0 {
            self.underside_thickness
        } else {
            manager_thickness.max(0.0)
        }
    }

    /// Build the mesh for every segment and every intersection pad.
    ///
    /// One mesh for the whole container: a host uploads it as a single buffer,
    /// which is what the demo does. The thickness override is applied here
    /// rather than baked into the points, so changing the container's setting
    /// does not rewrite every point.
    pub fn build_mesh(&self, manager_density: f64, manager_thickness: f64) -> SegmentMesh {
        let mut out = SegmentMesh::default();
        if !self.create_geo {
            return out;
        }
        let density = self.effective_density(manager_density);
        for seg in &self.segments {
            let (Some(a), Some(b)) = (seg.start.point(), seg.end.point()) else {
                continue;
            };
            let (Some(pa), Some(pb)) = (
                self.points.get(a as usize),
                self.points.get(b as usize),
            ) else {
                continue;
            };
            let mut pa = pa.clone();
            let mut pb = pb.clone();
            pa.underside_thickness = self.effective_thickness(&pa, manager_thickness);
            pb.underside_thickness = self.effective_thickness(&pb, manager_thickness);
            let mesh = segment::build_segment(
                &pa,
                &pb,
                seg.start_flip,
                seg.end_flip,
                density,
                self.use_lowpoly_preview,
                self.bridge_for(a, b),
            );
            out.verts.extend(mesh.verts);
        }
        for x in &self.intersections {
            if !x.create_geo || !x.can_generate_mesh(&self.points) {
                continue;
            }
            out.verts.extend(intersection_mesh(x, &self.points).verts);
        }
        out
    }

    /// Regenerate the AI lane paths and wire them to each other.
    pub fn regenerate_lanes(&mut self) {
        let density = self.effective_density(segment::DEFAULT_DENSITY);
        let mut lanes = Vec::new();
        // Segment lanes, tagged so the connection pass can pair them up.
        for seg in &self.segments {
            let (Some(a), Some(b)) = (seg.start.point(), seg.end.point()) else {
                continue;
            };
            let (Some(pa), Some(pb)) = (
                self.points.get(a as usize),
                self.points.get(b as usize),
            ) else {
                continue;
            };
            let mut seg_lanes =
                segment::generate_lane_segments(pa, pb, seg.start_flip, seg.end_flip, density);
            for l in &mut seg_lanes {
                l.name = format!("{}_{}", seg.name, l.tag);
            }
            // Side-by-side lanes are neighbours, which is what a lane change
            // needs; the list comes out left to right.
            let base = lanes.len();
            for k in 0..seg_lanes.len() {
                if k > 0 {
                    seg_lanes[k].lane_left = Some(base + k - 1);
                }
                if k + 1 < seg_lanes.len() {
                    seg_lanes[k].lane_right = Some(base + k + 1);
                }
            }
            lanes.extend(seg_lanes);
        }
        for x in &self.intersections {
            lanes.extend(x.generate_lanes(&self.points));
        }
        self.lanes = lanes;
        self.update_lane_seg_connections();
    }

    /// Join lanes across segment boundaries by their `F#`/`R#` tags — Godot
    /// `update_lane_seg_connections`.
    ///
    /// Lanes whose curves end within a lane width of each other and whose tags
    /// match are the same lane on either side of a point, so they get wired
    /// head to tail. The addon carries a known direction inversion here (its
    /// own `TODO`); this wires the lanes the way traffic actually flows, so an
    /// agent driving `F0` continues onto the next `F0` rather than reversing
    /// into it.
    pub fn update_lane_seg_connections(&mut self) {
        const JOIN_EPS: f64 = 6.0;
        let ends: Vec<(V3, V3)> = self
            .lanes
            .iter()
            .map(|l| {
                (
                    l.curve.first().copied().unwrap_or([0.0; 3]),
                    l.curve.last().copied().unwrap_or([0.0; 3]),
                )
            })
            .collect();
        for i in 0..self.lanes.len() {
            if self.lanes[i].curve.len() < 2 {
                continue;
            }
            for j in 0..self.lanes.len() {
                if i == j || self.lanes[j].curve.len() < 2 {
                    continue;
                }
                if self.lanes[i].next_tag != self.lanes[j].prior_tag {
                    continue;
                }
                // `i` ends where `j` begins.
                if len(sub(ends[i].1, ends[j].0)) > JOIN_EPS {
                    continue;
                }
                self.lanes[i].lane_next = Some(j);
                self.lanes[j].lane_prior = Some(i);
            }
        }
    }

    /// Remove a point and repair every index that referred to it.
    ///
    /// The connections, the intersections' branch lists and the segments are all
    /// indices into `points`, so deleting one without rebasing the rest points
    /// them at somebody else's road — the silent corruption this exists to
    /// prevent.
    pub fn remove_point(&mut self, i: u32) {
        if (i as usize) >= self.points.len() {
            return;
        }
        self.points.remove(i as usize);
        let rebase = |g: &mut Option<GraphId>| match *g {
            Some(GraphId::Point(k)) if k == i => *g = None,
            Some(GraphId::Point(k)) if k > i => *g = Some(GraphId::Point(k - 1)),
            _ => {}
        };
        for p in &mut self.points {
            rebase(&mut p.prior);
            rebase(&mut p.next);
        }
        for x in &mut self.intersections {
            x.edge_points.retain(|k| *k != i);
            for k in &mut x.edge_points {
                if *k > i {
                    *k -= 1;
                }
            }
            x.is_dirty = true;
        }
        self.validate_junctions();
        self.dirty = true;
        if self.auto_refresh {
            self.rebuild_segments();
        }
    }

    /// Remove an intersection and every reference to it.
    pub fn remove_intersection(&mut self, x: u32) {
        if (x as usize) >= self.intersections.len() {
            return;
        }
        self.intersections.remove(x as usize);
        let rebase = |g: &mut Option<GraphId>| match *g {
            Some(GraphId::Intersection(k)) if k == x => *g = None,
            Some(GraphId::Intersection(k)) if k > x => *g = Some(GraphId::Intersection(k - 1)),
            _ => {}
        };
        for p in &mut self.points {
            rebase(&mut p.prior);
            rebase(&mut p.next);
        }
        self.dirty = true;
        if self.auto_refresh {
            self.rebuild_segments();
        }
    }
}

/// Triangulate an intersection pad, carrying the road's cross-section round it.
///
/// **A junction is a cross-section too.** Three concentric rings — carriageway,
/// shoulder, gutter — so the shoulders and the gutter that arrive with each road
/// continue round the corner instead of stopping dead at the kerb line, which is
/// what made a junction read as a hole the roads had been dropped into.
pub fn intersection_mesh(x: &RoadIntersection, points: &[RoadPoint]) -> SegmentMesh {
    use super::intersection::Ring;
    use super::lane::{LaneType, Marking};
    use super::math::{add, cross, mul, norm, sub};
    use super::segment::{SegVert, SurfaceKind};

    let mut mesh = SegmentMesh::default();
    let inner = x.ring(points, Ring::Carriageway);
    if inner.len() < 3 {
        return mesh;
    }
    let z = x.deck_height(points);
    let centre = [x.pos[0], x.pos[1], 0.0];
    let n = [0.0f32, 0.0, 1.0];
    let uv = LaneType::NoMarking.uv_column() as f32 * segment::UV_WIDTH;
    // Every ring is built the same way at a different width, so the z each
    // vertex carries is its own drop below the pad — the gutter's, mostly.
    let push = |mesh: &mut SegmentMesh, p: V3, h: f64, kind: SurfaceKind| {
        mesh.verts.push(SegVert {
            pos: [p[0] as f32, p[1] as f32, (z + p[2] + h) as f32],
            normal: n,
            uv: [uv, 0.0],
            kind,
        });
    };

    // The carriageway, as a fan from the centre.
    let surface = SurfaceKind::Lane(LaneType::NoMarking);
    for k in 0..inner.len() {
        push(&mut mesh, centre, 0.0, surface);
        push(&mut mesh, inner[k], 0.0, surface);
        push(&mut mesh, inner[(k + 1) % inner.len()], 0.0, surface);
    }

    // …then one strip per ring outward. Same vertex count and ordering, so the
    // two rings zip.
    let mut prev = inner;
    for (which, kind) in [
        (Ring::Formation, SurfaceKind::Shoulder),
        (Ring::Gutter, SurfaceKind::Gutter),
    ] {
        if which == Ring::Gutter && !x.has_gutter(points) {
            continue;
        }
        let next = x.ring(points, which);
        if next.len() != prev.len() {
            break;
        }
        for k in 0..next.len() {
            let j = (k + 1) % next.len();
            push(&mut mesh, prev[k], 0.0, kind);
            push(&mut mesh, next[k], 0.0, kind);
            push(&mut mesh, next[j], 0.0, kind);
            push(&mut mesh, prev[k], 0.0, kind);
            push(&mut mesh, next[j], 0.0, kind);
            push(&mut mesh, prev[j], 0.0, kind);
        }
        prev = next;
    }

    // The stop bars, a hair above the pad so they are not z-fighting it.
    let paint = SurfaceKind::Marking(Marking::SolidWhite);
    for ([l, r], width) in x.stop_bars(points) {
        let along = norm(cross(sub(r, l), [0.0, 0.0, 1.0]));
        let half = mul(along, width * 0.5);
        let (p0, p1) = (add(l, half), add(r, half));
        let (p2, p3) = (sub(r, half), sub(l, half));
        for tri in [[p0, p1, p2], [p0, p2, p3]] {
            for p in tri {
                push(&mut mesh, [p[0], p[1], 0.0], 0.02, paint);
            }
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roadgen::lane::LaneDir;

    fn container_with_two_points() -> RoadContainer {
        let mut c = RoadContainer::new("test");
        c.add_point(RoadPoint::new("a", [0.0, 0.0, 0.0], 0.0));
        c.add_point(RoadPoint::new("b", [100.0, 0.0, 0.0], 0.0));
        c
    }

    /// Two free points connect at the ends they face, and a segment appears.
    #[test]
    fn connecting_two_points_creates_a_segment() {
        let mut c = container_with_two_points();
        let (da, db) = c
            .connect_facing(GraphId::Point(0), GraphId::Point(1))
            .expect("connect");
        assert_eq!(da, PointInit::Next);
        assert_eq!(db, PointInit::Prior);
        assert_eq!(c.points[0].next, Some(GraphId::Point(1)));
        assert_eq!(c.points[1].prior, Some(GraphId::Point(0)));
        assert_eq!(c.segments.len(), 1);
        assert!(!c.build_mesh(4.0, -1.0).is_empty());
    }

    /// **The restriction.** Each end takes one connection. A third point
    /// arriving at a full end is refused with a reason, not silently dropped
    /// and not silently overwriting the existing road.
    #[test]
    fn a_road_point_takes_at_most_two_connections() {
        let mut c = container_with_two_points();
        c.add_point(RoadPoint::new("c", [-100.0, 0.0, 0.0], 0.0));
        c.add_point(RoadPoint::new("d", [0.0, 100.0, 0.0], 0.0));
        c.connect_facing(GraphId::Point(0), GraphId::Point(1)).unwrap();
        c.connect_facing(GraphId::Point(0), GraphId::Point(2)).unwrap();
        assert!(c.points[0].is_fully_connected());

        let err = c
            .connect_facing(GraphId::Point(0), GraphId::Point(3))
            .unwrap_err();
        assert_eq!(err, ConnectError::NoOpenDirection("a".into()));
        assert!(err.message().contains("fully connected"), "{}", err.message());
        // Nothing was written: the fourth point is still free.
        assert_eq!(c.points[3].prior, None);
        assert_eq!(c.points[3].next, None);
        assert_eq!(c.segments.len(), 2);
    }

    /// **A third road joining a through road builds the junction.**
    ///
    /// The rule that a point takes two connections is untouched — what changes
    /// is that the tool now *satisfies* it rather than refusing: the through
    /// road is split around a new intersection and the third road becomes its
    /// branch.
    #[test]
    fn joining_a_third_road_embeds_a_junction() {
        let mut c = RoadContainer::new("test");
        // A — P — B, a through road.
        let a = c.add_point(RoadPoint::new("a", [-200.0, 0.0, 0.0], 0.0));
        let p = c.add_point(RoadPoint::new("p", [0.0, 0.0, 0.0], 0.0));
        let b = c.add_point(RoadPoint::new("b", [200.0, 0.0, 0.0], 0.0));
        c.connect_facing(GraphId::Point(a), GraphId::Point(p)).unwrap();
        c.connect_facing(GraphId::Point(p), GraphId::Point(b)).unwrap();
        assert!(c.points[p as usize].is_fully_connected());
        assert_eq!(c.segments.len(), 2);

        // A road arriving from the north.
        let n = c.add_point(RoadPoint::new(
            "n",
            [0.0, 200.0, 0.0],
            -std::f64::consts::FRAC_PI_2,
        ));
        let made = c
            .connect_or_junction(GraphId::Point(n), GraphId::Point(p))
            .expect("join");
        assert!(made, "no junction was built");

        // One intersection, three branches, all of them road points.
        assert_eq!(c.intersections.len(), 1);
        let x = &c.intersections[0];
        assert_eq!(x.branch_count(), 3, "{:?}", x.edge_points);
        for br in &x.edge_points {
            assert!(c.points.get(*br as usize).is_some());
        }
        // Nothing dangling, and no point over-connected.
        assert_eq!(c.validate_junctions(), 0);
        for pt in &c.points {
            assert!(pt.prior.iter().count() + pt.next.iter().count() <= 2);
        }
        // The through road still reaches both its ends, now via the junction.
        assert!(c.segments.len() >= 3, "{} segments", c.segments.len());
        assert!(!c.build_mesh(4.0, -1.0).is_empty());
    }

    /// The branches stand *off* the centre — a branch sitting on the middle
    /// gives a pad whose corners fold through each other.
    #[test]
    fn an_embedded_junction_stands_its_branches_off_the_centre() {
        let mut c = RoadContainer::new("test");
        let a = c.add_point(RoadPoint::new("a", [-200.0, 0.0, 0.0], 0.0));
        let p = c.add_point(RoadPoint::new("p", [0.0, 0.0, 0.0], 0.0));
        let b = c.add_point(RoadPoint::new("b", [200.0, 0.0, 0.0], 0.0));
        c.connect_facing(GraphId::Point(a), GraphId::Point(p)).unwrap();
        c.connect_facing(GraphId::Point(p), GraphId::Point(b)).unwrap();
        let x = c.make_junction(p).unwrap();
        let inter = &c.intersections[x as usize];
        assert!(inter.can_generate_mesh(&c.points), "the pad refuses to build");
        assert!(!inter.polygon(&c.points).is_empty());
    }

    /// Asking twice gives the same junction rather than a second one on top.
    #[test]
    fn a_point_that_is_already_a_branch_reuses_its_junction() {
        let mut c = RoadContainer::new("test");
        let a = c.add_point(RoadPoint::new("a", [-200.0, 0.0, 0.0], 0.0));
        let p = c.add_point(RoadPoint::new("p", [0.0, 0.0, 0.0], 0.0));
        let b = c.add_point(RoadPoint::new("b", [200.0, 0.0, 0.0], 0.0));
        c.connect_facing(GraphId::Point(a), GraphId::Point(p)).unwrap();
        c.connect_facing(GraphId::Point(p), GraphId::Point(b)).unwrap();
        let x = c.make_junction(p).unwrap();
        assert_eq!(c.make_junction(p).unwrap(), x);
        assert_eq!(c.intersections.len(), 1);
    }

    /// A point with a free end still just connects — no junction is invented
    /// where a plain road would do.
    #[test]
    fn joining_a_free_end_does_not_build_a_junction() {
        let mut c = container_with_two_points();
        assert!(!c
            .connect_or_junction(GraphId::Point(0), GraphId::Point(1))
            .unwrap());
        assert!(c.intersections.is_empty());
    }

    /// **Moving a point re-faces the road through it.** The heading is what the
    /// bezier leaves along, so dragging a node without it leaves a kink at both
    /// ends of the segment that moved.
    #[test]
    fn moving_a_point_keeps_the_road_pointing_the_right_way() {
        let mut c = RoadContainer::new("test");
        for k in 0..3 {
            c.add_point(RoadPoint::new(
                format!("p{k}"),
                [k as f64 * 100.0, 0.0, 0.0],
                0.0,
            ));
        }
        c.connect_facing(GraphId::Point(0), GraphId::Point(1)).unwrap();
        c.connect_facing(GraphId::Point(1), GraphId::Point(2)).unwrap();

        // Pull the middle point north: the road bends, and the middle point now
        // faces along the chord between its two neighbours — due east, since
        // they are still level with each other.
        assert!(c.move_node(GraphId::Point(1), [100.0, 80.0]));
        assert_eq!(c.points[1].pos[0], 100.0);
        assert_eq!(c.points[1].pos[1], 80.0);
        assert!(c.points[1].heading.abs() < 1e-9, "{}", c.points[1].heading);

        // The end points turned onto the new line too. Their headings run
        // *along travel*, not back at the neighbour — so the first leans up
        // toward the moved node and the last leans down away from it, which is
        // the same road described consistently rather than two roads meeting.
        let slope = (80.0f64).atan2(100.0);
        assert!(
            (c.points[0].heading - slope).abs() < 1e-9,
            "{}",
            c.points[0].heading
        );
        assert!(
            (c.points[2].heading + slope).abs() < 1e-9,
            "{}",
            c.points[2].heading
        );
        assert!(!c.build_mesh(4.0, -1.0).is_empty());
    }

    /// A free point has nothing to derive a heading from, so its authored one
    /// stands rather than being reset to zero.
    #[test]
    fn a_point_with_no_connections_keeps_its_heading() {
        let mut c = RoadContainer::new("test");
        c.add_point(RoadPoint::new("solo", [0.0, 0.0, 0.0], 1.2));
        assert!(!c.face_along_road(0));
        assert_eq!(c.points[0].heading, 1.2);
    }

    /// Moving an intersection carries its branches' facing with it.
    #[test]
    fn moving_a_junction_refaces_its_branches() {
        let mut c = RoadContainer::new("test");
        c.add_intersection(RoadIntersection::new("x", [0.0, 0.0, 0.0]));
        for (k, (p, h)) in [
            ([40.0, 0.0, 0.0], std::f64::consts::PI),
            ([0.0, 40.0, 0.0], -std::f64::consts::FRAC_PI_2),
            ([-40.0, 0.0, 0.0], 0.0),
        ]
        .into_iter()
        .enumerate()
        {
            c.add_point(RoadPoint::new(format!("b{k}"), p, h));
            c.connect_facing(GraphId::Point(k as u32), GraphId::Intersection(0))
                .unwrap();
        }
        let before: Vec<f64> = c.points.iter().map(|p| p.heading).collect();
        assert!(c.move_node(GraphId::Intersection(0), [0.0, 60.0]));
        let after: Vec<f64> = c.points.iter().map(|p| p.heading).collect();
        assert_ne!(before, after, "the branches did not turn with the junction");
    }

    /// **A deck must not reach into a junction.** The pad is flat at the
    /// branches' level; a bridge running into it either lifts the junction with
    /// it or steps down into it, and both read as broken.
    #[test]
    fn a_bridge_is_held_clear_of_the_junction_it_leaves() {
        let mut c = RoadContainer::new("test");
        let a = c.add_point(RoadPoint::new("a", [-400.0, 0.0, 0.0], 0.0));
        let p = c.add_point(RoadPoint::new("p", [0.0, 0.0, 0.0], 0.0));
        let b = c.add_point(RoadPoint::new("b", [400.0, 0.0, 0.0], 0.0));
        c.connect_facing(GraphId::Point(a), GraphId::Point(p)).unwrap();
        c.connect_facing(GraphId::Point(p), GraphId::Point(b)).unwrap();
        let n = c.add_point(RoadPoint::new(
            "n",
            [0.0, 400.0, 0.0],
            -std::f64::consts::FRAC_PI_2,
        ));
        c.connect_or_junction(GraphId::Point(n), GraphId::Point(p)).unwrap();

        // Bridge a segment that now leaves a junction at one end.
        let seg = c
            .segments
            .iter()
            .find_map(|s| Some((s.start.point()?, s.end.point()?)))
            .expect("a segment");
        let len = c.segment_length(seg.0, seg.1).unwrap();
        assert!(c.add_bridge(seg.0, seg.1, 10.0).is_some());
        let br = c.bridge_for(seg.0, seg.1).unwrap();

        // The deck starts and ends well inside the segment, and the ramps do
        // not run off either end.
        assert!(br.start > 0.0 && br.end < len, "{}..{} of {len}", br.start, br.end);
        assert!(br.length() > 1.0);
    }

    /// A segment that is all junction approach has no crossing left to bridge.
    #[test]
    fn a_segment_too_short_to_clear_its_junctions_refuses_a_bridge() {
        let mut c = RoadContainer::new("test");
        let a = c.add_point(RoadPoint::new("a", [0.0, 0.0, 0.0], 0.0));
        let b = c.add_point(RoadPoint::new("b", [9.0, 0.0, 0.0], 0.0));
        c.connect_facing(GraphId::Point(a), GraphId::Point(b)).unwrap();
        assert!(c.add_bridge(a, b, 8.0).is_none());
    }

    #[test]
    fn a_terminated_point_refuses_connections() {
        let mut c = container_with_two_points();
        c.points[1].terminated = true;
        let err = c
            .connect_facing(GraphId::Point(0), GraphId::Point(1))
            .unwrap_err();
        assert_eq!(err, ConnectError::Terminated("b".into()));
        assert_eq!(c.points[0].next, None);
        // …and it is not offered as a snap target either.
        assert!(c
            .closest_node([100.0, 0.0, 0.0], 50.0, true, true, None)
            .is_none());
    }

    #[test]
    fn a_point_cannot_connect_to_itself() {
        let mut c = container_with_two_points();
        assert_eq!(
            c.connect_facing(GraphId::Point(0), GraphId::Point(0)),
            Err(ConnectError::SameNode)
        );
    }

    /// The rule the addon states three times over.
    #[test]
    fn an_intersection_cannot_connect_to_another_intersection() {
        let mut c = RoadContainer::new("test");
        c.add_intersection(RoadIntersection::new("x", [0.0, 0.0, 0.0]));
        c.add_intersection(RoadIntersection::new("y", [50.0, 0.0, 0.0]));
        let err = c
            .connect_facing(GraphId::Intersection(0), GraphId::Intersection(1))
            .unwrap_err();
        assert_eq!(err, ConnectError::IntersectionToIntersection);
        assert!(err.message().contains("road point"), "{}", err.message());
    }

    /// A point *can* connect to an intersection, and doing so makes it a branch.
    #[test]
    fn connecting_a_point_to_an_intersection_adds_a_branch() {
        let mut c = RoadContainer::new("test");
        c.add_intersection(RoadIntersection::new("x", [0.0, 0.0, 0.0]));
        c.add_point(RoadPoint::new("a", [30.0, 0.0, 0.0], std::f64::consts::PI));
        c.connect_facing(GraphId::Point(0), GraphId::Intersection(0))
            .unwrap();
        assert_eq!(c.intersections[0].edge_points, vec![0]);
        assert!(c.points[0].connection(PointInit::Next).is_some());
        // No segment: an intersection covers its own ground.
        assert!(c.segments.is_empty());
    }

    #[test]
    fn a_growing_road_places_the_next_point_along_the_heading() {
        let mut c = RoadContainer::new("test");
        let a = c.add_point(RoadPoint::new("a", [0.0, 0.0, 0.0], 0.0));
        let b = c.add_road_point(a, PointInit::Next).unwrap();
        // Eight lane widths east of the source point.
        assert!((c.points[b as usize].pos[0] - 8.0 * 4.0).abs() < 1e-9);
        assert!(c.points[b as usize].pos[1].abs() < 1e-9);
        assert_eq!(c.points[a as usize].next, Some(GraphId::Point(b)));
        assert_eq!(c.points[b as usize].prior, Some(GraphId::Point(a)));
        assert_eq!(c.segments.len(), 1);

        // Growing off an end that is already taken is refused.
        let err = c.add_road_point(a, PointInit::Next).unwrap_err();
        assert!(matches!(err, ConnectError::AlreadyConnected { .. }));
    }

    /// **Half a connection is not a connection.** A reference the other end
    /// does not return is cleared rather than left to generate a road to
    /// nowhere.
    #[test]
    fn a_one_sided_connection_is_cleared() {
        let mut c = container_with_two_points();
        c.points[0].next = Some(GraphId::Point(1));
        assert_eq!(c.validate_junctions(), 1);
        assert_eq!(c.points[0].next, None);

        // …and a proper pair survives it.
        c.connect_facing(GraphId::Point(0), GraphId::Point(1)).unwrap();
        assert_eq!(c.validate_junctions(), 0);
        assert_eq!(c.points[0].next, Some(GraphId::Point(1)));
    }

    #[test]
    fn a_branch_the_point_does_not_return_is_cleared() {
        let mut c = RoadContainer::new("test");
        c.add_intersection(RoadIntersection::new("x", [0.0, 0.0, 0.0]));
        c.add_point(RoadPoint::new("a", [30.0, 0.0, 0.0], 0.0));
        c.intersections[0].edge_points.push(0);
        assert_eq!(c.validate_junctions(), 1);
        assert!(c.intersections[0].edge_points.is_empty());
    }

    #[test]
    fn disconnecting_clears_both_ends_and_drops_the_segment() {
        let mut c = container_with_two_points();
        c.connect_facing(GraphId::Point(0), GraphId::Point(1)).unwrap();
        c.disconnect(GraphId::Point(0), PointInit::Next).unwrap();
        assert_eq!(c.points[0].next, None);
        assert_eq!(c.points[1].prior, None);
        assert!(c.segments.is_empty());

        assert!(matches!(
            c.disconnect(GraphId::Point(0), PointInit::Next),
            Err(ConnectError::NotConnected { .. })
        ));
    }

    /// **Deleting a point must not repoint its neighbours at strangers.**
    #[test]
    fn removing_a_point_rebases_every_index_after_it() {
        let mut c = RoadContainer::new("test");
        for k in 0..4 {
            c.add_point(RoadPoint::new(
                format!("p{k}"),
                [k as f64 * 100.0, 0.0, 0.0],
                0.0,
            ));
        }
        c.connect_facing(GraphId::Point(0), GraphId::Point(1)).unwrap();
        c.connect_facing(GraphId::Point(2), GraphId::Point(3)).unwrap();
        c.remove_point(0);
        assert_eq!(c.points.len(), 3);
        // p1 lost its connection; p2/p3 slid down to 1/2 and still point at
        // each other.
        assert_eq!(c.points[0].prior, None);
        assert_eq!(c.points[1].next, Some(GraphId::Point(2)));
        assert_eq!(c.points[2].prior, Some(GraphId::Point(1)));
        assert_eq!(c.segments.len(), 1);
    }

    #[test]
    fn removing_an_intersection_releases_its_branches() {
        let mut c = RoadContainer::new("test");
        c.add_intersection(RoadIntersection::new("x", [0.0, 0.0, 0.0]));
        c.add_point(RoadPoint::new("a", [30.0, 0.0, 0.0], std::f64::consts::PI));
        c.connect_facing(GraphId::Point(0), GraphId::Intersection(0))
            .unwrap();
        c.remove_intersection(0);
        assert_eq!(c.points[0].prior, None);
        assert_eq!(c.points[0].next, None);
        assert!(c.points[0].is_on_edge());
    }

    /// The lanes of a chain of three points join up end to end, so an agent can
    /// drive the whole road without knowing about segments.
    #[test]
    fn lanes_join_across_a_shared_point() {
        let mut c = RoadContainer::new("test");
        c.generate_ai_lanes = true;
        for k in 0..3 {
            c.add_point(RoadPoint::new(
                format!("p{k}"),
                [k as f64 * 100.0, 0.0, 0.0],
                0.0,
            ));
        }
        c.connect_facing(GraphId::Point(0), GraphId::Point(1)).unwrap();
        c.connect_facing(GraphId::Point(1), GraphId::Point(2)).unwrap();
        assert_eq!(c.segments.len(), 2);
        assert_eq!(c.lanes.len(), 8, "four lanes on each of two segments");
        assert!(
            c.lanes.iter().any(|l| l.lane_next.is_some()),
            "no lane continues into the next segment"
        );
        // A forward lane on the first segment leads onto one on the second.
        let joined = c
            .lanes
            .iter()
            .filter(|l| l.direction == LaneDir::Forward && l.lane_next.is_some())
            .count();
        assert!(joined >= 2, "only {joined} forward lanes continue");
    }

    #[test]
    fn only_open_nodes_are_offered_as_snap_targets() {
        let mut c = container_with_two_points();
        c.add_point(RoadPoint::new("c", [-100.0, 0.0, 0.0], 0.0));
        c.connect_facing(GraphId::Point(0), GraphId::Point(1)).unwrap();
        c.connect_facing(GraphId::Point(0), GraphId::Point(2)).unwrap();
        // Point 0 is full, so a click on it finds nothing to connect to.
        assert_eq!(c.closest_node([0.0, 0.0, 0.0], 10.0, true, true, None), None);
        // …but it is still the nearest node when the caller wants any node.
        assert_eq!(
            c.closest_node([0.0, 0.0, 0.0], 10.0, true, false, None),
            Some(GraphId::Point(0))
        );
    }

    #[test]
    fn the_container_density_overrides_the_managers() {
        let mut c = RoadContainer::new("test");
        assert_eq!(c.effective_density(4.0), 4.0);
        c.density = 1.5;
        assert_eq!(c.effective_density(4.0), 1.5);
        // Neither set: the addon's default.
        c.density = -1.0;
        assert_eq!(c.effective_density(-1.0), segment::DEFAULT_DENSITY);
    }

    #[test]
    fn a_saved_container_round_trips() {
        let mut c = container_with_two_points();
        c.connect_facing(GraphId::Point(0), GraphId::Point(1)).unwrap();
        let json = serde_json::to_string(&c).unwrap();
        let mut back: RoadContainer = serde_json::from_str(&json).unwrap();
        assert_eq!(back.points.len(), 2);
        assert_eq!(back.points[0].next, Some(GraphId::Point(1)));
        // Segments are derived, so they come back empty and rebuild.
        assert!(back.segments.is_empty());
        back.rebuild_segments();
        assert_eq!(back.segments.len(), 1);
    }
}
