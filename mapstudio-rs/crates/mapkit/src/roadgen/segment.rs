//! `RoadSegment` — the geometry between two connected road points.
//!
//! Ports `road_segment.gd` and `procgen/segment_geo.gd`. A segment is never
//! authored: the container creates one for every connected pair and throws it
//! away when the pair stops being connected, which is why nothing in the saved
//! network mentions segments.
//!
//! Three jobs, in order:
//!
//! 1. **Match the lanes.** The two ends may disagree about how many lanes there
//!    are and which way they run. [`match_lanes`] produces the lane list *the
//!    segment* has, inserting `TransitionAdd`/`TransitionRem` lanes where the
//!    count changes — and returning nothing at all where the two ends contradict
//!    each other, because a one-way road meeting a one-way road head on is not a
//!    road, it is a mistake worth showing.
//! 2. **Bake the curve.** A cubic bezier from the two points and their handle
//!    magnitudes, sampled by arc length so `density` means metres.
//! 3. **Build the cross-section** at every loop cut and quad between them:
//!    gutter, shoulder, lanes, shoulder, gutter, plus an underside when one is
//!    asked for.
//!
//! The output is [`SegmentMesh`] — plain vertices with a [`SurfaceKind`] per
//! triangle. `mapmap-area` has no renderer (see the crate docs), so the host
//! turns kinds into colours or into trimsheet UVs as it prefers; the `uv` on
//! each vertex is Godot's trimsheet layout, kept so a textured host gets the
//! same markings the addon does.

use serde::{Deserialize, Serialize};

use super::lane::{
    flip_traffic_dir, lane_tag, LaneDir, LaneType, Marking, RoadLane,
};
use super::math::{add, cross, ease_smooth, len, lerp, mul, norm, sub, BakedCurve, V3};
use super::bridge::SegmentBridge;
use super::point::{GraphId, RoadPoint};

/// Width of one trimsheet column in UV space — Godot `SegGeo.UV_WIDTH`.
pub const UV_WIDTH: f32 = 0.125;

/// Loop-cut spacing used when nothing overrides it — Godot
/// `RoadSegment.DEFAULT_DENSITY`.
pub const DEFAULT_DENSITY: f64 = 4.0;

/// How much coarser the low-poly preview is — Godot `LOWPOLY_FACTOR`.
pub const LOWPOLY_FACTOR: f64 = 3.0;

/// One lane of the segment, after the two ends have been reconciled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatchedLane {
    pub lane_type: LaneType,
    pub lane_dir: LaneDir,
}

/// What part of the road a triangle belongs to.
///
/// The renderer needs this because `mapmap-area` ships no material: a host with
/// the trimsheet uses the UVs, a host with vertex colours (which is every host
/// in this workspace) uses the kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceKind {
    Lane(LaneType),
    Shoulder,
    Gutter,
    /// The bottom face and skirt of a road with an underside thickness, and the
    /// soffit of a bridge deck.
    Underside,
    /// Painted line at a lane edge.
    Marking(Marking),
    /// The carriageway, with the material it is made of. Distinct from
    /// `Lane`, which carries the trimsheet column: this says *what it is*, and
    /// a host with no trimsheet needs that to colour it.
    Paved(crate::model::RoadSurface),
    /// The central reservation — land between the carriageways.
    Median,
    /// A raised footway outside the shoulder, with its own material.
    Walk(crate::model::RoadSurface),
    /// The upstand face of a kerb, against a median or a footway.
    Kerb,
    /// The fascia of a bridge deck — the face its depth reads from.
    Deck,
    /// A pier or its cap beam.
    Pier,
    /// Parapet or railing along a deck edge.
    Barrier,
    /// A running rail.
    Rail,
    /// A sleeper under the rails.
    Sleeper,
}

/// One vertex of the segment mesh.
#[derive(Debug, Clone, Copy)]
pub struct SegVert {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    /// Godot trimsheet UV: `u` is the lane's column, `v` runs along the road.
    pub uv: [f32; 2],
    pub kind: SurfaceKind,
}

/// The built geometry of one segment: a plain triangle soup.
#[derive(Debug, Clone, Default)]
pub struct SegmentMesh {
    pub verts: Vec<SegVert>,
}

impl SegmentMesh {
    pub fn is_empty(&self) -> bool {
        self.verts.is_empty()
    }

    pub fn triangle_count(&self) -> usize {
        self.verts.len() / 3
    }

    fn tri(&mut self, p: [V3; 3], uv: [[f32; 2]; 3], kind: SurfaceKind) {
        let n = norm(cross(sub(p[1], p[0]), sub(p[2], p[0])));
        // A degenerate triangle has no normal to speak of; skip it rather than
        // putting a zero normal in the buffer and letting the shader divide by
        // it. Zero-area triangles happen legitimately — a transition lane is
        // zero-width at one end.
        if len(n) < 0.5 {
            return;
        }
        // Faces point up unless they are deliberately under the road.
        let n = if n[2] < 0.0 && kind != SurfaceKind::Underside {
            mul(n, -1.0)
        } else {
            n
        };
        let nf = [n[0] as f32, n[1] as f32, n[2] as f32];
        for k in 0..3 {
            self.verts.push(SegVert {
                pos: [p[k][0] as f32, p[k][1] as f32, p[k][2] as f32],
                normal: nf,
                uv: uv[k],
                kind,
            });
        }
    }

    /// A quad given in order, split into two triangles.
    fn quad(&mut self, p: [V3; 4], uv: [[f32; 2]; 4], kind: SurfaceKind) {
        self.tri([p[0], p[1], p[2]], [uv[0], uv[1], uv[2]], kind);
        self.tri([p[0], p[2], p[3]], [uv[0], uv[2], uv[3]], kind);
    }
}

/// A generated road segment — Godot `RoadSegment`.
///
/// Held by the container, keyed by the pair it joins. It stores what it was
/// built *from*, not the geometry: the mesh is rebuilt from the two points on
/// demand, so moving a point cannot leave a stale segment behind.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoadSegment {
    pub name: String,
    pub start: GraphId,
    pub end: GraphId,
    /// The start point's lanes are read in reverse — set when the segment
    /// leaves the start point by its *prior* end, which means the point faces
    /// away from this segment.
    pub start_flip: bool,
    pub end_flip: bool,
    /// Loop-cut spacing, metres. `-1` inherits from the container.
    pub density: f64,
    #[serde(skip, default = "yes")]
    pub is_dirty: bool,
}

fn yes() -> bool {
    true
}

impl RoadSegment {
    /// Godot's `get_id()` — a stable name for the pair, whichever order it is
    /// asked about in.
    pub fn id(start: GraphId, end: GraphId) -> String {
        let key = |g: GraphId| match g {
            GraphId::Point(i) => format!("p{i}"),
            GraphId::Intersection(i) => format!("x{i}"),
        };
        let (a, b) = (key(start), key(end));
        if a <= b {
            format!("seg_{a}_{b}")
        } else {
            format!("seg_{b}_{a}")
        }
    }

    pub fn new(start: GraphId, end: GraphId, start_flip: bool, end_flip: bool) -> Self {
        Self {
            name: Self::id(start, end),
            start,
            end,
            start_flip,
            end_flip,
            density: -1.0,
            is_dirty: true,
        }
    }

    /// Whether this segment joins the given pair, in either order.
    pub fn joins(&self, a: GraphId, b: GraphId) -> bool {
        (self.start == a && self.end == b) || (self.start == b && self.end == a)
    }

    pub fn touches(&self, node: GraphId) -> bool {
        self.start == node || self.end == node
    }
}

/// The bezier between two points, using their handle magnitudes.
///
/// The handles leave along each point's own forward direction, which is what
/// makes two points with the same positions but different headings produce
/// different roads — the reason a road point has an orientation at all.
pub fn segment_curve(start: &RoadPoint, end: &RoadPoint, start_flip: bool, end_flip: bool) -> BakedCurve {
    let sf = if start_flip {
        mul(start.forward(), -1.0)
    } else {
        start.forward()
    };
    let ef = if end_flip {
        mul(end.forward(), -1.0)
    } else {
        end.forward()
    };
    let out0 = add(start.pos, mul(sf, if start_flip { start.prior_mag } else { start.next_mag }));
    let in1 = add(end.pos, mul(ef, -(if end_flip { end.next_mag } else { end.prior_mag })));
    BakedCurve::new(start.pos, out0, in1, end.pos)
}

/// Godot `SegGeo._get_lane_flip_data`: where the direction flips, and what the
/// road as a whole is doing. An offset of `-1` means the lane array is invalid
/// — reverse lanes after forward ones, which no road has.
pub fn lane_flip_data(traffic_dir: &[LaneDir]) -> (i64, LaneDir) {
    let mut flip_offset: i64 = 0;
    let mut flip_count = 0;
    let n = traffic_dir.len();
    for (i, d) in traffic_dir.iter().enumerate() {
        if *d == LaneDir::Forward && flip_count == 0 {
            flip_offset = i as i64;
            flip_count += 1;
        }
        if *d == LaneDir::Reverse && flip_count > 0 {
            return (-1, LaneDir::None);
        } else if flip_count == 0 && i == n - 1 {
            return ((n - 1) as i64, LaneDir::Reverse);
        } else if flip_count == 1 && flip_offset == 0 && i == n - 1 {
            return ((n - 1) as i64, LaneDir::Forward);
        }
    }
    (flip_offset, LaneDir::Both)
}

