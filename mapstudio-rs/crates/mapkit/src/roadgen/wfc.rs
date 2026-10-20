//! Wave function collapse over a road tile set, and the network it becomes.
//!
//! Replaces `road-gen-lib`'s `generate_road_grid`, which is the same idea built
//! on `ghx_proc_gen`. This one is written out because `mapmap-area` takes no
//! dependency but `serde` (see the crate docs) and because the output needs to
//! be a *road network* — points, intersections and connections — rather than a
//! grid of tile indices. A grid of indices is a picture of a road network; the
//! nodes are the thing you can then drive on, edit, or attach a bridge to.
//!
//! # The tile set
//!
//! Each tile declares, per edge, whether a road crosses it. Two tiles may sit
//! side by side only if they agree about the edge they share — a road that
//! stops dead at a tile boundary is exactly the artefact the socket rule
//! removes. The set is the addon's four (empty, straight, curve, crossroads)
//! plus a T, because a network of only crossroads and curves has no side
//! streets in it.
//!
//! # From grid to graph
//!
//! * a tile with two road edges → one [`RoadPoint`] at the centre, headed along
//!   the through direction (or the bisector, on a curve);
//! * a tile with three or four → a [`RoadIntersection`] at the centre with a
//!   short branch point on each road edge, which is the shape
//!   `RoadIntersection` requires: an intersection connects to points, never to
//!   another intersection;
//! * a tile with one → a dead end;
//! * every shared road edge → one connection, made through
//!   [`RoadContainer::connect_facing`] so the generated network obeys exactly
//!   the same rules a hand-drawn one does.

use super::container::RoadContainer;
use super::intersection::RoadIntersection;
use super::point::{GraphId, RoadPoint};

/// The four edges of a tile, in `[+x, +y, -x, -y]` order — east, north, west,
/// south.
pub const DIRS: [[i32; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];

fn opposite(d: usize) -> usize {
    (d + 2) % 4
}

/// One tile of the set, after rotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub kind: TileKind,
    /// Quarter turns counter-clockwise applied to the base tile.
    pub rotation: u8,
    /// Whether a road crosses each edge, in [`DIRS`] order.
    pub roads: [bool; 4],
}

impl Tile {
    pub fn road_count(&self) -> usize {
        self.roads.iter().filter(|r| **r).count()
    }

    /// The directions a road leaves by.
    pub fn road_dirs(&self) -> Vec<usize> {
        (0..4).filter(|d| self.roads[*d]).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileKind {
    /// No road — the addon's "sidewalk" tile, which is really "not a road".
    Empty,
    Straight,
    Curve,
    /// Three-way.
    Tee,
    /// Four-way.
    Cross,
}

impl TileKind {
    pub fn label(self) -> &'static str {
        match self {
            TileKind::Empty => "empty",
            TileKind::Straight => "straight",
            TileKind::Curve => "curve",
            TileKind::Tee => "T junction",
            TileKind::Cross => "crossroads",
        }
    }
}

/// Base tiles: `(kind, roads on [+x, +y, -x, -y], relative weight)`.
const BASE: [(TileKind, [bool; 4], f64); 5] = [
    (TileKind::Empty, [false, false, false, false], 3.0),
    (TileKind::Straight, [true, false, true, false], 2.4),
    (TileKind::Curve, [false, true, true, false], 1.1),
    (TileKind::Tee, [true, true, true, false], 0.7),
    (TileKind::Cross, [true, true, true, true], 0.35),
];

/// Every distinct rotation of every base tile, with its weight.
pub fn tile_set() -> (Vec<Tile>, Vec<f64>) {
    let mut tiles = Vec::new();
    let mut weights = Vec::new();
    for (kind, roads, w) in BASE {
        for rot in 0..4u8 {
            let mut r = [false; 4];
            for d in 0..4 {
                // Rotating the tile moves the edge that was at `d - rot` to `d`.
                r[d] = roads[(d + 4 - rot as usize) % 4];
            }
            if tiles.iter().any(|t: &Tile| t.roads == r && t.kind == kind) {
                continue; // symmetric — a straight has two rotations, not four
            }
            tiles.push(Tile {
                kind,
                rotation: rot,
                roads: r,
            });
            weights.push(w);
        }
    }
    (tiles, weights)
}

/// What to generate.
#[derive(Debug, Clone, Copy)]
pub struct WfcConfig {
    pub width: u32,
    pub height: u32,
    /// Tile size in metres — how far apart the road points end up.
    pub cell: f64,
    pub seed: u64,
    /// South-west corner of the grid in world metres, `[x_east, y_north]`.
    pub origin: [f64; 2],
    /// Lanes per road point.
    pub lanes: u32,
    pub lane_width: f64,
}

impl Default for WfcConfig {
    fn default() -> Self {
        Self {
            width: 8,
            height: 8,
            cell: 90.0,
            seed: 1,
            origin: [0.0, 0.0],
            lanes: 2,
            lane_width: 3.5,
        }
    }
}

/// xorshift64*, so a seed reproduces a network exactly.
///
/// Not `rand`: `mapmap-area` has one dependency and a deterministic generator is
/// worth more here than a good one — the same seed has to give the same city on
/// every machine, or a saved scene cannot be regenerated.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed.max(1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A collapsed grid: one tile per cell, row-major from the south-west corner.
#[derive(Debug, Clone)]
pub struct Grid {
    pub width: u32,
    pub height: u32,
    pub tiles: Vec<Tile>,
}

impl Grid {
    pub fn get(&self, x: u32, y: u32) -> Option<&Tile> {
        (x < self.width && y < self.height)
            .then(|| &self.tiles[(y * self.width + x) as usize])
    }

