//! RoadKit roads: `road.ribbon` lays a road ribbon — the flat slab of a road, a wide thin bar
//! swept along the path — along a chain of points or a sketch's straight lines, and
//! `road.markings` paints a centre line strip along the same path on top of the ribbon.
//!
//! With the geometry kernel in the build, both run on the frame member machinery: the ribbon is
//! a bar of `width` × `thickness` anchored by its bottom centre on the path and mitred at each
//! corner, so every road stays a plain parametric `FrameMember` feature the engine already knows
//! how to build, evaluate, redraw and edit on the timeline.
//!
//! In a build without the geometry kernel (`cargo xtask kernel-stub`), the sweep refuses, so the
//! road comes in as the slab's own triangles instead: a pure-Rust mesher draws the ribbon (the
//! top, the sides, the underside and the end caps, mitred at each interior corner) and the
//! markings strip rides on it, both as mesh bodies the viewport draws and the timeline edits.
//! The road draws either way; a kernel build keeps it an exact solid.

use serde_json::{Value, json};
use roadkit_doc::{FeatureKind, MeshData};

use super::frame;
use super::features::add_feature;
use super::{CommandSpec, not_in_sketch};
use crate::params::{bad, bool_, num};
use crate::{Result, Session};

/// The stub kernel's refusal, in the words it refuses with (crates/kernel's stub): the mark a
/// build without a geometry kernel leaves in every sweep's error.
const NO_KERNEL_MARK: &str = "no geometry kernel";

/// A length the road commands take: a finite number of millimetres in a sane range.
fn length(p: &Value, cmd: &str, key: &str, default: f64) -> Result<f64> {
    match num(p, key) {
        Some(x) if x > 0.0 && x < 1e6 => Ok(x),
        Some(x) => Err(bad(cmd, format!("`{key}`: `{x}` is not a positive length in millimetres below a kilometre"))),
        None if p.get(key).is_none() => Ok(default),
        None => Err(bad(cmd, format!("`{key}`: a number of millimetres"))),
    }
}

/// The road's centre line: an explicit chain of points, or a sketch whose straight lines are the
/// path. The points come back deduplicated, so no builder sees a zero-length line.
enum Path {
    Sketch(Value),
    Points(Vec<[f64; 3]>),
}

fn read_path(p: &Value, cmd: &str) -> Result<Path> {
    let key = if p.get("points").is_some() { "points" } else { "sketch" };
    if key == "sketch" {
        return p.get("sketch").map(|sk| Path::Sketch(sk.clone())).ok_or_else(|| {
            bad(cmd, "give `points`: [[x, y, z], …] along the centre line, or `sketch`: the sketch whose straight lines are the path")
        });
    }
    let pts = p.get("points").and_then(Value::as_array).ok_or_else(|| bad(cmd, "`points`: [[x, y, z], …], a list of points"))?;
    if pts.len() < 2 {
        return Err(bad(cmd, "`points`: at least two points (the road's start and its end)"));
    }
    let mut out = Vec::with_capacity(pts.len());
    for (i, v) in pts.iter().enumerate() {
        let wrong = || bad(cmd, format!("`points[{i}]`: [x, y, z] numbers"));
        let Some(a) = v.as_array() else { return Err(wrong()) };
        if a.len() != 3 {
            return Err(wrong());
        }
        let mut xyz = [0.0f64; 3];
        for (k, c) in a.iter().enumerate() {
            xyz[k] = c.as_f64().filter(|n| n.is_finite()).ok_or_else(wrong)?;
        }
        out.push(xyz);
    }
    out.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9 && (a[2] - b[2]).abs() < 1e-9);
    if out.len() < 2 {
        return Err(bad(cmd, "`points`: at least two distinct points (consecutive repeats were dropped)"));
    }
    Ok(Path::Points(out))
}

/// The member `pairs` along a chain of points, each vertex lifted by `dz` (a marking strip rides
/// on top of the ribbon).
fn pairs_along(pts: &[[f64; 3]], dz: f64) -> Value {
    Value::Array(
        pts.windows(2)
            .map(|w| {
                let a = [w[0][0], w[0][1], w[0][2] + dz];
                let b = [w[1][0], w[1][1], w[1][2] + dz];
                json!({"a": {"vertex": a}, "b": {"vertex": b}})
            })
            .collect(),
    )
}