/// Reconcile the two ends' lane arrays — Godot `RoadSegment._match_lanes()`.
///
/// An empty result means the two ends cannot be joined: opposing one-way roads,
/// a one-way meeting a two-way, or a lane array with reverse lanes on the
/// forward side. The container treats that as "no segment", which is visible —
/// a gap where a road was expected — rather than a road that quietly drives the
/// wrong way.
pub fn match_lanes(
    start: &RoadPoint,
    end: &RoadPoint,
    start_flip: bool,
    end_flip: bool,
) -> Vec<MatchedLane> {
    if start.traffic_dir.is_empty() || end.traffic_dir.is_empty() {
        return Vec::new();
    }
    if start.lanes.len() < start.traffic_dir.len() {
        return Vec::new();
    }

    let sp: Vec<LaneDir> = if start_flip {
        flip_traffic_dir(&start.traffic_dir)
    } else {
        start.traffic_dir.clone()
    };
    let ep: Vec<LaneDir> = if end_flip {
        flip_traffic_dir(&end.traffic_dir)
    } else {
        end.traffic_dir.clone()
    };

    // Head-on: the leftmost lane runs one way at one end and the other way at
    // the other. There is no lane assignment that makes this a road.
    if (sp[0] == LaneDir::Reverse && ep[0] == LaneDir::Forward)
        || (sp[0] == LaneDir::Forward && ep[0] == LaneDir::Reverse)
    {
        return Vec::new();
    }

    let (start_off, start_dir) = lane_flip_data(&sp);
    let (end_off, end_dir) = lane_flip_data(&ep);
    if start_off == -1 || end_off == -1 {
        return Vec::new();
    }
    // A one-way end cannot meet a two-way end: there is nowhere for the lanes
    // that have no counterpart to go.
    if (start_dir != LaneDir::Both && end_dir == LaneDir::Both)
        || (start_dir == LaneDir::Both && end_dir != LaneDir::Both)
    {
        return Vec::new();
    }

    // `start.lanes` is indexed from the far end when the start point is flipped
    // — Godot's `-1 - i` negative indexing.
    let src = |i: i64| -> LaneType {
        let n = start.lanes.len() as i64;
        let k = if start_flip { n - 1 - i } else { i };
        if k < 0 || k >= n {
            LaneType::NoMarking
        } else {
            start.lanes[k as usize]
        }
    };

    let mut lanes: Vec<MatchedLane> = Vec::new();
    let range = sp.len().max(ep.len());

    if start_dir == LaneDir::Forward && end_dir == LaneDir::Forward {
        for i in 0..range {
            if i < sp.len() && i < ep.len() {
                lanes.push(MatchedLane {
                    lane_type: src(i as i64),
                    lane_dir: LaneDir::Forward,
                });
            } else if i >= sp.len() {
                lanes.push(MatchedLane {
                    lane_type: LaneType::TransitionAdd,
                    lane_dir: LaneDir::Forward,
                });
            } else {
                lanes.push(MatchedLane {
                    lane_type: LaneType::TransitionRem,
                    lane_dir: LaneDir::Forward,
                });
            }
        }
    } else if start_dir == LaneDir::Reverse && end_dir == LaneDir::Reverse {
        for i in 0..range {
            let lane = if i < sp.len() && i < ep.len() {
                MatchedLane {
                    // Reverse lanes are counted from the right-hand side.
                    lane_type: src(sp.len() as i64 - 1 - i as i64),
                    lane_dir: LaneDir::Reverse,
                }
            } else if i >= ep.len() {
                MatchedLane {
                    lane_type: LaneType::TransitionRem,
                    lane_dir: LaneDir::Reverse,
                }
            } else {
                MatchedLane {
                    lane_type: LaneType::TransitionAdd,
                    lane_dir: LaneDir::Reverse,
                }
            };
            lanes.insert(0, lane);
        }
    } else {
        // Bidirectional: match outward from the divider in both directions, so
        // a road that gains a lane on one side keeps its centre line where it
        // is instead of sliding sideways by half a lane.
        let diff = start_off - end_off;

        let mut i = start_off - 1;
        let floor = start_off - start_off.max(end_off) - 1;
        while i > floor {
            let lane = if i < 0 {
                MatchedLane {
                    lane_type: LaneType::TransitionAdd,
                    lane_dir: LaneDir::Reverse,
                }
            } else if i - diff < 0 {
                MatchedLane {
                    lane_type: LaneType::TransitionRem,
                    lane_dir: LaneDir::Reverse,
                }
            } else {
                MatchedLane {
                    lane_type: src(i),
                    lane_dir: LaneDir::Reverse,
                }
            };
            lanes.insert(0, lane);
            i -= 1;
        }

        let ceiling = (sp.len() as i64).max(ep.len() as i64 + diff);
        let mut i = start_off;
        while i < ceiling {
            let lane = if i > sp.len() as i64 - 1 {
                MatchedLane {
                    lane_type: LaneType::TransitionAdd,
                    lane_dir: LaneDir::Forward,
                }
            } else if i - diff > ep.len() as i64 - 1 {
                MatchedLane {
                    lane_type: LaneType::TransitionRem,
                    lane_dir: LaneDir::Forward,
                }
            } else {
                MatchedLane {
                    lane_type: src(i),
                    lane_dir: LaneDir::Forward,
                }
            };
            lanes.push(lane);
            i += 1;
        }
    }

    lanes
}

/// A lane's width multiplier at fraction `t` along the segment.
///
/// **The taper.** A lane that only exists at one end has to grow from nothing,
/// or a four-lane road meeting a two-lane one ends in a step two lanes wide.
fn lane_scale(lane: LaneType, t: f64) -> f64 {
    match lane {
        LaneType::TransitionAdd => ease_smooth(t),
        LaneType::TransitionRem => 1.0 - ease_smooth(t),
        _ => 1.0,
    }
}

/// The cross-section at one loop cut: lateral offsets, left to right.
#[derive(Debug, Clone)]
struct Section {
    pos: V3,
    left: V3,
    /// `(left, right)` offset of every lane, in order, measured **left-positive
    /// from the centre line** — so each pair descends and lane 0 is the
    /// leftmost, the order `traffic_dir` and `lanes` are in.
    ///
    /// A span per lane rather than one boundary array, because a median puts a
    /// *gap* between two lanes: lane `d-1`'s right edge and lane `d`'s left edge
    /// are then different numbers, and one array cannot hold both. Mirroring
    /// this is invisible on a symmetric road and obvious the moment one end has
    /// an extra lane.
    lanes: Vec<(f64, f64)>,
    shoulder_l: f64,
    shoulder_r: f64,
    gutter: [f64; 2],
    thickness: f64,
    /// `(left, right)` offsets of the central reservation, when there is one.
    /// The lane edges already have this gap in them, so a caller that ignores
    /// it draws a road with a hole rather than a road with a wrong median.
    median: Option<(f64, f64)>,
    /// Footway widths outside the gutter.
    sidewalk_l: f64,
    sidewalk_r: f64,
    /// How far the median and footways stand above the carriageway.
    kerb: f64,
    /// What the footways are made of.
    walk_surface: crate::model::RoadSurface,
    /// Whether this station is on the deck itself rather than an approach ramp.
    on_deck: bool,
}

impl Section {
    fn at(&self, off: f64) -> V3 {
        add(self.pos, mul(self.left, off))
    }

    fn at_h(&self, off: f64, dz: f64) -> V3 {
        let p = self.at(off);
        [p[0], p[1], p[2] + dz]
    }

    /// Outermost carriageway edges, `(left, right)`.
    fn edges(&self) -> (f64, f64) {
        match (self.lanes.first(), self.lanes.last()) {
            (Some(f), Some(l)) => (f.0, l.1),
            _ => (0.0, 0.0),
        }
    }

    /// Offset of lane boundary `k` — `0` is the left edge, `lanes.len()` the
    /// right one. `None` where a median has opened the boundary into a gap,
    /// since there is no single line there to paint.
    fn boundary(&self, k: usize, median_at: Option<usize>) -> Option<f64> {
        if self.lanes.is_empty() {
            return None;
        }
        if median_at == Some(k) && self.median.is_some() {
            return None;
        }
        if k == 0 {
            return Some(self.lanes[0].0);
        }
        self.lanes.get(k - 1).map(|l| l.1)
    }
}

fn section(
    curve: &BakedCurve,
    dist: f64,
    t: f64,
    start: &RoadPoint,
    end: &RoadPoint,
    matched: &[MatchedLane],
    bridge: Option<&SegmentBridge>,
) -> Section {
    let e = ease_smooth(t);
    let mut pos = curve.sample(dist);
    let tan = curve.tangent(dist);
    // The bridge lifts the whole cross-section, so the deck carries its
    // markings, its median and its footways up with it.
    // Everything built from the section rides up together — the alternative is
    // a deck whose markings stayed on the ground.
    pos[2] += bridge.map_or(0.0, |b| b.lift_at(dist));
    // Left of travel, in the ground plane.
    let left = norm(cross([0.0, 0.0, 1.0], tan));

    let lane_w = lerp(start.lane_width, end.lane_width, e);
    let widths: Vec<f64> = matched
        .iter()
        .map(|m| lane_w * lane_scale(m.lane_type, t))
        .collect();
    let total: f64 = widths.iter().sum();

    // **The median is land taken out at the divider**, so the walk opens a gap
    // there. It widens the formation, so it also moves the left edge out by
    // half — otherwise growing a median slides the whole road sideways.
    let divider = divider_index(matched);
    let median_w = if divider.is_some() {
        lerp(start.median_width(), end.median_width(), e)
    } else {
        0.0
    };

    // Alignment: geometric centres the formation on the point, divider pins the
    // forward/reverse boundary — the middle of the median — to it.
    let left_edge = match start.alignment {
        super::lane::Alignment::Geometric => (total + median_w) * 0.5,
        super::lane::Alignment::Divider => {
            let rev: f64 = matched
                .iter()
                .zip(&widths)
                .filter(|(m, _)| m.lane_dir == LaneDir::Reverse)
                .map(|(_, w)| *w)
                .sum();
            rev + median_w * 0.5
        }
    };

    let mut lanes = Vec::with_capacity(widths.len());
    let mut median = None;
    let mut acc = left_edge;
    for (k, w) in widths.iter().enumerate() {
        if divider == Some(k) && median_w > 1e-6 {
            let top = acc;
            acc -= median_w;
            median = Some((top, acc));
        }
        lanes.push((acc, acc - w));
        acc -= w;
    }

    Section {
        pos,
        left,
        lanes,
        shoulder_l: lerp(start.shoulder_width_l, end.shoulder_width_l, e),
        shoulder_r: lerp(start.shoulder_width_r, end.shoulder_width_r, e),
        gutter: [
            lerp(start.gutter_profile[0], end.gutter_profile[0], e),
            lerp(start.gutter_profile[1], end.gutter_profile[1], e),
        ],
        thickness: lerp(
            start.underside_thickness.max(0.0),
            end.underside_thickness.max(0.0),
            e,
        ),
        median,
        sidewalk_l: lerp(start.sidewalk_l.max(0.0), end.sidewalk_l.max(0.0), e),
        sidewalk_r: lerp(start.sidewalk_r.max(0.0), end.sidewalk_r.max(0.0), e),
        kerb: lerp(start.kerb_height.max(0.0), end.kerb_height.max(0.0), e),
        walk_surface: start.sidewalk_surface,
        on_deck: bridge.is_some_and(|b| b.on_deck(dist)),
    }
}