    /// How many cells carry a road at all.
    pub fn road_cells(&self) -> usize {
        self.tiles.iter().filter(|t| t.road_count() > 0).count()
    }

    /// **The property the whole socket rule exists to guarantee**: no road ends
    /// at a tile boundary with nothing on the other side.
    pub fn is_consistent(&self) -> bool {
        for y in 0..self.height {
            for x in 0..self.width {
                let t = self.get(x, y).unwrap();
                for d in 0..4 {
                    let nx = x as i32 + DIRS[d][0];
                    let ny = y as i32 + DIRS[d][1];
                    let inside = nx >= 0
                        && ny >= 0
                        && (nx as u32) < self.width
                        && (ny as u32) < self.height;
                    let other = if inside {
                        self.get(nx as u32, ny as u32).unwrap().roads[opposite(d)]
                    } else {
                        // Outside the grid is "no road": the border is closed,
                        // so nothing dangles off the edge of the world.
                        false
                    };
                    if t.roads[d] != other {
                        return false;
                    }
                }
            }
        }
        true
    }
}

/// Collapse a grid.
///
/// Returns `None` only if every restart contradicted, which with this tile set
/// means the grid was too small to close its own border.
pub fn generate_grid(cfg: &WfcConfig) -> Option<Grid> {
    let (tiles, weights) = tile_set();
    let n = tiles.len();
    debug_assert!(n <= 64, "the wave is a u64 bitset");
    let full: u64 = if n == 64 { !0 } else { (1u64 << n) - 1 };
    let (w, h) = (cfg.width.max(1), cfg.height.max(1));
    let cells = (w * h) as usize;

    // A handful of restarts: a contradiction is a dead end in the search, and
    // restarting from a new seed is both simpler and faster than backtracking
    // at this grid size.
    for attempt in 0..24u64 {
        let mut rng = Rng::new(cfg.seed.wrapping_add(attempt.wrapping_mul(0x9E37_79B9)));
        let mut wave = vec![full; cells];

        // The border is closed: an edge cell may not carry a road off the grid.
        let mut ok = true;
        for y in 0..h {
            for x in 0..w {
                for d in 0..4 {
                    let nx = x as i32 + DIRS[d][0];
                    let ny = y as i32 + DIRS[d][1];
                    if nx >= 0 && ny >= 0 && (nx as u32) < w && (ny as u32) < h {
                        continue;
                    }
                    let mask: u64 = (0..n)
                        .filter(|k| !tiles[*k].roads[d])
                        .fold(0, |m, k| m | (1 << k));
                    let i = (y * w + x) as usize;
                    wave[i] &= mask;
                    if wave[i] == 0 {
                        ok = false;
                    }
                }
            }
        }
        if !ok || !propagate_all(&mut wave, &tiles, w, h) {
            continue;
        }

        let mut failed = false;
        loop {
            // Observe: the undecided cell with the fewest options left.
            let mut best: Option<(usize, u32)> = None;
            for i in 0..cells {
                let c = wave[i].count_ones();
                if c > 1 && best.map_or(true, |(_, bc)| c < bc) {
                    best = Some((i, c));
                }
            }
            let Some((i, _)) = best else { break };

            // Collapse, weighted.
            let total: f64 = (0..n)
                .filter(|k| wave[i] & (1 << k) != 0)
                .map(|k| weights[k])
                .sum();
            let mut pick = rng.next_f64() * total;
            let mut chosen = usize::MAX;
            for k in 0..n {
                if wave[i] & (1 << k) == 0 {
                    continue;
                }
                pick -= weights[k];
                chosen = k;
                if pick <= 0.0 {
                    break;
                }
            }
            wave[i] = 1 << chosen;
            if !propagate(&mut wave, &tiles, w, h, i) {
                failed = true;
                break;
            }
        }
        if failed || wave.iter().any(|c| *c == 0) {
            continue;
        }

        let out = Grid {
            width: w,
            height: h,
            tiles: wave
                .iter()
                .map(|c| tiles[c.trailing_zeros() as usize])
                .collect(),
        };
        return Some(out);
    }
    None
}

/// Arc consistency from every cell — used once, after the border constraint.
fn propagate_all(wave: &mut [u64], tiles: &[Tile], w: u32, h: u32) -> bool {
    for i in 0..wave.len() {
        if !propagate(wave, tiles, w, h, i) {
            return false;
        }
    }
    true
}

/// Restrict neighbours until nothing changes. `false` on a contradiction.
fn propagate(wave: &mut [u64], tiles: &[Tile], w: u32, h: u32, from: usize) -> bool {
    let n = tiles.len();
    let mut stack = vec![from];
    while let Some(i) = stack.pop() {
        let (x, y) = ((i as u32) % w, (i as u32) / w);
        for d in 0..4 {
            let nx = x as i32 + DIRS[d][0];
            let ny = y as i32 + DIRS[d][1];
            if nx < 0 || ny < 0 || nx as u32 >= w || ny as u32 >= h {
                continue;
            }
            let j = (ny as u32 * w + nx as u32) as usize;
            // What the neighbour may be, given everything this cell may be: a
            // neighbour is allowed if some remaining option here agrees with it
            // about the shared edge.
            let mut allowed: u64 = 0;
            for k in 0..n {
                if wave[i] & (1 << k) == 0 {
                    continue;
                }
                let want = tiles[k].roads[d];
                for m in 0..n {
                    if tiles[m].roads[opposite(d)] == want {
                        allowed |= 1 << m;
                    }
                }
            }
            let next = wave[j] & allowed;
            if next == 0 {
                return false;
            }
            if next != wave[j] {
                wave[j] = next;
                stack.push(j);
            }
        }
    }
    true
}

/// Turn a collapsed grid into a road network.
///
/// The graph is built through the ordinary [`RoadContainer::connect_facing`],
/// not by writing connection fields: a generated network that skipped the rules
/// would be a network the editor then refuses to extend.
pub fn build_container(grid: &Grid, cfg: &WfcConfig) -> RoadContainer {
    let mut c = RoadContainer::new("WFC roads");
    // One rebuild at the end rather than one per connection.
    c.auto_refresh = false;

    let centre = |x: u32, y: u32| -> [f64; 3] {
        [
            cfg.origin[0] + (x as f64 + 0.5) * cfg.cell,
            cfg.origin[1] + (y as f64 + 0.5) * cfg.cell,
            0.0,
        ]
    };
    let dir_vec = |d: usize| -> [f64; 2] { [DIRS[d][0] as f64, DIRS[d][1] as f64] };

    let mut template = RoadPoint::default();
    template.lane_width = cfg.lane_width;
    template.traffic_dir = lane_dirs(cfg.lanes);
    template.assign_lanes();
    // Handles about a third of a cell: long enough to round a corner, short
    // enough that a straight stays straight.
    template.prior_mag = cfg.cell * 0.34;
    template.next_mag = cfg.cell * 0.34;

    // Which node a connection across edge `d` of cell `(x, y)` attaches to.
    let mut ports: Vec<[Option<GraphId>; 4]> = vec![[None; 4]; (grid.width * grid.height) as usize];

    for y in 0..grid.height {
        for x in 0..grid.width {
            let tile = grid.get(x, y).unwrap();
            let dirs = tile.road_dirs();
            if dirs.is_empty() {
                continue;
            }
            let idx = (y * grid.width + x) as usize;
            let pos = centre(x, y);

            if dirs.len() >= 3 {
                // An intersection at the centre, with a branch point standing
                // off toward each road edge — the only shape an intersection is
                // allowed to have.
                // **The junction is the size of the roads meeting, not the size
                // of the tile.** Setting the branches at a fraction of the cell
                // made a 10 m crossroads a 58 m pad, because the pad spans its
                // branches. Derived from the carriageway width instead, and only
                // capped by the cell so a wide road in a small cell still fits.
                let span = template.width_with_shoulders();
                let reach = (span * 0.9).clamp(5.0, cfg.cell * 0.34);
                let mut inter = RoadIntersection::new(format!("X_{x}_{y}"), pos);
                inter.settings.min_branch_distance = reach * 0.5;
                inter.settings.stop_row_size = (span * 0.2).clamp(1.0, 3.0);
                let xi = c.add_intersection(inter);
                for d in dirs {
                    let v = dir_vec(d);
                    let mut p = template.clone();
                    p.name = format!("X_{x}_{y}_{d}");
                    p.pos = [pos[0] + v[0] * reach, pos[1] + v[1] * reach, pos[2]];
                    // Facing outward, so its prior end looks back at the
                    // intersection and its next end at the neighbour.
                    p.heading = v[1].atan2(v[0]);
                    let pi = c.add_point(p);
                    // Ignore the result: the branch is new by construction, and
                    // a refusal here would mean the tile set produced a shape
                    // the rules forbid — which the tests cover.
                    let _ = c.connect_facing(GraphId::Point(pi), GraphId::Intersection(xi));
                    ports[idx][d] = Some(GraphId::Point(pi));
                }
            } else {
                // Two edges (or one, a dead end): a single point whose heading
                // is the tangent through the cell.
                let mut p = template.clone();
                p.name = format!("RP_{x}_{y}");
                p.pos = pos;
                p.heading = if dirs.len() == 2 {
                    let a = dir_vec(dirs[0]);
                    let b = dir_vec(dirs[1]);
                    (b[1] - a[1]).atan2(b[0] - a[0])
                } else {
                    let a = dir_vec(dirs[0]);
                    a[1].atan2(a[0])
                };
                if dirs.len() == 1 {
                    // Nothing may connect past a dead end.
                    p.terminated = false;
                }
                let pi = c.add_point(p);
                for d in &dirs {
                    ports[idx][*d] = Some(GraphId::Point(pi));
                }
            }
        }
    }

    // One connection per shared road edge. Only +x and +y are walked, so each
    // edge is visited once.
    for y in 0..grid.height {
        for x in 0..grid.width {
            let idx = (y * grid.width + x) as usize;
            for d in [0usize, 1] {
                let nx = x as i32 + DIRS[d][0];
                let ny = y as i32 + DIRS[d][1];
                if nx < 0 || ny < 0 || nx as u32 >= grid.width || ny as u32 >= grid.height {
                    continue;
                }
                let nidx = (ny as u32 * grid.width + nx as u32) as usize;
                let (Some(a), Some(b)) = (ports[idx][d], ports[nidx][opposite(d)]) else {
                    continue;
                };
                let _ = c.connect_facing(a, b);
            }
        }
    }

    c.auto_refresh = true;
    c.validate_junctions();
    c.rebuild_segments();
    c
}

/// A lane array for `n` lanes: reverse lanes first, then forward, which is the
/// order every lane-matching rule in the addon assumes.
fn lane_dirs(n: u32) -> Vec<super::lane::LaneDir> {
    use super::lane::LaneDir;
    let n = n.max(1) as usize;
    if n == 1 {
        return vec![LaneDir::Forward];
    }
    let rev = n / 2;
    let mut out = vec![LaneDir::Reverse; rev];
    out.extend(std::iter::repeat(LaneDir::Forward).take(n - rev));
    out
}

/// Generate a whole network in one call: collapse, then build.
pub fn generate(cfg: &WfcConfig) -> Option<RoadContainer> {
    let grid = generate_grid(cfg)?;
    Some(build_container(&grid, cfg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tile_set_has_one_variant_per_distinct_rotation() {
        let (tiles, weights) = tile_set();
        assert_eq!(tiles.len(), weights.len());
        // empty 1 + straight 2 + curve 4 + tee 4 + cross 1
        assert_eq!(tiles.len(), 12, "{tiles:#?}");
        assert_eq!(tiles.iter().filter(|t| t.kind == TileKind::Straight).count(), 2);
        assert_eq!(tiles.iter().filter(|t| t.kind == TileKind::Curve).count(), 4);
        assert_eq!(tiles.iter().filter(|t| t.kind == TileKind::Cross).count(), 1);
    }

    /// **The whole reason for the socket rule**: no road ends in mid-air.
    #[test]
    fn a_collapsed_grid_never_leaves_a_road_hanging() {
        for seed in 1..12u64 {
            let cfg = WfcConfig {
                width: 7,
                height: 6,
                seed,
                ..Default::default()
            };
            let grid = generate_grid(&cfg).expect("collapse");
            assert_eq!(grid.tiles.len(), 42);
            assert!(grid.is_consistent(), "seed {seed} left a dangling road");
        }
    }

    #[test]
    fn the_same_seed_gives_the_same_grid() {
        let cfg = WfcConfig {
            width: 6,
            height: 6,
            seed: 99,
            ..Default::default()
        };
        let a = generate_grid(&cfg).unwrap();
        let b = generate_grid(&cfg).unwrap();
        assert_eq!(a.tiles, b.tiles);
        // …and a different seed generally does not.
        let c = generate_grid(&WfcConfig { seed: 100, ..cfg }).unwrap();
        assert_ne!(a.tiles, c.tiles);
    }

    /// A generated network is a network: connected points, real segments, and
    /// every intersection surrounded by road points rather than by other
    /// intersections.
    #[test]
    fn the_generated_network_obeys_the_connection_rules() {
        let cfg = WfcConfig {
            width: 8,
            height: 8,
            seed: 5,
            ..Default::default()
        };
        let mut c = generate(&cfg).expect("generate");
        assert!(!c.points.is_empty());
        assert!(!c.segments.is_empty(), "no segments in the generated network");

        // Nothing dangling: validation clears nothing, because every connection
        // was made through the rules in the first place.
        assert_eq!(c.validate_junctions(), 0);

        // Every point holds at most two connections — the invariant the whole
        // graph rests on.
        for p in &c.points {
            let n = p.prior.iter().count() + p.next.iter().count();
            assert!(n <= 2, "{} has {n} connections", p.name);
        }
        // Every intersection branch is a road point.
        for x in &c.intersections {
            assert!(x.branch_count() >= 3, "{} has {} branches", x.name, x.branch_count());
            for b in &x.edge_points {
                assert!(c.points.get(*b as usize).is_some());
            }
        }
    }

    #[test]
    fn a_generated_network_builds_a_mesh() {
        let cfg = WfcConfig {
            width: 6,
            height: 6,
            seed: 3,
            ..Default::default()
        };
        let c = generate(&cfg).unwrap();
        let mesh = c.build_mesh(4.0, -1.0);
        assert!(mesh.triangle_count() > 100, "{}", mesh.triangle_count());
        for v in &mesh.verts {
            assert!(v.pos.iter().all(|f| f.is_finite()));
        }
    }

    /// The network lands where it was asked to, not at the origin.
    #[test]
    fn the_network_is_placed_at_the_configured_origin() {
        let cfg = WfcConfig {
            width: 4,
            height: 4,
            cell: 100.0,
            origin: [10_000.0, 20_000.0],
            seed: 2,
            ..Default::default()
        };
        let c = generate(&cfg).unwrap();
        for p in &c.points {
            assert!(p.pos[0] >= 10_000.0 && p.pos[0] <= 10_400.0, "{:?}", p.pos);
            assert!(p.pos[1] >= 20_000.0 && p.pos[1] <= 20_400.0, "{:?}", p.pos);
        }
    }

    #[test]
    fn lane_arrays_put_reverse_lanes_first() {
        use super::super::lane::LaneDir;
        assert_eq!(lane_dirs(1), vec![LaneDir::Forward]);
        assert_eq!(lane_dirs(2), vec![LaneDir::Reverse, LaneDir::Forward]);
        assert_eq!(
            lane_dirs(4),
            vec![
                LaneDir::Reverse,
                LaneDir::Reverse,
                LaneDir::Forward,
                LaneDir::Forward
            ]
        );
    }
}
