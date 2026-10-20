//! The aedifex building model, in Rust: site → building → level → walls.
//!
//! A direct mirror of `packages/aedifex-core/src/schema/nodes/*.ts` — the same
//! field names, serialising in camelCase, so a scene written by either side
//! reads on the other. `WallNode`, `SlabNode`, `LevelNode`, `BuildingNode`,
//! `DoorNode`/`WindowNode` (as [`Opening`]) and `ItemNode`.
//!
//! # Why it lives here and not in the scene builder
//!
//! It was written in `mapmap-scene/src/scene.rs`, which is a **binary** — so
//! the engine demo and WHYLIA, which draw the same walls through the same
//! renderer, could not reach a line of it. That is the exact situation
//! [`crate::model`] was created to end for roads and bridges, and the same
//! answer applies: the data model is shared, each shell brings its own UI.
//!
//! The XML reader/writer stays in the scene builder. It needs an XML parser,
//! this crate deliberately has no dependency but `serde`, and the format is a
//! builder-app concern — JSON is what crosses between apps.
//!
//! # Coordinates
//!
//! Level coordinates are metres, `[x_east, y_north]`, relative to the
//! building's own origin. A building placed on a map carries a
//! [`GeoReference`] and a position; walls know nothing about the DEM. That
//! separation is what lets the same building sit on a flat plan and on terrain.

use serde::{Deserialize, Serialize};

use crate::model::new_id;

/// Defaults copied from `packages/aedifex-core` (wall-footprint.ts).
pub const DEFAULT_SLAB_THICKNESS: f64 = 0.2;
pub const DEFAULT_WALL_THICKNESS: f64 = 0.1;
pub const DEFAULT_WALL_HEIGHT: f64 = 2.5;

/// Default site origin (Dar es Salaam), same as `aedifex-core/src/lib/geo.ts`.
pub const DEFAULT_ORIGIN_LAT: f64 = -6.7924;
pub const DEFAULT_ORIGIN_LNG: f64 = 39.2083;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GeoReference {
    pub lat: f64,
    pub lng: f64,
    #[serde(default = "default_crs")]
    pub crs: String,
}

fn default_crs() -> String {
    "EPSG:4326".to_owned()
}

impl Default for GeoReference {
    fn default() -> Self {
        Self {
            lat: DEFAULT_ORIGIN_LAT,
            lng: DEFAULT_ORIGIN_LNG,
            crs: default_crs(),
        }
    }
}

/// Door / window cut into a wall — the aedifex `DoorNode`/`WindowNode`
/// placed in wall-local coordinates, reduced to what the viewers need.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OpeningKind {
    Door,
    Window,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Opening {
    pub id: String,
    pub kind: OpeningKind,
    pub catalog_id: String,
    pub name: String,
    /// Center of the opening along the wall, meters from `wall.start`.
    pub offset: f64,
    pub width: f64,
    pub height: f64,
    /// Height of the bottom edge above the floor (0 for doors).
    #[serde(default)]
    pub sill: f64,
    /// Door swing: hinges on the right side (looking start → end).
    #[serde(default)]
    pub hinge_right: bool,
}