/// The lane boundary where the two directions meet, if the road has one.
///
/// This is where a median goes and where the centre line is painted — the same
/// place, which is why a divided road has no centre line: the separation is
/// ground, and painting a yellow line down a planted strip is the sort of
/// detail that says the render was made by someone who had not seen a road.
fn divider_index(matched: &[MatchedLane]) -> Option<usize> {
    (1..matched.len()).find(|k| matched[k - 1].lane_dir != matched[*k].lane_dir)
}

/// Width of the painted lane markings, metres. Narrow enough to read as paint
/// at ground level and wide enough to survive a 2 km view.
const MARKING_WIDTH: f64 = 0.16;

/// How far markings float above the surface — enough to beat depth precision at
/// planet scale without reading as a kerb.
const MARKING_LIFT: f64 = 0.02;

/// Build one segment's mesh.
///
/// `density` is the loop-cut spacing in metres; `low_poly` multiplies it by
/// [`LOWPOLY_FACTOR`], which is what the addon does while a point is being
/// dragged.
pub fn build_segment(
    start: &RoadPoint,
    end: &RoadPoint,
    start_flip: bool,
    end_flip: bool,
    density: f64,
    low_poly: bool,
    bridge: Option<&SegmentBridge>,
) -> SegmentMesh {
    let mut mesh = SegmentMesh::default();
    if !start.create_geo || !end.create_geo {
        return mesh;
    }
    let matched = match_lanes(start, end, start_flip, end_flip);
    if matched.is_empty() {
        return mesh;
    }

    let curve = segment_curve(start, end, start_flip, end_flip);
    let total = curve.total();
    if total < 1e-3 {
        return mesh;
    }
    let step = (if low_poly { density * LOWPOLY_FACTOR } else { density }).max(0.5);
    let cuts = ((total / step).ceil() as usize).clamp(1, 512);

    let sections: Vec<Section> = (0..=cuts)
        .map(|i| {
            let t = i as f64 / cuts as f64;
            section(&curve, t * total, t, start, end, &matched, bridge)
        })
        .collect();

    // UV `v` runs along the road in metres so the trimsheet tiles at real
    // scale, matching the addon.
    let v_at = |i: usize| (i as f64 / cuts as f64 * total) as f32;

    for i in 0..cuts {
        let (a, b) = (&sections[i], &sections[i + 1]);
        let (v0, v1) = (v_at(i), v_at(i + 1));

        // ── lanes ───────────────────────────────────────────────────────────
        for (k, m) in matched.iter().enumerate() {
            let (al, ar) = a.lanes[k];
            let (bl, br) = b.lanes[k];
            let u0 = m.lane_type.uv_column() as f32 * UV_WIDTH;
            let u1 = u0 + UV_WIDTH;
            // Track's running surface is ballast, and ballast is what the
            // shoulder already is — so a rail lane borrows that rather than
            // inventing a colour the host would have to learn.
            let kind = if start.rail {
                SurfaceKind::Shoulder
            } else {
                SurfaceKind::Paved(start.surface)
            };
            mesh.quad(
                [a.at(al), a.at(ar), b.at(br), b.at(bl)],
                [[u0, v0], [u1, v0], [u1, v1], [u0, v1]],
                kind,
            );
        }

        // ── the median: land, kerbed on both sides ──────────────────────────
        if let (Some((al, ar)), Some((bl, br))) = (a.median, b.median) {
            let k = a.kerb.max(b.kerb);
            mesh.quad(
                [a.at_h(al, k), a.at_h(ar, k), b.at_h(br, k), b.at_h(bl, k)],
                [[0.0, v0], [1.0, v0], [1.0, v1], [0.0, v1]],
                SurfaceKind::Median,
            );
            // The two kerb faces. Without them the median is a floating slab
            // and the road under it shows through at every glancing angle.
            for (ao, bo) in [(al, bl), (ar, br)] {
                mesh.quad(
                    [a.at(ao), a.at_h(ao, k), b.at_h(bo, k), b.at(bo)],
                    [[0.0, v0], [0.0, v0], [0.0, v1], [0.0, v1]],
                    SurfaceKind::Kerb,
                );
            }
        }

        // ── shoulders ───────────────────────────────────────────────────────
        let (a_left, a_right) = a.edges();
        let (b_left, b_right) = b.edges();
        let su = LaneType::Shoulder.uv_column() as f32 * UV_WIDTH;
        if a.shoulder_l > 0.0 || b.shoulder_l > 0.0 {
            mesh.quad(
                [
                    a.at(a_left + a.shoulder_l),
                    a.at(a_left),
                    b.at(b_left),
                    b.at(b_left + b.shoulder_l),
                ],
                [[su, v0], [su + UV_WIDTH, v0], [su + UV_WIDTH, v1], [su, v1]],
                SurfaceKind::Shoulder,
            );
        }
        if a.shoulder_r > 0.0 || b.shoulder_r > 0.0 {
            mesh.quad(
                [
                    a.at(a_right),
                    a.at(a_right - a.shoulder_r),
                    b.at(b_right - b.shoulder_r),
                    b.at(b_right),
                ],
                [[su, v0], [su + UV_WIDTH, v0], [su + UV_WIDTH, v1], [su, v1]],
                SurfaceKind::Shoulder,
            );
        }

        // ── gutters ─────────────────────────────────────────────────────────
        //
        // `gutter_profile` is `[over, down]`: the edge extends `over` metres
        // further out and drops `down`. A negative `down` sinks the edge, which
        // is what stops a road reading as a slab sitting on the ground.
        if a.gutter[0].abs() > 1e-6 || a.gutter[1].abs() > 1e-6 {
            let al = a_left + a.shoulder_l;
            let bl = b_left + b.shoulder_l;
            mesh.quad(
                [
                    a.at_h(al + a.gutter[0], a.gutter[1]),
                    a.at(al),
                    b.at(bl),
                    b.at_h(bl + b.gutter[0], b.gutter[1]),
                ],
                [[0.0, v0], [UV_WIDTH, v0], [UV_WIDTH, v1], [0.0, v1]],
                SurfaceKind::Gutter,
            );
            let ar = a_right - a.shoulder_r;
            let br = b_right - b.shoulder_r;
            mesh.quad(
                [
                    a.at(ar),
                    a.at_h(ar - a.gutter[0], a.gutter[1]),
                    b.at_h(br - b.gutter[0], b.gutter[1]),
                    b.at(br),
                ],
                [[0.0, v0], [UV_WIDTH, v0], [UV_WIDTH, v1], [0.0, v1]],
                SurfaceKind::Gutter,
            );
        }

        // ── footways ────────────────────────────────────────────────────────
        //
        // Outside the shoulder and up a kerb, one per side. The addon leaves
        // these to whatever you build along its edge curves; a road through a
        // town is mostly footway, so they are part of the section here.
        for (side, aw, bw) in [
            (1.0f64, a.sidewalk_l, b.sidewalk_l),
            (-1.0f64, a.sidewalk_r, b.sidewalk_r),
        ] {
            if aw <= 1e-6 && bw <= 1e-6 {
                continue;
            }
            let (a_in, b_in) = if side > 0.0 {
                (a_left + a.shoulder_l, b_left + b.shoulder_l)
            } else {
                (a_right - a.shoulder_r, b_right - b.shoulder_r)
            };
            let (a_out, b_out) = (a_in + side * aw, b_in + side * bw);
            let k = a.kerb.max(b.kerb);
            mesh.quad(
                [
                    a.at_h(a_in, k),
                    a.at_h(a_out, k),
                    b.at_h(b_out, k),
                    b.at_h(b_in, k),
                ],
                [[0.0, v0], [1.0, v0], [1.0, v1], [0.0, v1]],
                SurfaceKind::Walk(a.walk_surface),
            );
            // The kerb face against the carriageway, and the drop off the back
            // so the footway is a raised strip rather than a floating one.
            mesh.quad(
                [a.at(a_in), a.at_h(a_in, k), b.at_h(b_in, k), b.at(b_in)],
                [[0.0, v0], [0.0, v0], [0.0, v1], [0.0, v1]],
                SurfaceKind::Kerb,
            );
            mesh.quad(
                [a.at_h(a_out, k), a.at(a_out), b.at(b_out), b.at_h(b_out, k)],
                [[0.0, v0], [0.0, v0], [0.0, v1], [0.0, v1]],
                SurfaceKind::Kerb,
            );
        }

        // ── underside ───────────────────────────────────────────────────────
        if a.thickness > 0.0 || b.thickness > 0.0 {
            let (al, ar) = (a_left + a.shoulder_l, a_right - a.shoulder_r);
            let (bl, br) = (b_left + b.shoulder_l, b_right - b.shoulder_r);
            mesh.quad(
                [
                    a.at_h(al, -a.thickness),
                    b.at_h(bl, -b.thickness),
                    b.at_h(br, -b.thickness),
                    a.at_h(ar, -a.thickness),
                ],
                [[0.0, v0], [0.0, v1], [1.0, v1], [1.0, v0]],
                SurfaceKind::Underside,
            );
            // The skirt down each side, so the road has an edge rather than a
            // floating surface with a floating floor under it.
            mesh.quad(
                [a.at(al), a.at_h(al, -a.thickness), b.at_h(bl, -b.thickness), b.at(bl)],
                [[0.0, v0], [0.0, v0], [0.0, v1], [0.0, v1]],
                SurfaceKind::Underside,
            );
            mesh.quad(
                [a.at(ar), b.at(br), b.at_h(br, -b.thickness), a.at_h(ar, -a.thickness)],
                [[1.0, v0], [1.0, v1], [1.0, v1], [1.0, v0]],
                SurfaceKind::Underside,
            );
        }

    }

    // ── markings ────────────────────────────────────────────────────────────
    //
    // The trimsheet paints these into the lane texture; a vertex-coloured host
    // has no texture to paint into, so the same information comes out as thin
    // strips at the lane boundaries.
    //
    // Their own pass, on their own finer sampling: a dash is 3 m and a loop cut
    // is 4 m or more, so drawing them on the surface's cross-sections made the
    // dash period a function of the road's curvature.
    if start.rail || end.rail {
        // **Track is laid, not painted.** Rails at each lane's centre and
        // sleepers across them, in place of the lane markings a road gets.
        build_track(&mut mesh, &curve, start, end, &matched, bridge, total);
    } else {
        build_markings(&mut mesh, &curve, start, end, &matched, bridge, total);
    }

    // ── the structure holding the deck up ───────────────────────────────────
    if let Some(b) = bridge {
        build_bridge(&mut mesh, &sections, &curve, b, total, cuts);
    }

    mesh
}