/// One member run: a flat bar of `width` × `height` anchored by its bottom centre on the path,
/// mitred at each interior corner, named after the road.
fn member_run(
    s: &mut Session,
    p: &Value,
    cmd: &str,
    path: &Path,
    width: f64,
    height: f64,
    name: &str,
    body_name: &str,
    dz: f64,
    named_from_p: bool,
) -> Result<Value> {
    let (name, body_name) = names_of(p, name, body_name, named_from_p);
    let mut m = json!({
        "profile": {"kind": "bar", "width": width, "height": height},
        "anchor": "bottom",
        "corner": "auto",
        "name": name,
        "body_name": body_name,
    });
    match path {
        Path::Sketch(sk) => m["sketch"] = sk.clone(),
        Path::Points(pts) => m["pairs"] = pairs_along(pts, dz),
    }
    frame::member(s, &m).map_err(|e| bad(cmd, e.to_string()))
}

/// The feature's and the bodies' names: the user's, when this run takes them, else the road's own.
fn names_of(p: &Value, name: &str, body_name: &str, named_from_p: bool) -> (String, String) {
    if named_from_p {
        (
            p.get("name").and_then(Value::as_str).unwrap_or(name).to_owned(),
            p.get("body_name").and_then(Value::as_str).unwrap_or(body_name).to_owned(),
        )
    } else {
        (name.to_owned(), body_name.to_owned())
    }
}

fn ribbon(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "road.ribbon";
    let width = length(p, cmd, "width", 3000.0)?;
    let thickness = length(p, cmd, "thickness", 150.0)?;
    let path = read_path(p, cmd)?;
    let road = match member_run(s, p, cmd, &path, width, thickness, "Road", "Road", 0.0, true) {
        Ok(road) => road,
        Err(e) if e.to_string().contains(NO_KERNEL_MARK) => {
            let Path::Points(pts) = &path else {
                return Err(bad(cmd, format!("{e}; a road from a sketch needs the geometry kernel (give `points` and this build draws the ribbon as a mesh)")));
            };
            let (name, body_name) = names_of(p, "Road", "Road", true);
            slab_feature(s, p, cmd, pts, width, thickness, 0.0, &name, &body_name, ASPHALT, "RoadKit road (drawn)")?
        }
        Err(e) => return Err(bad(cmd, e.to_string())),
    };
    let mut out = road;
    if bool_(p, "markings").unwrap_or(false) {
        let Path::Points(pts) = &path else {
            return Err(bad(cmd, "`markings`: a centre line strip needs `points` (it rides on the ribbon, so the path has to be offset; a sketch path cannot be offset here)"));
        };
        let lane_width = length(p, cmd, "lane_width", 150.0)?;
        let lane_thickness = length(p, cmd, "lane_thickness", 25.0)?;
        let strip = match member_run(s, p, cmd, &Path::Points(pts.to_vec()), lane_width, lane_thickness, "Centre Line", "Centre Line", thickness, false) {
            Ok(strip) => strip,
            Err(e) if e.to_string().contains(NO_KERNEL_MARK) => {
                let (name, body_name) = names_of(p, "Centre Line", "Centre Line", false);
                slab_feature(s, p, cmd, pts, lane_width, lane_thickness, thickness, &name, &body_name, LANE, "RoadKit centre line (drawn)")?
            }
            Err(e) => return Err(bad(cmd, e.to_string())),
        };
        if let (Some(out_obj), Some(strip_obj)) = (out.as_object_mut(), strip.as_object()) {
            out_obj.insert("markings".into(), Value::Object(strip_obj.clone()));
        }
    }
    Ok(out)
}

fn markings(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "road.markings";
    let width = length(p, cmd, "width", 150.0)?;
    let thickness = length(p, cmd, "thickness", 25.0)?;
    let road_height = length(p, cmd, "road_height", 150.0)?;
    let path = read_path(p, cmd)?;
    let Path::Points(pts) = &path else {
        return Err(bad(cmd, "`points`: the strip rides on the ribbon, so its path has to be an explicit chain of points (a sketch path cannot be offset here)"));
    };
    match member_run(s, p, cmd, &Path::Points(pts.to_vec()), width, thickness, "Centre Line", "Centre Line", road_height, true) {
        Ok(strip) => Ok(strip),
        Err(e) if e.to_string().contains(NO_KERNEL_MARK) => {
            let (name, body_name) = names_of(p, "Centre Line", "Centre Line", true);
            slab_feature(s, p, cmd, pts, width, thickness, road_height, &name, &body_name, LANE, "RoadKit centre line (drawn)")
        }
        Err(e) => Err(bad(cmd, e.to_string())),
    }
}

