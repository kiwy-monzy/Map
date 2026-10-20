//! Road + bridge data model (moved from `mapmap-scene/src/scene.rs`).
//!
//! Field names serialize in camelCase so saved scenes stay readable next to
//! the TypeScript zod schema in `packages/aedifex-core/src/schema`, and stay
//! byte-compatible with scenes written before the move.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

/// Default copied from `packages/aedifex-core` (wall-footprint.ts).
pub const DEFAULT_ROAD_WIDTH: f64 = 7.0;

static ID_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn new_id(prefix: &str) -> String {
    let n = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    format!("{prefix}_{n:04}{t:08x}")
}

/// Direction of painted lane arrows — aedifex `RoadNode.arrowDirection`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ArrowDirection {
    Forward,
    Backward,
    #[default]
    Both,
}

/// Road surface material — drives the colour in both 2D and 3D.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RoadSurface {
    #[default]
    Asphalt,
    Concrete,
    Pavement,
    Gravel,
    Dirt,
    Mud,
    /// Set stone — a cobbled street. Rougher than pavement, holds markings
    /// badly, which is why it has none.
    Cobble,
    /// Brick paviours, the usual surface of a town footway.
    Brick,
    /// Loose sand — a beach track or a desert road.
    Sand,
}

impl RoadSurface {
    pub const ALL: [RoadSurface; 9] = [
        RoadSurface::Asphalt,
        RoadSurface::Concrete,
        RoadSurface::Pavement,
        RoadSurface::Cobble,
        RoadSurface::Brick,
        RoadSurface::Gravel,
        RoadSurface::Sand,
        RoadSurface::Dirt,
        RoadSurface::Mud,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            RoadSurface::Asphalt => "Asphalt",
            RoadSurface::Concrete => "Cement",
            RoadSurface::Pavement => "Pavement",
            RoadSurface::Gravel => "Gravel",
            RoadSurface::Dirt => "Dirt",
            RoadSurface::Mud => "Mud",
            RoadSurface::Cobble => "Cobble",
            RoadSurface::Brick => "Brick",
            RoadSurface::Sand => "Sand",
        }
    }

    /// Base surface colour, sRGB bytes (2D plan).
    pub fn color_rgb(&self) -> [u8; 3] {
        match self {
            RoadSurface::Asphalt => [58, 58, 62],
            RoadSurface::Concrete => [156, 156, 152],
            RoadSurface::Pavement => [148, 132, 118],
            RoadSurface::Gravel => [132, 126, 112],
            RoadSurface::Dirt => [146, 112, 78],
            RoadSurface::Mud => [92, 72, 52],
            RoadSurface::Cobble => [118, 114, 110],
            RoadSurface::Brick => [156, 96, 74],
            RoadSurface::Sand => [206, 186, 140],
        }
    }

    /// Whether painted lane markings make sense on this surface.
    pub fn has_markings(&self) -> bool {
        matches!(self, RoadSurface::Asphalt | RoadSurface::Concrete)
    }

    /// Base surface colour, linear RGBA (3D).
    pub fn color_linear(&self) -> [f32; 4] {
        let c = self.color_rgb();
        let l = |v: u8| (v as f32 / 255.0).powf(2.2);
        [l(c[0]), l(c[1]), l(c[2]), 1.0]
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BridgeType {
    #[default]
    Extradosed,
    CableStayed,
    Arch,
    Viaduct,
}

impl BridgeType {
    pub const ALL: [BridgeType; 4] = [
        BridgeType::Extradosed,
        BridgeType::CableStayed,
        BridgeType::Arch,
        BridgeType::Viaduct,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            BridgeType::Extradosed => "Extradosed",
            BridgeType::CableStayed => "Cable-stayed",
            BridgeType::Arch => "Arch",
            BridgeType::Viaduct => "Viaduct",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PylonStyle {
    #[default]
    AFrame,
    SingleMast,
    Portal,
}

impl PylonStyle {
    pub const ALL: [PylonStyle; 3] = [
        PylonStyle::AFrame,
        PylonStyle::SingleMast,
        PylonStyle::Portal,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            PylonStyle::AFrame => "A-frame",
            PylonStyle::SingleMast => "Single mast",
            PylonStyle::Portal => "Portal",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CableLayout {
    #[default]
    Fan,
    Harp,
}

impl CableLayout {
    pub const ALL: [CableLayout; 2] = [CableLayout::Fan, CableLayout::Harp];

    pub fn label(&self) -> &'static str {
        match self {
            CableLayout::Fan => "Fan",
            CableLayout::Harp => "Harp",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PierStyle {
    SingleColumn,
    #[default]
    PairedMarinePiles,
}

impl PierStyle {
    pub const ALL: [PierStyle; 2] = [PierStyle::SingleColumn, PierStyle::PairedMarinePiles];

    pub fn label(&self) -> &'static str {
        match self {
            PierStyle::SingleColumn => "Single column",
            PierStyle::PairedMarinePiles => "Paired marine piles",
        }
    }
}

/// What a way carries.
///
/// A railway is **a road whose lanes are rails**, which is how Egregoria models
/// it — one flag on the lane pattern (`LanePatternBuilder::rail`,
/// `LaneKind::Rail`) rather than a second object type. Everything that already
/// works for roads then works for track by construction: the surveyed
/// alignment, the grade limit, viaducts over gullies, bridges, junctions, the
/// earthworks. A parallel `Railway` type would be a second list to keep in
/// step, a second set of junctions, and a second set of the same bugs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WayKind {
    #[default]
    Road,
    Railway,
}

impl WayKind {
    pub fn label(&self) -> &'static str {
        match self {
            WayKind::Road => "Road",
            WayKind::Railway => "Railway",
        }
    }

    /// Standard-gauge track centres, metres. 1,435 mm — the gauge of most of
    /// the world's network, and of Tanzania's SGR.
    pub const GAUGE: f64 = 1.435;
}

/// Elevated section of a road (aedifex `BridgeNode`, simplified): the deck
/// rises over approach ramps, runs flat at `height`, and descends again.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Bridge {
    pub id: String,
    /// Meters along the road center line where the bridge starts.
    pub start: f64,
    /// Meters along the road center line where the bridge ends.
    pub end: f64,
    /// Peak deck height (arch apex), meters — used when not flat.
    pub height: f64,
    /// Deck height at the start end, meters.
    #[serde(default)]
    pub deck_start: f64,
    /// Deck height at the finish end, meters.
    #[serde(default)]
    pub deck_end: f64,
    /// Flat/sloped deck (start→end) instead of an arch.
    #[serde(default)]
    pub flat: bool,
    /// Draw side railings.
    #[serde(default = "default_true")]
    pub railings: bool,
    #[serde(default)]
    pub bridge_type: BridgeType,
    #[serde(default)]
    pub pylon_style: PylonStyle,
    #[serde(default)]
    pub cable_layout: CableLayout,
    #[serde(default)]
    pub pier_style: PierStyle,
    #[serde(default = "default_pylon_count")]
    pub pylon_count: u32,
    #[serde(default = "default_pylon_height")]
    pub pylon_height: f64,
    #[serde(default = "default_cable_count")]
    pub cable_count_per_side: u32,
    #[serde(default = "default_deck_depth")]
    pub deck_depth: f64,
    #[serde(default = "default_pier_spacing")]
    pub pier_spacing: f64,
    #[serde(default = "default_barrier_height")]
    pub barrier_height: f64,
    #[serde(default)]
    pub lighting: bool,
    /// Approach-ramp length at each end, metres. `0` means derive one.
    ///
    /// **A bridge without this is a step.** The deck sits `deck_start` above the
    /// abutment, and the road either side sits on the terrain, so the two meet
    /// at a vertical wall the height of the deck — which is what a 14 m bridge
    /// looked like: a slab with a cliff at each end. The carriageway has to
    /// climb to the deck before the span begins, and that climb has a length.
    #[serde(default)]
    pub ramp: f64,
}

impl Bridge {
    pub fn new(start: f64, end: f64) -> Self {
        let span = (end - start).max(0.0);
        Self {
            id: new_id("bridge"),
            start,
            end,
            height: 7.0,
            deck_start: 7.0,
            deck_end: 7.0,
            flat: true,
            railings: true,
            bridge_type: BridgeType::Extradosed,
            pylon_style: PylonStyle::AFrame,
            cable_layout: CableLayout::Fan,
            pier_style: PierStyle::PairedMarinePiles,
            // Both derived from the span rather than fixed. A constant 3 pylons
            // and a constant 10 m pier spacing means a 700 m crossing gets
            // seventy piers — the forest of toothpicks a long bridge used to
            // grow — and a 40 m one gets four crammed into its own width.
            pylon_count: pylons_for_span(span),
            pylon_height: default_pylon_height(),
            cable_count_per_side: default_cable_count(),
            deck_depth: default_deck_depth(),
            pier_spacing: pier_spacing_for_span(span),
            barrier_height: default_barrier_height(),
            lighting: true,
            ramp: 0.0,
        }
    }

    pub fn span(&self) -> f64 {
        (self.end - self.start).max(0.0)
    }

    /// Length of the approach ramp at each end, metres.
    ///
    /// Explicit when set; otherwise the climb needed to reach the deck at 6%,
    /// which is a normal highway approach grade. Bounded so a 60 m deck does
    /// not generate a kilometre of ramp on a 200 m road.
    pub fn approach(&self) -> f64 {
        if self.ramp > 0.0 {
            return self.ramp;
        }
        let lift = self.deck_start.max(self.deck_end).max(0.0);
        (lift / 0.06).clamp(15.0, 400.0)
    }

    /// Station range the bridge occupies **including** both approach ramps.
    pub fn extent(&self) -> (f64, f64) {
        let r = self.approach();
        (self.start - r, self.end + r)
    }

    /// How far the carriageway is lifted above the surrounding alignment at `t`,
    /// ramps included. `0` outside [`Self::extent`].
    ///
    /// Distinct from [`Self::height_at`], which is the deck alone: the deck is
    /// what gets a fascia, railings and piers, while the ramp is ordinary road
    /// on an embankment. Both need the same lift curve or they part company at
    /// the joint.
    pub fn lift_at(&self, t: f64) -> f64 {
        let span = self.span();
        if span < 1e-6 {
            return 0.0;
        }
        if t >= self.start && t <= self.end {
            return self.height_at(t);
        }
        let r = self.approach();
        if r < 1e-6 {
            return 0.0;
        }
        if t < self.start && t >= self.start - r {
            let u = (t - (self.start - r)) / r;
            return self.deck_start * smoothstep(u);
        }
        if t > self.end && t <= self.end + r {
            let u = ((self.end + r) - t) / r;
            return self.deck_end * smoothstep(u);
        }
        0.0
    }

    /// Deck height at `t` meters along the road (0 outside the bridge).
    /// Linearly blends `deck_start`→`deck_end`; adds an arch to `height` unless
    /// `flat`.
    pub fn height_at(&self, t: f64) -> f64 {
        let span = self.span();
        if span < 1e-6 || t < self.start || t > self.end {
            return 0.0;
        }
        let frac = ((t - self.start) / span).clamp(0.0, 1.0);
        let base = self.deck_start + (self.deck_end - self.deck_start) * frac;
        if self.flat {
            base
        } else {
            let peak = (self.height - self.deck_start.max(self.deck_end)).max(0.0);
            base + peak * (frac * std::f64::consts::PI).sin()
        }
    }
}

/// Smooth 0→1 with zero slope at both ends — the ramp is a road, and a road
/// does not change grade instantaneously at the toe or the abutment.
fn smoothstep(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

/// One pier every ~60 m, which is a normal span for a concrete girder viaduct,
/// and never more than twenty on one bridge.
pub fn pier_spacing_for_span(span: f64) -> f64 {
    if span <= 0.0 {
        return default_pier_spacing();
    }
    (span / 8.0).clamp(25.0, 120.0).max(span / 20.0)
}

/// Pylons only make sense on a long span, and they are the *feature* of the
/// bridge — three of them on an 80 m crossing reads as scaffolding.
pub fn pylons_for_span(span: f64) -> u32 {
    ((span / 260.0).round() as u32).clamp(1, 5)
}

pub fn default_pylon_count() -> u32 {
    3
}

pub fn default_pylon_height() -> f64 {
    24.0
}

pub fn default_cable_count() -> u32 {
    8
}

pub fn default_deck_depth() -> f64 {
    0.8
}

pub fn default_pier_spacing() -> f64 {
    10.0
}

pub fn default_barrier_height() -> f64 {
    1.1
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Road {
    pub id: String,
    /// Center-line points in level coordinates (meters).
    pub points: Vec<[f64; 2]>,
    pub width: f64,
    /// Aedifex `laneCount` (default 2).
    #[serde(default = "default_lane_count")]
    pub lane_count: u32,
    /// Aedifex `showArrows`.
    #[serde(default = "default_true")]
    pub show_arrows: bool,
    /// Aedifex `arrowDirection`.
    #[serde(default)]
    pub arrow_direction: ArrowDirection,
    /// Aedifex `edgeLines` — solid white kerb lines.
    #[serde(default = "default_true")]
    pub edge_lines: bool,
    /// Surface material (asphalt / cement / pavement / gravel / dirt / mud).
    #[serde(default)]
    pub surface: RoadSurface,
    /// Base elevation of the whole road above the level floor, meters.
    #[serde(default)]
    pub elevation: f64,
    /// Road or railway. See [`WayKind`].
    #[serde(default)]
    pub kind: WayKind,
    /// Width of the **central reservation**, metres — the strip of land between
    /// the two carriageways. `0` is a single undivided carriageway.
    ///
    /// This is land, not paint: it is taken out of [`Self::width`], kerbed and
    /// planted, and the lanes are laid either side of it. A dual carriageway
    /// drawn as one slab with a line down the middle is a different road, and
    /// looks like one — the median is what makes the two directions read as
    /// separated rather than merely marked.
    #[serde(default)]
    pub median: f64,
    /// Terrain height at each entry in [`Self::points`], metres.
    ///
    /// **The surveyed alignment.** A road on a DEM is not a drape: it is a line
    /// through points whose heights were fixed when they were set, and the
    /// ground between them is what gets cut or filled to meet it. Storing the
    /// node heights is what makes that possible — and what makes two roads
    /// ending at one junction agree on its level even where the DEM under them
    /// does not.
    ///
    /// Empty means "not surveyed": the builders fall back to sampling the
    /// terrain, which is what every road drawn before this existed did.
    /// Otherwise it is parallel to `points`; a length mismatch is treated as
    /// empty rather than silently misaligning heights against positions.
    #[serde(default)]
    pub node_z: Vec<f64>,
    /// Bridges elevated over sections of this road.
    #[serde(default)]
    pub bridges: Vec<Bridge>,
}

fn default_lane_count() -> u32 {
    2
}

fn default_true() -> bool {
    true
}

impl Road {
    pub fn new() -> Self {
        Self {
            id: new_id("road"),
            points: Vec::new(),
            width: DEFAULT_ROAD_WIDTH,
            lane_count: default_lane_count(),
            show_arrows: true,
            arrow_direction: ArrowDirection::Both,
            edge_lines: true,
            surface: RoadSurface::Asphalt,
            elevation: 0.0,
            kind: WayKind::Road,
            median: 0.0,
            node_z: Vec::new(),
            bridges: Vec::new(),
        }
    }

    /// A road along `points`, `width` metres wide (the engine-demo constructor).
    pub fn with_points(points: Vec<[f64; 2]>, width: f64) -> Self {
        let mut road = Self::new();
        road.points = points;
        road.width = width;
        road
    }

    /// The median, clamped to something the road can actually give up: it
    /// never eats more than 70% of the width, or there is no carriageway left
    /// and the road is a hedge.
    pub fn median_width(&self) -> f64 {
        // Track has no central reservation: two tracks side by side are two
        // tracks, not a dual carriageway with a planted strip between them.
        if self.kind == WayKind::Railway {
            return 0.0;
        }
        self.median.clamp(0.0, self.width * 0.7)
    }

    /// Whether this way is drawn as track.
    pub fn is_rail(&self) -> bool {
        self.kind == WayKind::Railway
    }

    /// Lateral offset of each track centre, metres. One per "lane".
    pub fn track_centres(&self) -> Vec<f64> {
        let n = self.lane_count.max(1);
        let w = self.width / n as f64;
        (0..n)
            .map(|k| -self.width * 0.5 + (k as f64 + 0.5) * w)
            .collect()
    }

    /// Total paved width — everything that is not median.
    pub fn paved_width(&self) -> f64 {
        (self.width - self.median_width()).max(0.5)
    }

    /// Half-open lateral span of each carriageway, `(inner, outer)` offsets
    /// from the centre line, for the left (+) and right (−) sides.
    ///
    /// Undivided roads return one span covering the whole width, so callers do
    /// not need two code paths — a road with no median is a road with one
    /// carriageway, which is the same statement.
    pub fn carriageways(&self) -> Vec<(f64, f64)> {
        let half = self.width * 0.5;
        let m = self.median_width();
        if m <= 0.0 {
            return vec![(-half, half)];
        }
        vec![(m * 0.5, half), (-half, -m * 0.5)]
    }

    pub fn lane_width(&self) -> f64 {
        self.paved_width() / self.lane_count.max(1) as f64
    }

    /// Lateral offsets of lane separator lines across the road
    /// (`+` = left of travel direction). `is_center` marks the yellow
    /// center line dividing opposing traffic.
    pub fn separator_offsets(&self) -> Vec<(f64, bool)> {
        let lanes = self.lane_count.max(1);
        let lane_w = self.lane_width();
        let both = self.arrow_direction == ArrowDirection::Both;
        if self.median_width() > 0.0 {
            // Separators inside each carriageway only. **No centre line**: the
            // two directions are separated by land, and painting a yellow line
            // down the middle of a planted median is the sort of detail that
            // makes a render look like it was drawn by someone who had not
            // seen a road.
            let mut out = Vec::new();
            for (inner, outer) in self.carriageways() {
                let (lo, hi) = (inner.min(outer), inner.max(outer));
                let n = (lanes as f64 / 2.0).round().max(1.0) as u32;
                let w = (hi - lo) / n as f64;
                for k in 1..n {
                    out.push((lo + k as f64 * w, false));
                }
            }
            return out;
        }
        (1..lanes)
            .map(|k| {
                let off = -self.width / 2.0 + k as f64 * lane_w;
                let is_center = both && 2 * k == lanes;
                (off, is_center)
            })
            .collect()
    }

    /// Center offset and travel direction (`true` = forward, along the drawn
    /// polyline) of each lane. Right-hand traffic: with `Both`, the lanes on
    /// the right of the drawn direction run forward.
    pub fn lane_centers(&self) -> Vec<(f64, bool)> {
        let lanes = self.lane_count.max(1);
        let lane_w = self.lane_width();
        if self.median_width() > 0.0 {
            // One direction per carriageway — that is what a dual carriageway
            // *is*, and it makes the arrows point the way traffic goes rather
            // than the way a lane index happened to fall.
            let mut out = Vec::new();
            for (i, (inner, outer)) in self.carriageways().into_iter().enumerate() {
                let (lo, hi) = (inner.min(outer), inner.max(outer));
                let n = (lanes as f64 / 2.0).round().max(1.0) as u32;
                let w = (hi - lo) / n as f64;
                let forward = match self.arrow_direction {
                    ArrowDirection::Forward => true,
                    ArrowDirection::Backward => false,
                    // Right-hand traffic: the right-hand carriageway (negative
                    // offsets, index 1) runs forward.
                    ArrowDirection::Both => i == 1,
                };
                for k in 0..n {
                    out.push((lo + (k as f64 + 0.5) * w, forward));
                }
            }
            return out;
        }
        (0..lanes)
            .map(|k| {
                let off = -self.width / 2.0 + (k as f64 + 0.5) * lane_w;
                let forward = match self.arrow_direction {
                    ArrowDirection::Forward => true,
                    ArrowDirection::Backward => false,
                    ArrowDirection::Both => k < lanes / 2,
                };
                (off, forward)
            })
            .collect()
    }

    /// The surveyed node heights, or `None` if this road has none (or has a
    /// count that does not match its points, which can only mean the two got
    /// out of step and is safer to ignore than to apply).
    pub fn node_heights(&self) -> Option<&[f64]> {
        (self.node_z.len() == self.points.len() && !self.points.is_empty())
            .then_some(self.node_z.as_slice())
    }

    /// Arc length to each node, metres — the station of every surveyed point.
    pub fn node_stations(&self) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.points.len());
        let mut acc = 0.0;
        for (i, p) in self.points.iter().enumerate() {
            if i > 0 {
                let q = self.points[i - 1];
                acc += ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt();
            }
            out.push(acc);
        }
        out
    }

    /// Surveyed height at `t` metres along the centre line, interpolated
    /// between nodes. `None` when the road was never surveyed.
    pub fn node_height_at(&self, t: f64) -> Option<f64> {
        let z = self.node_heights()?;
        let stations = self.node_stations();
        if z.len() < 2 {
            return z.first().copied();
        }
        if t <= 0.0 {
            return Some(z[0]);
        }
        for i in 1..stations.len() {
            if t <= stations[i] {
                let span = stations[i] - stations[i - 1];
                if span < 1e-6 {
                    return Some(z[i]);
                }
                let u = (t - stations[i - 1]) / span;
                return Some(z[i - 1] + (z[i] - z[i - 1]) * u);
            }
        }
        z.last().copied()
    }

    pub fn length(&self) -> f64 {
        crate::geom::length(&self.points)
    }

    /// Total bridge lift at `t` metres along the road, **ramps included**
    /// (0 clear of every bridge).
    pub fn bridge_lift(&self, t: f64) -> f64 {
        self.bridges.iter().map(|b| b.lift_at(t)).sum()
    }

    /// The bridge whose deck or ramp covers `t`, if any.
    pub fn bridge_at(&self, t: f64) -> Option<&Bridge> {
        self.bridges.iter().find(|b| {
            let (a, c) = b.extent();
            b.span() > 1.0 && t >= a && t <= c
        })
    }
}

impl Default for Road {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod median_tests {
    use super::*;

    /// **The land between the lanes.** A median is taken out of the width, so
    /// the two carriageways plus the median add back up to the road — adding it
    /// on top instead would silently widen every road that grew one.
    #[test]
    fn a_median_splits_the_road_into_two_carriageways() {
        let mut r = Road::with_points(vec![[0.0, 0.0], [100.0, 0.0]], 24.0);
        r.median = 4.0;
        let ways = r.carriageways();
        assert_eq!(ways.len(), 2);
        let total: f64 = ways.iter().map(|(a, b)| (b - a).abs()).sum();
        assert!((total + r.median_width() - r.width).abs() < 1e-9, "{ways:?}");
        // Neither carriageway crosses the centre line.
        for (a, b) in ways {
            assert!(a.abs() >= 2.0 - 1e-9 && b.abs() >= 2.0 - 1e-9, "({a}, {b}) crosses the median");
        }
        assert!((r.paved_width() - 20.0).abs() < 1e-9);
    }

    #[test]
    fn an_undivided_road_is_one_carriageway() {
        let r = Road::with_points(vec![[0.0, 0.0], [100.0, 0.0]], 12.0);
        assert_eq!(r.carriageways(), vec![(-6.0, 6.0)]);
        assert_eq!(r.paved_width(), 12.0);
    }

    /// No painted centre line on a divided road: the separation is ground.
    #[test]
    fn a_divided_road_has_no_centre_line() {
        let mut r = Road::with_points(vec![[0.0, 0.0], [100.0, 0.0]], 24.0);
        r.lane_count = 4;
        r.median = 4.0;
        assert!(r.separator_offsets().iter().all(|(_, is_centre)| !is_centre));
        // …and every separator it does have is inside a carriageway.
        for (off, _) in r.separator_offsets() {
            assert!(off.abs() > 2.0, "separator at {off} is on the median");
        }
    }

    /// One direction per carriageway — the thing that makes the arrows right.
    #[test]
    fn each_carriageway_runs_one_way() {
        let mut r = Road::with_points(vec![[0.0, 0.0], [100.0, 0.0]], 24.0);
        r.lane_count = 4;
        r.median = 4.0;
        let centres = r.lane_centers();
        assert_eq!(centres.len(), 4);
        for (off, forward) in centres {
            // Right-hand traffic: the negative-offset side runs forward.
            assert_eq!(forward, off < 0.0, "lane at {off} runs the wrong way");
        }
    }

    /// A median cannot eat the road it divides.
    #[test]
    fn an_absurd_median_is_clamped() {
        let mut r = Road::with_points(vec![[0.0, 0.0], [100.0, 0.0]], 10.0);
        r.median = 900.0;
        assert!(r.median_width() <= 7.0);
        assert!(r.paved_width() >= 3.0);
    }

    #[test]
    fn a_scene_saved_before_medians_still_loads() {
        let json = r#"{"id":"r1","points":[[0.0,0.0],[10.0,0.0]],"width":7.0}"#;
        let r: Road = serde_json::from_str(json).expect("deserialize");
        assert_eq!(r.median, 0.0);
        assert_eq!(r.carriageways().len(), 1);
    }
}

#[cfg(test)]
mod bridge_tests {
    use super::*;

    /// **The step at each end is the bug this exists to remove.** A 14 m deck
    /// with no ramp meets the ground at a 14 m wall; with one, the lift is zero
    /// at the toe, the full deck at the abutment, and continuous in between.
    #[test]
    fn the_deck_is_reached_by_a_ramp_not_a_cliff() {
        let mut b = Bridge::new(200.0, 500.0);
        b.deck_start = 14.0;
        b.deck_end = 14.0;
        let r = b.approach();
        assert!(r > 0.0);

        assert_eq!(b.lift_at(200.0 - r - 1.0), 0.0, "lift before the toe");
        assert!(b.lift_at(200.0 - r).abs() < 1e-9, "zero at the toe");
        assert!((b.lift_at(200.0) - 14.0).abs() < 1e-9, "full deck at the abutment");
        assert!((b.lift_at(500.0) - 14.0).abs() < 1e-9);
        assert!(b.lift_at(500.0 + r).abs() < 1e-9, "back down at the far toe");
        assert_eq!(b.lift_at(500.0 + r + 1.0), 0.0);

        // Monotonic up the ramp, and no single station jumps more than a road
        // could climb: 6% over the sampled metre, with slack for the smoothstep
        // peaking at 1.5x the mean.
        let mut prev = 0.0;
        let mut t = 200.0 - r;
        while t <= 200.0 {
            let h = b.lift_at(t);
            assert!(h >= prev - 1e-9, "ramp dipped at {t}");
            assert!(h - prev < 0.12, "ramp climbed {:.3} m in one metre", h - prev);
            prev = h;
            t += 1.0;
        }
    }

    #[test]
    fn an_explicit_ramp_overrides_the_derived_one() {
        let mut b = Bridge::new(0.0, 100.0);
        b.deck_start = 10.0;
        b.deck_end = 10.0;
        assert!((b.approach() - 10.0 / 0.06).abs() < 1e-9);
        b.ramp = 40.0;
        assert_eq!(b.approach(), 40.0);
        assert_eq!(b.extent(), (-40.0, 140.0));
    }

    /// A 700 m crossing used to get 70 piers, because the spacing was a
    /// constant 10 m regardless of span.
    #[test]
    fn piers_and_pylons_scale_with_the_span() {
        let long = Bridge::new(0.0, 700.0);
        let piers = (700.0 / long.pier_spacing).floor() as u32;
        assert!((4..=20).contains(&piers), "{piers} piers on a 700 m bridge");
        assert!(long.pylon_count >= 2);

        let short = Bridge::new(0.0, 40.0);
        let piers = (40.0 / short.pier_spacing).floor() as u32;
        assert!(piers <= 2, "{piers} piers on a 40 m bridge");
        assert_eq!(short.pylon_count, 1);
    }

    /// Old scenes have no `ramp` field and no reason to grow a wrong one.
    #[test]
    fn a_scene_saved_before_ramps_still_loads() {
        let json = r#"{"id":"b1","start":10.0,"end":90.0,"height":8.0}"#;
        let b: Bridge = serde_json::from_str(json).expect("deserialize");
        assert_eq!(b.ramp, 0.0);
        assert!(b.approach() >= 15.0);
    }
}

#[cfg(test)]
mod node_z_tests {
    use super::*;

    #[test]
    fn a_road_with_no_survey_reports_none() {
        let r = Road::with_points(vec![[0.0, 0.0], [100.0, 0.0]], 7.0);
        assert!(r.node_heights().is_none());
        assert!(r.node_height_at(50.0).is_none());
    }

    #[test]
    fn a_mismatched_survey_is_ignored_rather_than_misapplied() {
        // Three points, two heights: applying them would put node 2's height on
        // node 1 and silently shift the whole alignment.
        let mut r = Road::with_points(vec![[0.0, 0.0], [100.0, 0.0], [200.0, 0.0]], 7.0);
        r.node_z = vec![10.0, 20.0];
        assert!(r.node_heights().is_none());
    }

    #[test]
    fn heights_interpolate_between_nodes_by_arc_length() {
        let mut r = Road::with_points(vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]], 7.0);
        r.node_z = vec![0.0, 50.0, 30.0];
        assert_eq!(r.node_stations(), vec![0.0, 100.0, 200.0]);
        assert!((r.node_height_at(50.0).unwrap() - 25.0).abs() < 1e-9);
        assert!((r.node_height_at(150.0).unwrap() - 40.0).abs() < 1e-9);
        // Off both ends clamps to the end nodes.
        assert_eq!(r.node_height_at(-10.0), Some(0.0));
        assert_eq!(r.node_height_at(9_999.0), Some(30.0));
    }
}