/// Deck fascia, barriers and the piers under a bridged segment.
///
/// The deck itself is the road surface, already lifted by
/// [`SegmentBridge::lift_at`]; this is everything you can see from underneath
/// and from the side, which is what makes a lifted road read as a bridge rather
/// than as a road that forgot to come down.
fn build_bridge(
    mesh: &mut SegmentMesh,
    sections: &[Section],
    curve: &BakedCurve,
    bridge: &SegmentBridge,
    total: f64,
    cuts: usize,
) {
    let depth = bridge.deck_depth.max(0.1);
    let tunnel = bridge.kind == super::bridge::StructureKind::Tunnel;

    for i in 0..cuts {
        let (a, b) = (&sections[i], &sections[i + 1]);
        if !a.on_deck && !b.on_deck {
            continue;
        }
        if tunnel {
            // **A tunnel is the same structure inverted.** The road has gone
            // down; what it needs is a bore over it and a wall each side, not
            // piers under it and a fascia to read the girder from.
            let (al, ar) = a.edges();
            let (bl, br) = b.edges();
            let (al, ar) = (al + a.shoulder_l, ar - a.shoulder_r);
            let (bl, br) = (bl + b.shoulder_l, br - b.shoulder_r);
            let (v0, v1) = (
                (i as f64 / cuts as f64 * total) as f32,
                ((i + 1) as f64 / cuts as f64 * total) as f32,
            );
            // Headroom: enough for a lorry, plus the structure over it.
            let head = bridge.barrier_height.max(1.0) + 4.0;
            mesh.quad(
                [
                    a.at_h(al, head),
                    b.at_h(bl, head),
                    b.at_h(br, head),
                    a.at_h(ar, head),
                ],
                [[0.0, v0], [0.0, v1], [1.0, v1], [1.0, v0]],
                SurfaceKind::Underside,
            );
            for (ao, bo) in [(al, bl), (ar, br)] {
                mesh.quad(
                    [a.at(ao), a.at_h(ao, head), b.at_h(bo, head), b.at(bo)],
                    [[0.0, v0], [0.0, v0], [0.0, v1], [0.0, v1]],
                    SurfaceKind::Deck,
                );
            }
            continue;
        }
        let (al, ar) = a.edges();
        let (bl, br) = b.edges();
        let (al, ar) = (al + a.shoulder_l + a.sidewalk_l, ar - a.shoulder_r - a.sidewalk_r);
        let (bl, br) = (bl + b.shoulder_l + b.sidewalk_l, br - b.shoulder_r - b.sidewalk_r);
        let (v0, v1) = ((i as f64 / cuts as f64 * total) as f32, ((i + 1) as f64 / cuts as f64 * total) as f32);

        // Soffit — the underside of the deck.
        mesh.quad(
            [
                a.at_h(al, -depth),
                b.at_h(bl, -depth),
                b.at_h(br, -depth),
                a.at_h(ar, -depth),
            ],
            [[0.0, v0], [0.0, v1], [1.0, v1], [1.0, v0]],
            SurfaceKind::Underside,
        );
        // Fascia down each side: the face you see the depth of the girder in.
        for (ao, bo) in [(al, bl), (ar, br)] {
            mesh.quad(
                [a.at(ao), a.at_h(ao, -depth), b.at_h(bo, -depth), b.at(bo)],
                [[0.0, v0], [0.0, v0], [0.0, v1], [0.0, v1]],
                SurfaceKind::Deck,
            );
        }
        // Barriers. Not decoration: an unedged deck reads as a ramp, and the
        // barrier is the line that tells you where the drop is.
        if bridge.railings && bridge.barrier_height > 0.0 {
            let h = bridge.barrier_height;
            for (ao, bo) in [(al, bl), (ar, br)] {
                mesh.quad(
                    [a.at(ao), a.at_h(ao, h), b.at_h(bo, h), b.at(bo)],
                    [[0.0, v0], [0.0, v0], [0.0, v1], [0.0, v1]],
                    SurfaceKind::Barrier,
                );
            }
        }
    }

    // ── piers ───────────────────────────────────────────────────────────────
    //
    // One per *built* support, standing from the ground to the soffit. Their
    // feet are at `z = 0`, which in this model means "the ground under them" —
    // so the host's drape plants each on whatever terrain is actually there and
    // one bridge crosses a valley whose floor it never measured.
    for (_, station) in bridge.built_piers() {
        let pos = curve.sample(station);
        let tan = curve.tangent(station);
        let side = norm(cross([0.0, 0.0, 1.0], tan));
        let top = bridge.deck - depth;
        if top <= 0.1 {
            continue;
        }
        let hw = bridge.pier_width.max(0.2) * 0.5;
        let hd = bridge.pier_depth.max(0.2) * 0.5;
        // The cap beam spreading the deck's load across the pier head — the
        // piece that makes a column read as *carrying* the deck rather than
        // touching it.
        let cap = bridge.pier_cap.max(0.0).min(top * 0.4);
        // Tapered: a fifth wider at the foot than at the head.
        push_column(
            mesh,
            pos,
            side,
            tan,
            hw,
            hd,
            0.0,
            top - cap,
            0.2,
            SurfaceKind::Pier,
        );
        if cap > 0.0 {
            // The cap runs *across* the road, so it is wide and shallow — that
            // proportion is most of what says "bridge" from a distance.
            push_prism(
                mesh,
                pos,
                side,
                tan,
                hw * 2.4,
                hd * 1.1,
                top - cap,
                top,
                SurfaceKind::Pier,
            );
        }
    }
}

/// Sides on a pier column. Eight reads as round at any distance a bridge is
/// looked at from, and costs sixteen triangles.
const PIER_SIDES: usize = 8;

/// A column between two heights, oriented to the road and **tapered**.
///
/// Octagonal and narrower at the top, because that is what a concrete pier is:
/// the load it carries grows toward the foot, so the section does too. A
/// constant-section rectangular block is the shape that made the bridge read as
/// four packing crates under a slab.
///
/// `spread` is the extra half-width at the foot as a fraction of the top.
#[allow(clippy::too_many_arguments)]
fn push_prism(
    mesh: &mut SegmentMesh,
    centre: V3,
    side: V3,
    along: V3,
    half_w: f64,
    half_d: f64,
    z0: f64,
    z1: f64,
    kind: SurfaceKind,
) {
    push_column(mesh, centre, side, along, half_w, half_d, z0, z1, 0.0, kind);
}

#[allow(clippy::too_many_arguments)]
fn push_column(
    mesh: &mut SegmentMesh,
    centre: V3,
    side: V3,
    along: V3,
    half_w: f64,
    half_d: f64,
    z0: f64,
    z1: f64,
    spread: f64,
    kind: SurfaceKind,
) {
    if z1 <= z0 {
        return;
    }
    // A ring of points at height `z`, scaled by `s`.
    let ring = |z: f64, s: f64| -> Vec<V3> {
        (0..PIER_SIDES)
            .map(|k| {
                let a = k as f64 / PIER_SIDES as f64 * std::f64::consts::TAU;
                let (w, d) = (a.cos() * half_w * s, a.sin() * half_d * s);
                [
                    centre[0] + side[0] * w + along[0] * d,
                    centre[1] + side[1] * w + along[1] * d,
                    centre[2] + z,
                ]
            })
            .collect()
    };
    let foot = ring(z0, 1.0 + spread);
    let head = ring(z1, 1.0);
    for k in 0..PIER_SIDES {
        let j = (k + 1) % PIER_SIDES;
        mesh.quad(
            [foot[k], foot[j], head[j], head[k]],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            kind,
        );
    }
    // Cap the top so a pier seen from above is not hollow.
    for k in 1..PIER_SIDES - 1 {
        mesh.tri(
            [head[0], head[k], head[k + 1]],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
            kind,
        );
    }
}