/// The road's asphalt, and a centre line's paint, as display colours (sRGB 0 to 1).
const ASPHALT: [f32; 3] = [0.32, 0.32, 0.34];
const LANE: [f32; 3] = [0.93, 0.93, 0.9];

/// The road slab as a mesh body: the pure-Rust mesher's ribbon, added as a `MeshImport` feature,
/// which needs no kernel. The body's display colour marks it as the road (or the paint).
fn slab_feature(
    s: &mut Session,
    p: &Value,
    cmd: &str,
    pts: &[[f64; 3]],
    width: f64,
    height: f64,
    dz: f64,
    name: &str,
    body_name: &str,
    colour: [f32; 3],
    file: &str,
) -> Result<Value> {
    let mesh = slab_mesh(pts, width, height, dz, body_name, colour);
    let mut pp = json!({"name": name, "body_name": body_name});
    if let (Some(o), Some(bn)) = (pp.as_object_mut(), p.get("body_names")) {
        o.insert("body_names".into(), bn.clone());
    }
    add_feature(s, &pp, FeatureKind::MeshImport { file: file.to_owned(), meshes: vec![mesh] }).map_err(|e| bad(cmd, e.to_string()))
}

/// One slab of the road as triangles: the top, the two sides, the underside and the end caps of a
/// ribbon of `width` × `height` along the chain, each vertex lifted by `dz`, mitred at each
/// interior corner (a hairpin's mitre is clamped to a bevel's width, so no corner explodes).
fn slab_mesh(pts: &[[f64; 3]], width: f64, height: f64, dz: f64, name: &str, colour: [f32; 3]) -> MeshData {
    let n = pts.len();
    // Each segment's direction in the horizontal plane, and its left (cross(+Z, d)): a vertical
    // segment borrows its neighbour's direction, so a drop never loses the offset.
    let mut dirs: Vec<[f64; 2]> = Vec::with_capacity(n.saturating_sub(1));
    for w in pts.windows(2) {
        let (dx, dy) = (w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let len = (dx * dx + dy * dy).sqrt();
        dirs.push(if len > 1e-9 { [dx / len, dy / len] } else { [1.0, 0.0] });
    }
    let lefts: Vec<[f64; 2]> = dirs.iter().map(|d| [-d[1], d[0]]).collect();
    // Each row's outward offset direction: a bisector of its two segments' lefts, scaled back so
    // the mitre keeps its perpendicular distance (clamped to twice it: a bevel, not a spike).
    let offset = |i: usize| -> [f64; 2] {
        let a = lefts[i.saturating_sub(1)];
        let b = lefts[i.min(lefts.len() - 1)];
        let (mx, my) = (a[0] + b[0], a[1] + b[1]);
        let len = (mx * mx + my * my).sqrt();
        let m = if len > 1e-9 { [mx / len, my / len] } else { a };
        let cos = (m[0] * b[0] + m[1] * b[1]).max(0.5);
        [m[0] / cos, m[1] / cos]
    };
    let half = width / 2.0;
    let mut rows = |side: f64, lift: f64, out: &mut Vec<f64>| -> Vec<u32> {
        let mut ids = Vec::with_capacity(n);
        for (i, pt) in pts.iter().enumerate() {
            let m = offset(i);
            out.extend_from_slice(&[pt[0] + m[0] * side * half, pt[1] + m[1] * side * half, pt[2] + lift]);
            ids.push((out.len() / 3) as u32 - 1);
        }
        ids
    };
    let (mut positions, mut indices, mut normals) = (Vec::new(), Vec::new(), Vec::new());
    let lb = rows(-1.0, dz, &mut positions); // left, bottom
    let lt = rows(-1.0, dz + height, &mut positions); // left, top
    let rb = rows(1.0, dz, &mut positions); // right, bottom
    let rt = rows(1.0, dz + height, &mut positions); // right, top
    let mut slab = Slab { positions: &mut positions, indices: &mut indices, normals: &mut normals };
    for i in 0..n - 1 {
        let up = [0.0, 0.0, 1.0];
        // The top (outward up) and the underside (outward down).
        slab.quad(lt[i], rt[i], rt[i + 1], lt[i + 1], up);
        slab.quad(lb[i], rb[i], rb[i + 1], lb[i + 1], [-up[0], -up[1], -up[2]]);
        // The two sides, outward across the road.
        let d = dirs[i];
        let outward = [-d[1], d[0], 0.0]; // the left side's outward is the segment's left
        slab.quad(lb[i], rb[i], rb[i + 1], lb[i + 1], [-outward[0], -outward[1], 0.0]); // right side
        slab.quad(lb[i], lb[i + 1], lt[i + 1], lt[i], outward); // left side
    }
    let d0 = dirs[0];
    slab.quad(lb[0], lt[0], rt[0], rb[0], [-d0[0], -d0[1], 0.0]); // the start cap
    let dn = dirs[n - 2];
    slab.quad(rb[n - 1], rt[n - 1], lt[n - 1], lb[n - 1], [dn[0], dn[1], 0.0]); // the end cap
    drop(slab);
    MeshData { name: name.to_owned(), positions: positions.into(), triangles: indices.into(), corner_normals: normals.into(), fan_diagonals: Vec::new().into(), color: Some(colour) }
}

/// A triangle collector: every quad is wound so its face normal points where the caller says,
/// whatever the path's turns, and the shading normals are the faces' own (flat shading).
struct Slab<'a> {
    positions: &'a mut Vec<f64>,
    indices: &'a mut Vec<u32>,
    normals: &'a mut Vec<f64>,
}