impl Opening {
    /// Aedifex defaults: door 0.9 × 2.1 m, window 1.5 × 1.5 m at 0.9 m sill —
    /// overridden by the catalog item's dimensions when it provides them.
    pub fn new(
        kind: OpeningKind,
        catalog_id: &str,
        name: &str,
        offset: f64,
        dims: [f64; 3],
    ) -> Self {
        let (width, height, sill) = match kind {
            OpeningKind::Door => (
                if dims[0] > 0.01 { dims[0] } else { 0.9 },
                if dims[1] > 0.01 { dims[1] } else { 2.1 },
                0.0,
            ),
            OpeningKind::Window => (
                if dims[0] > 0.01 { dims[0] } else { 1.5 },
                if dims[1] > 0.01 { dims[1] } else { 1.5 },
                0.9,
            ),
        };
        Self {
            id: new_id(match kind {
                OpeningKind::Door => "door",
                OpeningKind::Window => "window",
            }),
            kind,
            catalog_id: catalog_id.to_owned(),
            name: name.to_owned(),
            offset,
            width,
            height,
            sill,
            hinge_right: false,
        }
    }
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Slab {
    pub id: String,
    pub kind: SlabKind,
    /// Outline in level coordinates (metres), same space as `Wall::start`.
    ///
    /// Stored as an explicit polygon rather than derived from the walls: a
    /// level's walls do not always close a single loop (open plans, courtyards,
    /// a balcony slab that overhangs), so inferring the outline would be right
    /// only for the simplest case and silently wrong for the rest.
    pub outline: Vec<[f64; 2]>,
    /// Height of the slab's top face above this level's floor, metres. A floor
    /// slab sits at 0; a ceiling at the wall height.
    pub elevation: f64,
    pub thickness: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SlabKind {
    Floor,
    Ceiling,
}

impl Slab {
    /// A ceiling over `outline` at `height`.
    pub fn ceiling(outline: Vec<[f64; 2]>, height: f64) -> Self {
        Self {
            id: new_id("slab"),
            kind: SlabKind::Ceiling,
            outline,
            elevation: height,
            thickness: DEFAULT_SLAB_THICKNESS,
        }
    }

    /// A floor slab at the level's base.
    pub fn floor(outline: Vec<[f64; 2]>) -> Self {
        Self {
            id: new_id("slab"),
            kind: SlabKind::Floor,
            outline,
            elevation: 0.0,
            thickness: DEFAULT_SLAB_THICKNESS,
        }
    }

    /// Plan area in m², by the shoelace formula. Sign-independent, so winding
    /// order does not matter.
    pub fn area(&self) -> f64 {
        if self.outline.len() < 3 {
            return 0.0;
        }
        let mut acc = 0.0;
        for i in 0..self.outline.len() {
            let a = self.outline[i];
            let b = self.outline[(i + 1) % self.outline.len()];
            acc += a[0] * b[1] - b[0] * a[1];
        }
        (acc * 0.5).abs()
    }
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Wall {
    pub id: String,
    /// Start point `[x, y]` in level coordinates (meters).
    pub start: [f64; 2],
    /// End point `[x, y]` in level coordinates (meters).
    pub end: [f64; 2],
    pub thickness: f64,
    pub height: f64,
    /// Doors and windows cut into this wall (aedifex `WallNode.children`).
    #[serde(default)]
    pub openings: Vec<Opening>,
}

impl Wall {
    pub fn new(start: [f64; 2], end: [f64; 2]) -> Self {
        Self {
            id: new_id("wall"),
            start,
            end,
            thickness: DEFAULT_WALL_THICKNESS,
            height: DEFAULT_WALL_HEIGHT,
            openings: Vec::new(),
        }
    }

    pub fn length(&self) -> f64 {
        let dx = self.end[0] - self.start[0];
        let dy = self.end[1] - self.start[1];
        (dx * dx + dy * dy).sqrt()
    }

    /// Unit direction start → end (zero-length walls return +x).
    pub fn dir(&self) -> [f64; 2] {
        let len = self.length();
        if len < 1e-9 {
            return [1.0, 0.0];
        }
        [
            (self.end[0] - self.start[0]) / len,
            (self.end[1] - self.start[1]) / len,
        ]
    }

    /// Point at `t` meters along the wall from `start`.
    pub fn point_at(&self, t: f64) -> [f64; 2] {
        let d = self.dir();
        [self.start[0] + d[0] * t, self.start[1] + d[1] * t]
    }

    /// Projects `p` onto the wall axis: returns `(t_meters, distance)`.
    pub fn project(&self, p: [f64; 2]) -> (f64, f64) {
        let len = self.length();
        let d = self.dir();
        let ap = [p[0] - self.start[0], p[1] - self.start[1]];
        let t = (ap[0] * d[0] + ap[1] * d[1]).clamp(0.0, len);
        let closest = self.point_at(t);
        let dist = ((p[0] - closest[0]).powi(2) + (p[1] - closest[1]).powi(2)).sqrt();
        (t, dist)
    }
}


#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlacedItem {
    pub id: String,
    /// Catalog id (same ids as `catalog-items.tsx`).
    pub catalog_id: String,
    pub name: String,
    /// Position `[x, y]` in level coordinates (meters).
    pub position: [f64; 2],
    /// Rotation around the up axis, degrees.
    pub rotation_deg: f64,
    /// Footprint dimensions `[w, h, d]` in meters, from the catalog entry.
    pub dimensions: [f64; 3],
    /// Catalog category, used for 2D/3D coloring.
    #[serde(default)]
    pub category: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Level {
    pub id: String,
    pub name: String,
    /// Level number (0 = ground), same as `LevelNode.level`.
    pub level: i32,
    /// Horizontal slabs: the floor under this level and the ceiling over it.
    ///
    /// The model had walls, doors and windows but nothing horizontal, so a
    /// level was an open box — from above you saw straight in, and a renderer
    /// had no surface to light a room with.
    #[serde(default)]
    pub slabs: Vec<Slab>,
    #[serde(default)]
    pub walls: Vec<Wall>,
    #[serde(default)]
    pub items: Vec<PlacedItem>,
    #[serde(default)]
    pub roads: Vec<crate::model::Road>,
}

impl Level {
    pub fn new(level: i32) -> Self {
        Self {
            id: new_id("level"),
            name: if level == 0 {
                "Ground floor".to_owned()
            } else {
                format!("Level {level}")
            },
            level,
            slabs: Vec::new(),
            walls: Vec::new(),
            items: Vec::new(),
            roads: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Building {
    pub id: String,
    pub name: String,
    pub levels: Vec<Level>,
}

impl Default for Building {
    fn default() -> Self {
        Self {
            id: new_id("building"),
            name: "Building".to_owned(),
            levels: vec![Level::new(0)],
        }
    }
}

/// **Finding the rooms the walls have closed.**
///
/// A level's walls are drawn one at a time, and a building is what they enclose
/// once they meet — so a slab cannot be a thing the user places, it is a thing
/// that becomes true. This walks the walls as a graph and returns every closed
/// loop, so the floor and ceiling appear the moment a room is shut and go again
/// when a wall is deleted.
///
/// Corners are matched within [`loops::JOIN_EPS`]: walls are drawn by clicking,
/// so two that meet are within a few centimetres rather than exactly equal, and
/// demanding equality is the difference between a building that closes and one
/// that never does.
pub mod loops {
    use super::{Level, Slab, Wall};

    /// Two wall ends this close are the same corner, in metres.
    pub const JOIN_EPS: f64 = 0.35;

    fn near(a: [f64; 2], b: [f64; 2]) -> bool {
        (a[0] - b[0]).hypot(a[1] - b[1]) <= JOIN_EPS
    }

    /// Signed area — positive is counter-clockwise. Used to drop degenerate
    /// loops, which a slab cannot be built from.
    pub fn area(poly: &[[f64; 2]]) -> f64 {
        let n = poly.len();
        if n < 3 {
            return 0.0;
        }
        let mut a = 0.0;
        for i in 0..n {
            let (p, q) = (poly[i], poly[(i + 1) % n]);
            a += p[0] * q[1] - q[0] * p[1];
        }
        a * 0.5
    }

    /// Every closed loop the walls form, as outlines in level coordinates.
    ///
    /// Greedy rather than exhaustive: from each unused wall, follow whichever
    /// unused wall continues from the current end until the walk returns to
    /// where it started. That finds the loops a person draws — rooms, and a
    /// building's outline — without enumerating every cycle in the graph, which
    /// for a large plan is a great many and mostly not rooms.
    pub fn find(walls: &[Wall]) -> Vec<Vec<[f64; 2]>> {
        let mut used = vec![false; walls.len()];
        let mut out = Vec::new();

        for seed in 0..walls.len() {
            if used[seed] {
                continue;
            }
            let start = walls[seed].start;
            let mut poly = vec![start];
            let mut at = walls[seed].end;
            let mut chain = vec![seed];
            used[seed] = true;

            // Bounded by the wall count: a loop cannot be longer than the walls
            // it is made of, and without the bound a malformed plan spins.
            for _ in 0..walls.len() {
                if near(at, start) && poly.len() >= 3 {
                    break;
                }
                poly.push(at);
                let next = (0..walls.len())
                    .find(|&k| !used[k] && (near(walls[k].start, at) || near(walls[k].end, at)));
                let Some(k) = next else { break };
                used[k] = true;
                chain.push(k);
                at = if near(walls[k].start, at) {
                    walls[k].end
                } else {
                    walls[k].start
                };
            }

            if near(at, start) && poly.len() >= 3 && area(&poly).abs() > 0.5 {
                out.push(poly);
            } else {
                // Not a loop: give its walls back so they can join another.
                for k in chain {
                    used[k] = false;
                }
                used[seed] = true;
            }
        }
        out
    }

    /// Give a level the floor and ceiling its closed walls imply.
    ///
    /// **Replaces the derived slabs, keeps the placed ones.** A slab the user
    /// made by hand is theirs; the ones a loop implies are ours to recompute,
    /// and recomputing on every wall edit is what makes a room close the moment
    /// its last wall lands.
    ///
    /// Returns how many loops were found.
    pub fn close(level: &mut Level) -> usize {
        let found = find(&level.walls);
        // Anything previously derived goes; a slab whose outline matches no loop
        // is either hand-placed or stale, and stale is the common case.
        level.slabs.retain(|s| !s.id.starts_with("slab_auto"));
        let height = level
            .walls
            .iter()
            .map(|w| w.height)
            .fold(0.0f64, f64::max)
            .max(0.1);
        for poly in &found {
            let mut floor = Slab::floor(poly.clone());
            floor.id = format!("slab_auto_f_{}", floor.id);
            let mut ceil = Slab::ceiling(poly.clone(), height);
            ceil.id = format!("slab_auto_c_{}", ceil.id);
            level.slabs.push(floor);
            level.slabs.push(ceil);
        }
        found.len()
    }
}

#[cfg(test)]
mod loop_tests {
    use super::*;

    fn square(size: f64) -> Vec<Wall> {
        let p = [[0.0, 0.0], [size, 0.0], [size, size], [0.0, size]];
        (0..4).map(|i| Wall::new(p[i], p[(i + 1) % 4])).collect()
    }

    /// **Four walls that meet are a room**, and a room has a floor and a
    /// ceiling. Until this existed a building was four vertical planes with the
    /// terrain visible between them.
    #[test]
    fn four_walls_that_meet_close_into_a_room() {
        let found = loops::find(&square(6.0));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].len(), 4);
        assert!((loops::area(&found[0]).abs() - 36.0).abs() < 1e-6);
    }

    /// Corners are matched with a tolerance: walls are drawn by clicking, and
    /// demanding exact equality is the difference between a building that
    /// closes and one that never does.
    #[test]
    fn corners_within_a_hands_width_still_join() {
        let mut walls = square(6.0);
        walls[1].start = [6.0 + 0.2, 0.1];
        walls[2].start = [6.1, 6.0];
        assert_eq!(loops::find(&walls).len(), 1);
    }

    /// …but a gap you could walk through is a gap.
    #[test]
    fn a_wall_left_open_does_not_close() {
        let mut walls = square(6.0);
        walls.pop();
        assert!(loops::find(&walls).is_empty());
    }

    #[test]
    fn closing_a_level_gives_it_a_floor_and_a_ceiling() {
        let mut level = Level::new(0);
        level.walls = square(5.0);
        assert_eq!(loops::close(&mut level), 1);
        assert_eq!(level.slabs.len(), 2);
        assert!(level.slabs.iter().any(|s| s.kind == SlabKind::Floor));
        let ceil = level
            .slabs
            .iter()
            .find(|s| s.kind == SlabKind::Ceiling)
            .expect("a ceiling");
        assert!(ceil.elevation > 1.0, "the ceiling is on the floor");
    }

    /// Recomputing replaces the derived slabs rather than stacking them — the
    /// alternative is a room that gains a floor every time a wall is nudged.
    #[test]
    fn closing_twice_does_not_stack_slabs() {
        let mut level = Level::new(0);
        level.walls = square(5.0);
        loops::close(&mut level);
        loops::close(&mut level);
        assert_eq!(level.slabs.len(), 2);
    }

    /// A hand-placed slab is the user's and survives.
    #[test]
    fn a_hand_placed_slab_is_not_recomputed_away() {
        let mut level = Level::new(0);
        level.walls = square(5.0);
        level
            .slabs
            .push(Slab::floor(vec![[20.0, 20.0], [24.0, 20.0], [24.0, 24.0]]));
        loops::close(&mut level);
        assert_eq!(level.slabs.len(), 3);
        assert!(level.slabs.iter().any(|s| s.outline[0] == [20.0, 20.0]));
    }

    /// Two rooms sharing nothing are two loops.
    #[test]
    fn two_separate_rooms_are_two_loops() {
        let mut walls = square(4.0);
        for w in square(4.0) {
            let shift = |p: [f64; 2]| [p[0] + 20.0, p[1]];
            walls.push(Wall::new(shift(w.start), shift(w.end)));
        }
        assert_eq!(loops::find(&walls).len(), 2);
    }
}