/// The painted lines, on a sampling fine enough for a 3 m dash.
fn build_markings(
    mesh: &mut SegmentMesh,
    curve: &BakedCurve,
    start: &RoadPoint,
    end: &RoadPoint,
    matched: &[MatchedLane],
    bridge: Option<&SegmentBridge>,
    total: f64,
) {
    let divider = divider_index(matched);
    let steps = ((total / MARKING_STEP).ceil() as usize).clamp(1, 2048);
    let sections: Vec<Section> = (0..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            section(curve, t * total, t, start, end, matched, bridge)
        })
        .collect();

    // ── lane arrows ─────────────────────────────────────────────────────────
    //
    // One per lane every `ARROW_PITCH`, pointing the way that lane runs. A
    // reverse lane's arrow points back down the road, which is the whole
    // information: two lanes side by side going opposite ways look identical
    // without them.
    let arrows = ((total / ARROW_PITCH).floor() as usize).min(64);
    for n in 0..arrows {
        // Offset half a pitch so a short road still gets one, and none lands on
        // the very end where the junction will cover it.
        let station = (n as f64 + 0.5) * ARROW_PITCH;
        let i = ((station / total) * steps as f64).round() as usize;
        if i == 0 || i + 1 >= sections.len() {
            continue;
        }
        let s = &sections[i];
        for (k, m) in matched.iter().enumerate() {
            if m.lane_type.is_transition() || m.lane_dir == LaneDir::None {
                continue;
            }
            let (l, r) = s.lanes[k];
            let mid = (l + r) * 0.5;
            let half_w = ((l - r).abs() * 0.18).min(0.9);
            // Reverse lanes run back down the road, so their arrow does too.
            let dir = if m.lane_dir == LaneDir::Reverse { -1.0 } else { 1.0 };
            let ahead = ((i as f64 + 6.0 * dir) as usize).clamp(1, sections.len() - 1);
            let tail_i = ((i as f64 - 6.0 * dir) as usize).clamp(1, sections.len() - 1);
            let head = &sections[ahead];
            let tail = &sections[tail_i];
            let (hl, hr) = head.lanes[k];
            let (tl, tr) = tail.lanes[k];
            let tip = head.at_h((hl + hr) * 0.5, MARKING_LIFT);
            let back = tail.at_h((tl + tr) * 0.5, MARKING_LIFT);
            let mark = SurfaceKind::Marking(Marking::SolidWhite);
            // The shaft.
            mesh.quad(
                [
                    s.at_h(mid - half_w * 0.35, MARKING_LIFT),
                    s.at_h(mid + half_w * 0.35, MARKING_LIFT),
                    [tip[0], tip[1], tip[2]],
                    [tip[0], tip[1], tip[2]],
                ],
                [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                mark,
            );
            // …and the head, a triangle spreading to the lane's width.
            mesh.tri(
                [
                    s.at_h(mid - half_w, MARKING_LIFT),
                    s.at_h(mid + half_w, MARKING_LIFT),
                    tip,
                ],
                [[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]],
                mark,
            );
            let _ = back;
        }
    }

    for k in 0..=matched.len() {
        let marking = boundary_marking(matched, k, divider, sections.first().and_then(|s| s.median));
        if marking == Marking::None {
            continue;
        }
        // A double yellow is two lines a hand's width apart, which is what
        // makes it read as a double yellow rather than a thick one.
        let offs: &[f64] = if marking == Marking::DoubleYellow {
            &[-0.16, 0.16]
        } else {
            &[0.0]
        };
        for i in 0..steps {
            let station = i as f64 / steps as f64 * total;
            if marking.is_dashed() && (station % DASH_PERIOD) > DASH_ON {
                continue;
            }
            let (a, b) = (&sections[i], &sections[i + 1]);
            let (v0, v1) = (station as f32, (station + total / steps as f64) as f32);
            let (Some(a_off), Some(b_off)) = (a.boundary(k, divider), b.boundary(k, divider)) else {
                continue;
            };
            for d in offs {
                let (ao, bo) = (a_off + d, b_off + d);
                let h = MARKING_LIFT;
                mesh.quad(
                    [
                        a.at_h(ao - MARKING_WIDTH * 0.5, h),
                        a.at_h(ao + MARKING_WIDTH * 0.5, h),
                        b.at_h(bo + MARKING_WIDTH * 0.5, h),
                        b.at_h(bo - MARKING_WIDTH * 0.5, h),
                    ],
                    [[0.0, v0], [1.0, v0], [1.0, v1], [0.0, v1]],
                    SurfaceKind::Marking(marking),
                );
            }
        }
    }
}

/// What is painted at boundary `k` — between lane `k-1` and lane `k`.
///
/// **Derived from the lane directions, not from the trimsheet columns.** The
/// columns encode markings for a lane drawn pointing *up*, so "the left side of
/// this column" means the left of that lane as the texture was authored — which
/// is the road's left for a forward lane and its right for a reverse one. A
/// vertex-coloured host has no texture to mirror, so reading the columns
/// directly painted a double yellow at every boundary next to a `Fast` lane
/// instead of only at the one the two directions actually meet at.
///
/// The three cases are the three a road has: the outside edge is solid white,
/// the line between opposing directions is double yellow, and everything
/// between lanes going the same way is dashed white.
fn boundary_marking(
    matched: &[MatchedLane],
    k: usize,
    divider: Option<usize>,
    median: Option<(f64, f64)>,
) -> Marking {
    // **A divided road has no centre line.** The two directions are separated
    // by ground; a yellow line down the middle of a planted median is the
    // detail that says the render was made by someone who had not seen a road.
    if divider == Some(k) && median.is_some() {
        return Marking::None;
    }
    let left = k.checked_sub(1).and_then(|i| matched.get(i));
    let right = matched.get(k);
    match (left, right) {
        (None, None) => Marking::None,
        // **The outside edge is always painted, taper or not.** Suppressing it
        // next to a transition lane is what put a gap in the kerb line exactly
        // where a road narrows — the one place a driver most needs to see where
        // the edge has gone. The line follows the taper because the boundary it
        // is drawn on does.
        (None, Some(_)) | (Some(_), None) => Marking::SolidWhite,
        // *Between* two lanes it is another matter: a lane being added has not
        // arrived yet, and a lane line that tapers to nothing reads as a
        // mistake rather than as a merge.
        (Some(a), Some(b))
            if a.lane_type.is_transition() || b.lane_type.is_transition() =>
        {
            Marking::None
        }
        (Some(a), Some(b)) if a.lane_dir != b.lane_dir => Marking::DoubleYellow,
        (Some(_), Some(_)) => Marking::DottedWhite,
    }
}

/// A painted lane arrow every so many metres.
///
/// **Which way a lane runs is a property of the lane**, and until it is on the
/// road the only place it exists is the `traffic_dir` array in a panel. Arrows
/// are how a driver — and a reader of the render — knows.
const ARROW_PITCH: f64 = 45.0;

/// Painted dash cycle: three metres of line, six of gap.
const DASH_ON: f64 = 3.0;
const DASH_PERIOD: f64 = 9.0;

/// Spacing of the cross-sections the markings are drawn on.
///
/// Independent of `density`, and deliberately finer: the loop cuts are as far
/// apart as the surface needs (4 m by default, more on a straight), and quantising
/// a 3 m dash to a 4 m cut turns the centre line into a dotted smear whose
/// period depends on how curvy the road is.
const MARKING_STEP: f64 = 1.0;

/// Ballast, sleepers and rails, in place of the paint a road gets.
///
/// A lane becomes a track: two running rails at standard gauge either side of
/// the lane's centre, on sleepers laid across it. The formation, the shoulders
/// and the gutter are the road's — which is the point of `rail` being one flag
/// on the cross-section rather than a parallel type.
fn build_track(
    mesh: &mut SegmentMesh,
    curve: &BakedCurve,
    start: &RoadPoint,
    end: &RoadPoint,
    matched: &[MatchedLane],
    bridge: Option<&SegmentBridge>,
    total: f64,
) {
    /// Standard gauge — 1,435 mm, the gauge of most of the world's network and
    /// of Tanzania's SGR.
    const GAUGE: f64 = 1.435;
    const RAIL_W: f64 = 0.07;
    const RAIL_H: f64 = 0.16;
    /// Sleepers every 60 cm, which is the real spacing.
    const SLEEPER_PITCH: f64 = 0.6;
    const SLEEPER_W: f64 = 0.26;
    const SLEEPER_H: f64 = 0.04;

    let steps = ((total / SLEEPER_PITCH).ceil() as usize).clamp(1, 4096);
    let sections: Vec<Section> = (0..=steps)
        .map(|i| {
            let t = i as f64 / steps as f64;
            section(curve, t * total, t, start, end, matched, bridge)
        })
        .collect();

    for i in 0..steps {
        let (a, b) = (&sections[i], &sections[i + 1]);
        let station = i as f64 / steps as f64 * total;
        let (v0, v1) = (station as f32, (station + total / steps as f64) as f32);
        for k in 0..matched.len() {
            let (al, ar) = a.lanes[k];
            let (bl, br) = b.lanes[k];
            let (ac, bc) = ((al + ar) * 0.5, (bl + br) * 0.5);
            // The sleeper: one short bar across the track, every pitch.
            mesh.quad(
                [
                    a.at_h(ac - SLEEPER_W * 0.5 - GAUGE * 0.5, SLEEPER_H),
                    a.at_h(ac + SLEEPER_W * 0.5 + GAUGE * 0.5, SLEEPER_H),
                    b.at_h(bc + SLEEPER_W * 0.5 + GAUGE * 0.5, SLEEPER_H),
                    b.at_h(bc - SLEEPER_W * 0.5 - GAUGE * 0.5, SLEEPER_H),
                ],
                [[0.0, v0], [1.0, v0], [1.0, v1], [0.0, v1]],
                SurfaceKind::Sleeper,
            );
            // …and the two running rails on top of it.
            for side in [-1.0f64, 1.0] {
                let (ao, bo) = (ac + side * GAUGE * 0.5, bc + side * GAUGE * 0.5);
                let h = SLEEPER_H + RAIL_H;
                mesh.quad(
                    [
                        a.at_h(ao - RAIL_W, h),
                        a.at_h(ao + RAIL_W, h),
                        b.at_h(bo + RAIL_W, h),
                        b.at_h(bo - RAIL_W, h),
                    ],
                    [[0.0, v0], [1.0, v0], [1.0, v1], [0.0, v1]],
                    SurfaceKind::Rail,
                );
                // The web, so a rail has a side and catches the light.
                for d in [-RAIL_W, RAIL_W] {
                    mesh.quad(
                        [
                            a.at_h(ao + d, SLEEPER_H),
                            a.at_h(ao + d, h),
                            b.at_h(bo + d, h),
                            b.at_h(bo + d, SLEEPER_H),
                        ],
                        [[0.0, v0], [0.0, v0], [0.0, v1], [0.0, v1]],
                        SurfaceKind::Rail,
                    );
                }
            }
        }
    }
}