impl Slab<'_> {
    fn at(&self, id: u32) -> [f64; 3] {
        let k = id as usize * 3;
        [self.positions[k], self.positions[k + 1], self.positions[k + 2]]
    }

    fn tri(&mut self, a: u32, b: u32, c: u32) {
        let (pa, pb, pc) = (self.at(a), self.at(b), self.at(c));
        let (u, v) = ([pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]], [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]]);
        let mut n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len > 1e-12 {
            n = [n[0] / len, n[1] / len, n[2] / len];
        }
        for _ in 0..3 {
            self.normals.extend_from_slice(&n);
        }
        self.indices.extend_from_slice(&[a, b, c]);
    }

    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32, outward: [f64; 3]) {
        let dot = |t: [f64; 3]| t[0] * outward[0] + t[1] * outward[1] + t[2] * outward[2];
        let (pa, pb, pc) = (self.at(a), self.at(b), self.at(c));
        let (u, v) = ([pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]], [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]]);
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        if dot(n) >= 0.0 {
            self.tri(a, b, c);
            self.tri(a, c, d);
        } else {
            self.tri(a, c, b);
            self.tri(a, d, c);
        }
    }
}

pub static COMMANDS: &[CommandSpec] = &[
    CommandSpec::new("road.ribbon", "Road Ribbon", crate::checked!("road.ribbon", ribbon)).begins_edit()
        .at("ROAD", "CREATE")
        .icon("road")
        .enabled(not_in_sketch)
        .params(concat!(
        "points?: [[x, y, z], …] (the road's centre line in world millimetres, at least two distinct points, consecutive repeats dropped) | sketch?: the sketch (id or name) whose straight lines are the centre line; ",
        "width?: number, mm (the road's width across, default 3000); thickness?: number, mm (the road's thickness up from the path, default 150); ",
        "markings?: bool (default false: also lay a centre line strip on top of the ribbon, 150 × 25 mm; needs `points`); lane_width?: number, mm (default 150); lane_thickness?: number, mm (default 25); ",
        "name?; body_name? (default Road). With the geometry kernel, the ribbon is a wide flat bar swept along the path, its underside on it, mitred at each interior corner (a parametric frame member); ",
        "without one (`kernel-stub`), the ribbon comes in as its own triangles (a mesh body, mitred and capped), which the viewport draws the same. Returns the feature, and `markings` with the strip's feature when asked for"),
    ),
    CommandSpec::new("road.markings", "Centre Line", crate::checked!("road.markings", markings)).begins_edit()
        .at("ROAD", "CREATE")
        .icon("road")
        .enabled(not_in_sketch)
        .params(concat!(
        "points: [[x, y, z], …] (the same centre line the ribbon took); road_height?: number, mm (the strip's base above the path, default 150: a default ribbon's top); ",
        "width?: number, mm (default 150); thickness?: number, mm (default 25); name?; body_name? (default Centre Line). A narrow flat strip swept along the path on top of the road, mitred at each interior corner. Returns the feature"),
    ),
];