/// The AI lanes for one segment — Godot `generate_lane_segments`.
///
/// One [`RoadLane`] per matched lane, running the lane's own direction (so a
/// reverse lane's curve runs from the far end back), tagged `F#`/`R#` outward
/// from the divider so the neighbouring segment can find its counterpart.
pub fn generate_lane_segments(
    start: &RoadPoint,
    end: &RoadPoint,
    start_flip: bool,
    end_flip: bool,
    density: f64,
) -> Vec<RoadLane> {
    let matched = match_lanes(start, end, start_flip, end_flip);
    if matched.is_empty() {
        return Vec::new();
    }
    let curve = segment_curve(start, end, start_flip, end_flip);
    let total = curve.total();
    if total < 1e-3 {
        return Vec::new();
    }
    let cuts = ((total / density.max(1.0)).ceil() as usize).clamp(1, 256);
    let sections: Vec<Section> = (0..=cuts)
        .map(|i| {
            let t = i as f64 / cuts as f64;
            section(&curve, t * total, t, start, end, &matched, None)
        })
        .collect();

    // Index outward from the divider, which is what `F0` means: the first
    // forward lane away from the centre, not the first lane in the array.
    let first_fwd = matched.iter().position(|m| m.lane_dir == LaneDir::Forward);
    let mut out = Vec::with_capacity(matched.len());
    for (k, m) in matched.iter().enumerate() {
        let index = match (m.lane_dir, first_fwd) {
            (LaneDir::Forward, Some(f)) => k - f,
            (LaneDir::Forward, None) => k,
            (_, Some(f)) => f - 1 - k,
            (_, None) => matched.len() - 1 - k,
        };
        let suffix = match m.lane_type {
            LaneType::TransitionAdd => "a",
            LaneType::TransitionRem => "r",
            _ => "",
        };
        let tag = lane_tag(m.lane_dir, index, suffix);
        let mut curve: Vec<V3> = sections
            .iter()
            .map(|s| {
                let (l, r) = s.lanes[k];
                let mid = (l + r) * 0.5;
                s.at(mid)
            })
            .collect();
        if m.lane_dir == LaneDir::Reverse {
            curve.reverse();
        }
        out.push(RoadLane {
            name: format!("{}_{}", RoadSegment::id(GraphId::Point(0), GraphId::Point(0)), tag),
            curve,
            direction: m.lane_dir,
            lane_type: m.lane_type,
            prior_tag: tag.clone(),
            next_tag: tag.clone(),
            tag,
            transition: m.lane_type.is_transition(),
            ..Default::default()
        });
    }
    out
}

/// The three decorative edge curves — Godot's `edge_R`, `edge_F`, `edge_C`.
///
/// Returned as `(reverse edge, centre, forward edge)`: the outside of the
/// reverse-lane side, the centre line, and the outside of the forward side.
pub fn generate_edge_curves(
    start: &RoadPoint,
    end: &RoadPoint,
    start_flip: bool,
    end_flip: bool,
    density: f64,
) -> Option<(Vec<V3>, Vec<V3>, Vec<V3>)> {
    let matched = match_lanes(start, end, start_flip, end_flip);
    if matched.is_empty() {
        return None;
    }
    let curve = segment_curve(start, end, start_flip, end_flip);
    let total = curve.total();
    if total < 1e-3 {
        return None;
    }
    let cuts = ((total / density.max(1.0)).ceil() as usize).clamp(1, 256);
    let divider = matched
        .iter()
        .position(|m| m.lane_dir == LaneDir::Forward)
        .unwrap_or(0);

    let mut rev = Vec::with_capacity(cuts + 1);
    let mut ctr = Vec::with_capacity(cuts + 1);
    let mut fwd = Vec::with_capacity(cuts + 1);
    for i in 0..=cuts {
        let t = i as f64 / cuts as f64;
        let s = section(&curve, t * total, t, start, end, &matched, None);
        let (l, r) = s.edges();
        rev.push(s.at(l + s.shoulder_l));
        // The centre curve follows the median's middle where there is one, and
        // the divider boundary where there is not.
        ctr.push(s.at(match s.median {
            Some((a, b)) => (a + b) * 0.5,
            None => s.boundary(divider, None).unwrap_or(0.0),
        }));
        fwd.push(s.at(r - s.shoulder_r));
    }
    Some((rev, ctr, fwd))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roadgen::point::RoadPoint;

    fn pair() -> (RoadPoint, RoadPoint) {
        let a = RoadPoint::new("a", [0.0, 0.0, 0.0], 0.0);
        let b = RoadPoint::new("b", [100.0, 0.0, 0.0], 0.0);
        (a, b)
    }

    #[test]
    fn two_identical_four_lane_ends_match_lane_for_lane() {
        let (a, b) = pair();
        let m = match_lanes(&a, &b, false, false);
        assert_eq!(m.len(), 4);
        assert_eq!(m[0].lane_dir, LaneDir::Reverse);
        assert_eq!(m[3].lane_dir, LaneDir::Forward);
        assert!(m.iter().all(|l| !l.lane_type.is_transition()));
    }

    /// **The taper.** A four-lane end meeting a six-lane end grows the two
    /// missing lanes rather than stepping.
    #[test]
    fn a_wider_end_adds_transition_lanes() {
        let (a, mut b) = pair();
        b.traffic_dir = vec![
            LaneDir::Reverse,
            LaneDir::Reverse,
            LaneDir::Reverse,
            LaneDir::Forward,
            LaneDir::Forward,
            LaneDir::Forward,
        ];
        b.assign_lanes();
        let m = match_lanes(&a, &b, false, false);
        assert_eq!(m.len(), 6);
        assert_eq!(
            m.iter().filter(|l| l.lane_type == LaneType::TransitionAdd).count(),
            2,
            "{m:?}"
        );
    }

    #[test]
    fn a_narrower_end_removes_lanes() {
        let (mut a, b) = pair();
        a.traffic_dir = vec![
            LaneDir::Reverse,
            LaneDir::Reverse,
            LaneDir::Reverse,
            LaneDir::Forward,
            LaneDir::Forward,
            LaneDir::Forward,
        ];
        a.assign_lanes();
        let m = match_lanes(&a, &b, false, false);
        assert_eq!(
            m.iter().filter(|l| l.lane_type == LaneType::TransitionRem).count(),
            2,
            "{m:?}"
        );
    }

    /// Two one-way roads pointing at each other cannot be joined, and saying so
    /// is the point — a segment built anyway would drive both ways at once.
    #[test]
    fn opposing_one_way_ends_refuse_to_match() {
        let (mut a, mut b) = pair();
        a.traffic_dir = vec![LaneDir::Forward, LaneDir::Forward];
        a.assign_lanes();
        b.traffic_dir = vec![LaneDir::Reverse, LaneDir::Reverse];
        b.assign_lanes();
        assert!(match_lanes(&a, &b, false, false).is_empty());
    }

    #[test]
    fn a_one_way_end_cannot_meet_a_two_way_end() {
        let (mut a, b) = pair();
        a.traffic_dir = vec![LaneDir::Forward, LaneDir::Forward];
        a.assign_lanes();
        assert!(match_lanes(&a, &b, false, false).is_empty());
    }

    #[test]
    fn a_lane_array_with_reverse_after_forward_is_invalid() {
        let (mut a, b) = pair();
        a.traffic_dir = vec![LaneDir::Forward, LaneDir::Reverse, LaneDir::Forward];
        a.lanes = vec![LaneType::Slow; 3];
        assert!(match_lanes(&a, &b, false, false).is_empty());
    }

    /// The whole cross-section: lanes, both shoulders, both gutters, markings.
    #[test]
    fn a_segment_builds_a_road_shaped_mesh() {
        let (a, b) = pair();
        let mesh = build_segment(&a, &b, false, false, 8.0, false, None);
        assert!(mesh.triangle_count() > 40, "{}", mesh.triangle_count());
        let has = |f: &dyn Fn(SurfaceKind) -> bool| mesh.verts.iter().any(|v| f(v.kind));
        // The carriageway now carries its *material* rather than a trimsheet
        // column, so a host with no texture can colour it.
        assert!(has(&|k| matches!(k, SurfaceKind::Paved(_))));
        assert!(has(&|k| k == SurfaceKind::Shoulder));
        assert!(has(&|k| k == SurfaceKind::Gutter));
        assert!(has(&|k| matches!(k, SurfaceKind::Marking(_))));
        // Every vertex is finite: one NaN takes the whole draw call with it.
        for v in &mesh.verts {
            assert!(v.pos.iter().all(|c| c.is_finite()), "{v:?}");
            assert!(v.normal.iter().all(|c| c.is_finite()), "{v:?}");
        }
        // The road is 100 m long and about 20 m wide, and nothing escapes that.
        let max_y = mesh.verts.iter().map(|v| v.pos[1].abs()).fold(0.0, f32::max);
        assert!(max_y < 15.0, "road is {max_y} m off its centre line");
    }

    /// **The markings a road actually has**: solid white at both outside
    /// edges, one double yellow where the two directions meet, dashed white
    /// between lanes going the same way — and nowhere else.
    ///
    /// Reading the trimsheet columns instead put a double yellow at every
    /// boundary beside a `Fast` lane, because a column's "left" is the left of
    /// the lane *as the texture was drawn*, which is the road's right for a
    /// reverse lane.
    #[test]
    fn a_four_lane_road_has_one_centre_line_and_two_edges() {
        let (a, b) = pair();
        let m = match_lanes(&a, &b, false, false);
        let marks: Vec<Marking> = (0..=m.len()).map(|k| boundary_marking(&m, k, divider_index(&m), None)).collect();
        assert_eq!(
            marks,
            vec![
                Marking::SolidWhite,
                Marking::DottedWhite,
                Marking::DoubleYellow,
                Marking::DottedWhite,
                Marking::SolidWhite,
            ]
        );
    }

    /// A one-way road has no opposing traffic, so it has no yellow at all.
    #[test]
    fn a_one_way_road_has_no_centre_line() {
        let (mut a, mut b) = pair();
        for p in [&mut a, &mut b] {
            p.traffic_dir = vec![LaneDir::Forward; 3];
            p.assign_lanes();
        }
        let m = match_lanes(&a, &b, false, false);
        let marks: Vec<Marking> = (0..=m.len()).map(|k| boundary_marking(&m, k, divider_index(&m), None)).collect();
        assert!(
            !marks.contains(&Marking::DoubleYellow),
            "a one-way road grew a centre line: {marks:?}"
        );
        assert_eq!(marks.first(), Some(&Marking::SolidWhite));
        assert_eq!(marks.last(), Some(&Marking::SolidWhite));
    }

    /// The centre line is continuous and the lane lines are broken — the
    /// difference is what tells a driver which one may be crossed.
    #[test]
    fn the_centre_line_is_solid_and_the_lane_lines_are_dashed() {
        let (a, b) = pair();
        let mesh = build_segment(&a, &b, false, false, 4.0, false, None);
        let count = |m: Marking| {
            mesh.verts
                .iter()
                .filter(|v| v.kind == SurfaceKind::Marking(m))
                .count()
        };
        let yellow = count(Marking::DoubleYellow);
        let dashed = count(Marking::DottedWhite);
        assert!(yellow > 0 && dashed > 0, "yellow {yellow}, dashed {dashed}");
        // Two dashed boundaries against one (doubled) yellow one, but the
        // dashes are only on a third of the time — so the unbroken line wins.
        assert!(
            yellow > dashed,
            "the dashed lines cover more road than the solid centre: {yellow} vs {dashed}"
        );
    }

    /// **Land between the lanes.** The median is taken out at the divider, so
    /// the two carriageways sit either side of it — and it widens the road
    /// rather than eating it, so growing one does not slide the lanes sideways.
    #[test]
    fn a_median_puts_ground_between_the_carriageways() {
        let (mut a, mut b) = pair();
        for p in [&mut a, &mut b] {
            p.median = 5.0;
        }
        let mesh = build_segment(&a, &b, false, false, 8.0, false, None);
        let median: Vec<&SegVert> = mesh
            .verts
            .iter()
            .filter(|v| v.kind == SurfaceKind::Median)
            .collect();
        assert!(!median.is_empty(), "no median was built");
        // It straddles the centre line, and it is as wide as it was asked to be.
        let lo = median.iter().map(|v| v.pos[1]).fold(f32::MAX, f32::min);
        let hi = median.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max);
        assert!((hi - lo - 5.0).abs() < 0.01, "median is {} m wide", hi - lo);
        assert!(lo < 0.0 && hi > 0.0, "median at {lo}..{hi} is off centre");
        // It stands on a kerb rather than being paint.
        assert!(median.iter().all(|v| v.pos[2] > 0.05), "the median is flat");
        assert!(mesh.verts.iter().any(|v| v.kind == SurfaceKind::Kerb));
    }

    /// …and a divided road has **no centre line**: the separation is ground,
    /// not paint.
    #[test]
    fn a_divided_road_loses_its_centre_line() {
        let (mut a, mut b) = pair();
        let undivided = build_segment(&a, &b, false, false, 8.0, false, None);
        assert!(undivided
            .verts
            .iter()
            .any(|v| v.kind == SurfaceKind::Marking(Marking::DoubleYellow)));

        for p in [&mut a, &mut b] {
            p.median = 4.0;
        }
        let divided = build_segment(&a, &b, false, false, 8.0, false, None);
        assert!(
            !divided
                .verts
                .iter()
                .any(|v| v.kind == SurfaceKind::Marking(Marking::DoubleYellow)),
            "a yellow line was painted down the median"
        );
        // The outside edges are still marked.
        assert!(divided
            .verts
            .iter()
            .any(|v| v.kind == SurfaceKind::Marking(Marking::SolidWhite)));
    }

    /// A footway is outside the shoulder and up a kerb — a raised strip, not a
    /// differently coloured piece of road.
    #[test]
    fn a_sidewalk_is_raised_outside_the_shoulder() {
        let (mut a, mut b) = pair();
        for p in [&mut a, &mut b] {
            p.sidewalk_l = 2.0;
            p.sidewalk_r = 2.0;
        }
        let mesh = build_segment(&a, &b, false, false, 8.0, false, None);
        let walk: Vec<&SegVert> = mesh
            .verts
            .iter()
            .filter(|v| matches!(v.kind, SurfaceKind::Walk(_)))
            .collect();
        assert!(!walk.is_empty(), "no footway was built");
        assert!(walk.iter().all(|v| v.pos[2] > 0.05), "the footway is not raised");
        // It sits outside the carriageway and both shoulders: 16 m of lanes,
        // 2 m of shoulder, then the footway.
        let out = walk.iter().map(|v| v.pos[1].abs()).fold(0.0f32, f32::max);
        assert!(out > 10.0 && out < 14.0, "footway edge at {out} m");
    }

    /// A road with no footway does not grow one.
    #[test]
    fn no_sidewalk_means_no_sidewalk() {
        let (a, b) = pair();
        let mesh = build_segment(&a, &b, false, false, 8.0, false, None);
        assert!(!mesh.verts.iter().any(|v| matches!(v.kind, SurfaceKind::Walk(_))));
    }

    /// **The bridge**: the deck is the road lifted, and under it are piers, a
    /// soffit and a fascia. Ramps at each end so it is reached rather than
    /// stepped up to.
    #[test]
    fn a_bridge_lifts_the_deck_and_stands_it_on_piers() {
        let mut a = RoadPoint::new("a", [0.0, 0.0, 0.0], 0.0);
        let mut b = RoadPoint::new("b", [400.0, 0.0, 0.0], 0.0);
        a.next_mag = 40.0;
        b.prior_mag = 40.0;
        let mut br = SegmentBridge::new(0, 1, 120.0, 280.0, 12.0);
        br.span = 40.0;
        br.sync_piers();

        let plain = build_segment(&a, &b, false, false, 4.0, false, None);
        let mesh = build_segment(&a, &b, false, false, 4.0, false, Some(&br));
        assert!(mesh.triangle_count() > plain.triangle_count());

        let has = |k: SurfaceKind| mesh.verts.iter().any(|v| v.kind == k);
        assert!(has(SurfaceKind::Pier), "no piers");
        assert!(has(SurfaceKind::Deck), "no fascia");
        assert!(has(SurfaceKind::Barrier), "no barrier");

        // The deck is up at 12 m and the piers reach back down to the ground.
        let top = mesh.verts.iter().map(|v| v.pos[2]).fold(f32::MIN, f32::max);
        assert!(top >= 12.0, "deck only reached {top} m");
        let feet = mesh
            .verts
            .iter()
            .filter(|v| v.kind == SurfaceKind::Pier)
            .map(|v| v.pos[2])
            .fold(f32::MAX, f32::min);
        assert!(feet.abs() < 0.01, "the piers stop at {feet} m above the ground");

        // Nothing is lifted clear of the bridge and its ramps.
        let (toe, _) = br.extent();
        let early = mesh
            .verts
            .iter()
            .filter(|v| (v.pos[0] as f64) < toe - 5.0)
            .map(|v| v.pos[2])
            .fold(f32::MIN, f32::max);
        assert!(early < 0.5, "the road is {early} m up before the bridge starts");
    }

    /// Dropping a pier removes it from the mesh — the control is real, not a
    /// checkbox over a fixed model.
    #[test]
    fn dropping_a_pier_removes_it_from_the_mesh() {
        let mut a = RoadPoint::new("a", [0.0, 0.0, 0.0], 0.0);
        let mut b = RoadPoint::new("b", [400.0, 0.0, 0.0], 0.0);
        a.next_mag = 40.0;
        b.prior_mag = 40.0;
        let mut br = SegmentBridge::new(0, 1, 100.0, 300.0, 10.0);
        br.span = 50.0;
        br.sync_piers();
        let all = build_segment(&a, &b, false, false, 4.0, false, Some(&br))
            .verts
            .iter()
            .filter(|v| v.kind == SurfaceKind::Pier)
            .count();

        br.piers[1] = false;
        let fewer = build_segment(&a, &b, false, false, 4.0, false, Some(&br))
            .verts
            .iter()
            .filter(|v| v.kind == SurfaceKind::Pier)
            .count();
        assert!(fewer < all, "{all} → {fewer} pier vertices");
        assert!(fewer > 0, "every pier vanished");
    }

    /// **Track is the same way with rails instead of paint** — one flag, so
    /// everything else (junctions, grade, bridges, Select, undo) works for it
    /// by construction rather than by a parallel implementation.
    #[test]
    fn a_rail_way_is_laid_not_painted() {
        let (mut a, mut b) = pair();
        for p in [&mut a, &mut b] {
            p.rail = true;
            p.traffic_dir = vec![LaneDir::Reverse, LaneDir::Forward];
            p.assign_lanes();
            p.lane_width = 5.3;
        }
        let mesh = build_segment(&a, &b, false, false, 8.0, false, None);
        let has = |k: SurfaceKind| mesh.verts.iter().any(|v| v.kind == k);
        assert!(has(SurfaceKind::Rail), "no rails");
        assert!(has(SurfaceKind::Sleeper), "no sleepers");
        // Nothing is painted on track.
        assert!(
            !mesh.verts.iter().any(|v| matches!(v.kind, SurfaceKind::Marking(_))),
            "track grew lane markings"
        );

        // Rails come in pairs at standard gauge about each track's centre.
        let rails: Vec<f32> = mesh
            .verts
            .iter()
            .filter(|v| v.kind == SurfaceKind::Rail)
            .map(|v| v.pos[1])
            .collect();
        let hi = rails.iter().copied().fold(f32::MIN, f32::max);
        let lo = rails.iter().copied().fold(f32::MAX, f32::min);
        // Two tracks 5.3 m apart, each 1.435 m across: the outermost rails are
        // about 6.7 m apart.
        assert!((6.0..8.0).contains(&(hi - lo)), "rails span {} m", hi - lo);

        // …and the same way with the flag off is a road again.
        a.rail = false;
        b.rail = false;
        let road = build_segment(&a, &b, false, false, 8.0, false, None);
        assert!(!road.verts.iter().any(|v| v.kind == SurfaceKind::Rail));
        assert!(road.verts.iter().any(|v| matches!(v.kind, SurfaceKind::Marking(_))));
    }

    /// A bridge carries track exactly as it carries road — the whole reason
    /// rail is a flag and not a second model.
    #[test]
    fn a_bridge_carries_track_the_same_way_it_carries_road() {
        let mut a = RoadPoint::new("a", [0.0, 0.0, 0.0], 0.0);
        let mut b = RoadPoint::new("b", [400.0, 0.0, 0.0], 0.0);
        for p in [&mut a, &mut b] {
            p.rail = true;
            p.next_mag = 40.0;
            p.prior_mag = 40.0;
        }
        let br = SegmentBridge::new(0, 1, 120.0, 280.0, 12.0);
        let mesh = build_segment(&a, &b, false, false, 4.0, false, Some(&br));
        assert!(mesh.verts.iter().any(|v| v.kind == SurfaceKind::Pier), "no piers under the track");
        assert!(mesh.verts.iter().any(|v| v.kind == SurfaceKind::Rail));
        // The rails went up with the deck.
        let rail_top = mesh
            .verts
            .iter()
            .filter(|v| v.kind == SurfaceKind::Rail)
            .map(|v| v.pos[2])
            .fold(f32::MIN, f32::max);
        assert!(rail_top > 11.0, "the track stayed on the ground at {rail_top} m");
    }

    /// **A road that narrows keeps its edge line.** Suppressing every marking
    /// beside a transition lane put a gap in the kerb line exactly where the
    /// road changes width — the one place it most needs to be visible.
    #[test]
    fn the_edge_line_survives_a_lane_taper() {
        let (mut a, mut b) = pair();
        a.traffic_dir = vec![LaneDir::Reverse, LaneDir::Forward, LaneDir::Forward];
        a.assign_lanes();
        b.traffic_dir = vec![LaneDir::Reverse, LaneDir::Forward];
        b.assign_lanes();
        let m = match_lanes(&a, &b, false, false);
        assert!(m.iter().any(|l| l.lane_type.is_transition()), "no taper: {m:?}");

        let divider = divider_index(&m);
        // Both outer edges are painted…
        assert_eq!(boundary_marking(&m, 0, divider, None), Marking::SolidWhite);
        assert_eq!(boundary_marking(&m, m.len(), divider, None), Marking::SolidWhite);
        // …and the line beside the lane that is going away is not, because a
        // lane line tapering to nothing reads as a mistake rather than a merge.
        let taper = m.iter().position(|l| l.lane_type.is_transition()).unwrap();
        assert_eq!(boundary_marking(&m, taper, divider, None), Marking::None);

        // In the mesh, the edge line runs the whole length.
        let mesh = build_segment(&a, &b, false, false, 8.0, false, None);
        let solid: Vec<f32> = mesh
            .verts
            .iter()
            .filter(|v| v.kind == SurfaceKind::Marking(Marking::SolidWhite))
            .map(|v| v.pos[0])
            .collect();
        assert!(!solid.is_empty());
        let lo = solid.iter().copied().fold(f32::MAX, f32::min);
        let hi = solid.iter().copied().fold(f32::MIN, f32::max);
        assert!(lo < 5.0 && hi > 95.0, "edge line only covers {lo}..{hi} of 100 m");
    }

    /// A low-poly preview is the same road with fewer cuts — that is the only
    /// difference, and it is what makes dragging a point cheap.
    #[test]
    fn low_poly_builds_the_same_road_with_fewer_triangles() {
        let (a, b) = pair();
        let full = build_segment(&a, &b, false, false, 4.0, false, None);
        let low = build_segment(&a, &b, false, false, 4.0, true, None);
        assert!(low.triangle_count() < full.triangle_count());
        assert!(low.triangle_count() > 0);
    }

    #[test]
    fn a_point_with_geometry_turned_off_builds_nothing() {
        let (mut a, b) = pair();
        a.create_geo = false;
        assert!(build_segment(&a, &b, false, false, 4.0, false, None).is_empty());
    }

    #[test]
    fn an_underside_adds_a_floor_and_a_skirt() {
        let (mut a, mut b) = pair();
        a.underside_thickness = 0.5;
        b.underside_thickness = 0.5;
        let mesh = build_segment(&a, &b, false, false, 8.0, false, None);
        assert!(mesh.verts.iter().any(|v| v.kind == SurfaceKind::Underside));
        let min_z = mesh.verts.iter().map(|v| v.pos[2]).fold(f32::MAX, f32::min);
        assert!(min_z <= -0.49, "underside only reached {min_z}");
    }

    /// Lanes are tagged outward from the divider, which is what lets two
    /// segments with different lane counts still connect their inner lanes.
    #[test]
    fn lane_paths_are_tagged_outward_from_the_divider() {
        let (a, b) = pair();
        let lanes = generate_lane_segments(&a, &b, false, false, 4.0);
        assert_eq!(lanes.len(), 4);
        let tags: Vec<&str> = lanes.iter().map(|l| l.tag.as_str()).collect();
        assert_eq!(tags, vec!["R1", "R0", "F0", "F1"]);
        // Reverse lanes run the other way down the road.
        let rev = &lanes[0];
        assert!(rev.curve[0][0] > rev.curve[rev.curve.len() - 1][0]);
        let fwd = &lanes[2];
        assert!(fwd.curve[0][0] < fwd.curve[fwd.curve.len() - 1][0]);
        // …and every one is as long as the road.
        for l in &lanes {
            assert!((l.length() - 100.0).abs() < 2.0, "{} is {} m", l.tag, l.length());
        }
    }

    #[test]
    fn the_edge_curves_bracket_the_centre_line() {
        let (a, b) = pair();
        let (rev, ctr, fwd) = generate_edge_curves(&a, &b, false, false, 8.0).unwrap();
        assert_eq!(rev.len(), ctr.len());
        assert_eq!(ctr.len(), fwd.len());
        for k in 0..ctr.len() {
            assert!(rev[k][1] > ctr[k][1], "reverse edge is not left of centre");
            assert!(fwd[k][1] < ctr[k][1], "forward edge is not right of centre");
        }
    }

    /// A curved segment follows its bezier rather than cutting the corner.
    #[test]
    fn a_turn_bends_the_road() {
        let mut a = RoadPoint::new("a", [0.0, 0.0, 0.0], 0.0);
        let mut b = RoadPoint::new("b", [100.0, 100.0, 0.0], std::f64::consts::FRAC_PI_2);
        a.next_mag = 60.0;
        b.prior_mag = 60.0;
        let curve = segment_curve(&a, &b, false, false);
        // A right-angle turn is longer than the straight line between its ends.
        assert!(curve.total() > 141.4, "{}", curve.total());
        let mid = curve.sample_t(0.5);
        assert!(mid[0] > 20.0 && mid[1] > 20.0, "{mid:?} cut the corner");
    }

    #[test]
    fn a_segment_id_is_the_same_whichever_end_asks() {
        let a = GraphId::Point(2);
        let b = GraphId::Intersection(7);
        assert_eq!(RoadSegment::id(a, b), RoadSegment::id(b, a));
    }
}
