//! 3D projected road + bridge drawing.
//!
//! World space is `[x_east, y_north, z_up]` metres.  The caller provides a
//! [`Render3D`] implementor that handles projection and screen-space
//! primitives.

use crate::draw::{surface_fill, Render3D, CABLE_COLOR, CENTRE_LINE, DECK_FILL, PIER, PYLON_COLOR, RAIL_FILL, WHITE_LINE};
use crate::geom;
use crate::model::{Bridge, CableLayout, PierStyle, PylonStyle, Road};

/// Draw one road in 3D: surface quads, centre line, bridge pylons, cables,
/// piers, deck fascia and railings.
pub fn draw_road_3d(r: &mut impl Render3D, road: &Road) {
    if road.points.len() < 2 {
        return;
    }

    let len = geom::length(&road.points);
    let step = (len / 60.0).clamp(5.0, 60.0);
    let ts = geom::stations(&road.points, step);
    let half = road.width / 2.0;
    let fill = surface_fill(road.surface);
    let base = road.elevation as f32;

    let section = |t: f64, lateral: f64| -> Option<[f32; 3]> {
        let p = geom::offset_point(&road.points, t, lateral)?;
        let z = (road.elevation + road.bridge_lift(t)) as f32 + 0.25;
        Some([p[0] as f32, p[1] as f32, z])
    };

    // ── surface quads ────────────────────────────────────────────────────
    for w in ts.windows(2) {
        let (t0, t1) = (w[0], w[1]);
        let corners = [section(t0, half), section(t0, -half), section(t1, -half), section(t1, half)];
        let [Some(a), Some(b), Some(c), Some(d)] = corners else {
            continue;
        };
        let screen: Vec<[f32; 2]> = [a, b, c, d]
            .iter()
            .filter_map(|&p| r.project(p).map(|(s, _)| s))
            .collect();
        if screen.len() < 4 {
            continue;
        }
        let avg_depth = [a, b, c, d]
            .iter()
            .filter_map(|p| r.project(*p).map(|(_, z)| z))
            .sum::<f32>()
            / 4.0;
        r.fill_screen_polygon(&screen, fill, avg_depth);
    }

    // ── centre line ──────────────────────────────────────────────────────
    if road.surface.has_markings() && road.lane_count >= 2 {
        let pts: Vec<[f32; 2]> = ts
            .iter()
            .filter_map(|&t| {
                let p = section(t, 0.0)?;
                let q = [p[0], p[1], p[2] + 0.05];
                r.project(q).map(|(s, _)| s)
            })
            .collect();
        if pts.len() >= 2 {
            r.stroke_screen_polyline(&pts, 1.0, CENTRE_LINE);
        }
    }

    // ── edge lines ───────────────────────────────────────────────────────
    if road.edge_lines && road.surface.has_markings() {
        for sign in [1.0, -1.0] {
            let pts: Vec<[f32; 2]> = ts
                .iter()
                .filter_map(|&t| {
                    let p = section(t, sign * half)?;
                    let q = [p[0], p[1], p[2] + 0.04];
                    r.project(q).map(|(s, _)| s)
                })
                .collect();
            if pts.len() >= 2 {
                r.stroke_screen_polyline(&pts, 0.8, WHITE_LINE);
            }
        }
    }

    // ── separator lines ──────────────────────────────────────────────────
    if road.surface.has_markings() {
        for (off, is_center) in road.separator_offsets() {
            let pts: Vec<[f32; 2]> = ts
                .iter()
                .filter_map(|&t| {
                    let p = section(t, off)?;
                    let q = [p[0], p[1], p[2] + 0.04];
                    r.project(q).map(|(s, _)| s)
                })
                .collect();
            if pts.len() >= 2 {
                let c = if is_center { CENTRE_LINE } else { WHITE_LINE };
                r.stroke_screen_polyline(&pts, 0.8, c);
            }
        }
    }

    // ── bridges ──────────────────────────────────────────────────────────
    for br in &road.bridges {
        draw_bridge_3d(r, road, br, base, half, &ts, section);
    }
}

fn draw_bridge_3d(
    r: &mut impl Render3D,
    road: &Road,
    br: &Bridge,
    _base: f32,
    half: f64,
    ts: &[f64],
    section: impl Fn(f64, f64) -> Option<[f32; 3]>,
) {
    let span = br.span();
    if span < 1.0 {
        return;
    }

    // ── deck fascia (underside + side walls) ─────────────────────────────
    let ow = half + 0.10;
    for w in ts.windows(2) {
        let (t0, t1) = (w[0], w[1]);
        if t0 < br.start || t1 > br.end {
            continue;
        }
        let lb0 = section(t0, ow);
        let rb0 = section(t0, -ow);
        let lb1 = section(t1, ow);
        let rb1 = section(t1, -ow);
        let lt0 = section(t0, ow);
        let rt0 = section(t0, -ow);
        let lt1 = section(t1, ow);
        let rt1 = section(t1, -ow);

        // underside
        if let (Some(a), Some(b), Some(c), Some(d)) = (rb0, lb0, lb1, rb1) {
            let bottom = a[2] - br.deck_depth.max(0.15) as f32;
            let pts = [a, b, c, d].map(|mut p| { p[2] = bottom; p });
            let screen: Vec<[f32; 2]> = pts.iter().filter_map(|&p| r.project(p).map(|(s, _)| s)).collect();
            if screen.len() >= 4 {
                r.fill_screen_polygon(&screen, DECK_FILL, 0.0);
            }
        }

        // left fascia
        if let (Some(t), Some(b), Some(c), Some(d)) = (lt0, lb0, lb1, lt1) {
            let screen: Vec<[f32; 2]> = [t, b, c, d].iter().filter_map(|&p| r.project(p).map(|(s, _)| s)).collect();
            if screen.len() >= 4 {
                r.fill_screen_polygon(&screen, DECK_FILL, 0.0);
            }
        }

        // right fascia
        if let (Some(t), Some(b), Some(c), Some(d)) = (rt0, rb0, rb1, rt1) {
            let screen: Vec<[f32; 2]> = [t, b, c, d].iter().filter_map(|&p| r.project(p).map(|(s, _)| s)).collect();
            if screen.len() >= 4 {
                r.fill_screen_polygon(&screen, DECK_FILL, 0.0);
            }
        }
    }

    // ── railings ─────────────────────────────────────────────────────────
    if br.railings {
        for w in ts.windows(2) {
            let (t0, t1) = (w[0], w[1]);
            if t0 < br.start || t1 > br.end {
                continue;
            }
            for sign in [1.0, -1.0] {
                let edge = sign * (half - 0.10);
                let a = section(t0, edge);
                let b = section(t1, edge);
                if let (Some(mut a), Some(mut b)) = (a, b) {
                    let bh = br.barrier_height as f32;
                    a[2] += bh * 0.5 + 0.18;
                    b[2] += bh * 0.5 + 0.18;
                    let sa = r.project(a).map(|(s, _)| s);
                    let sb = r.project(b).map(|(s, _)| s);
                    if let (Some(sa), Some(sb)) = (sa, sb) {
                        r.line_segment_screen(sa, sb, 0.6, RAIL_FILL);
                    }
                }
            }
        }
    }

    // ── support piers ────────────────────────────────────────────────────
    let piers = (span / br.pier_spacing.max(4.0)) as u32;
    for k in 0..piers {
        let t = br.start + span * (k as f64 + 0.5) / piers.max(1) as f64;
        let deck_z = (road.elevation + road.bridge_lift(t)) as f32;
        if deck_z < 1.0 {
            continue;
        }
        if let Some(p) = geom::point_at(&road.points, t) {
            let ground = [p[0] as f32, p[1] as f32, 0.0];
            let deck = [p[0] as f32, p[1] as f32, deck_z];
            let sg = r.project(ground).map(|(s, _)| s);
            let sd = r.project(deck).map(|(s, _)| s);
            if let (Some(sg), Some(sd)) = (sg, sd) {
                let colour = match br.pier_style {
                    PierStyle::SingleColumn => PIER,
                    PierStyle::PairedMarinePiles => PIER,
                };
                r.line_segment_screen(sg, sd, 1.1, colour);
            }
        }
    }

    // ── pylons ───────────────────────────────────────────────────────────
    if matches!(
        br.bridge_type,
        crate::model::BridgeType::Extradosed | crate::model::BridgeType::CableStayed
    ) {
        let n = br.pylon_count.max(1);
        let cable_count = br.cable_count_per_side.min(24);

        for k in 0..n {
            let frac = if n == 1 {
                0.5
            } else {
                k as f64 / (n - 1) as f64
            };
            let t = br.start + span * (0.12 + frac * 0.76);
            let Some(p) = geom::point_at(&road.points, t) else {
                continue;
            };
            let dir = geom::direction_at(&road.points, t).unwrap_or([1.0, 0.0]);
            let nrm = geom::left_normal(dir);
            let deck_y = (road.elevation + road.bridge_lift(t)) as f32;
            let apex_z = deck_y + br.pylon_height as f32;

            // pylon structure
            match br.pylon_style {
                PylonStyle::AFrame => {
                    let spread = (half * 0.72).max(1.0) as f32;
                    for sign in [-1.0f32, 1.0] {
                        let foot = [
                            p[0] as f32 + nrm[0] as f32 * sign * spread,
                            p[1] as f32 + nrm[1] as f32 * sign * spread,
                            deck_y,
                        ];
                        let apex = [p[0] as f32, p[1] as f32, apex_z];
                        let sf = r.project(foot).map(|(s, _)| s);
                        let sa = r.project(apex).map(|(s, _)| s);
                        if let (Some(sf), Some(sa)) = (sf, sa) {
                            r.line_segment_screen(sf, sa, 2.6, PYLON_COLOR);
                        }
                    }
                }
                PylonStyle::SingleMast | PylonStyle::Portal => {
                    let base_pt = [p[0] as f32, p[1] as f32, deck_y];
                    let top_pt = [p[0] as f32, p[1] as f32, apex_z];
                    let sb = r.project(base_pt).map(|(s, _)| s);
                    let st = r.project(top_pt).map(|(s, _)| s);
                    if let (Some(sb), Some(st)) = (sb, st) {
                        r.line_segment_screen(sb, st, 3.2, PYLON_COLOR);
                    }
                }
            }

            // stay cables
            let reach = span * 0.24;
            for along_side in [-1.0f64, 1.0] {
                for ci in 0..cable_count {
                    let f = (ci + 1) as f64 / (cable_count + 1) as f64;
                    let ct = (t + along_side * reach * f).clamp(br.start, br.end);
                    let Some(anchor) = geom::point_at(&road.points, ct) else {
                        continue;
                    };
                    let az = (road.elevation + road.bridge_lift(ct)) as f32 + 0.60;

                    let top_drop = match br.cable_layout {
                        CableLayout::Harp => br.pylon_height as f32 * (0.15 + f as f32 * 0.45),
                        CableLayout::Fan => br.pylon_height as f32 * (0.08 + f as f32 * 0.22),
                    };
                    let top = [p[0] as f32, p[1] as f32, apex_z - top_drop];
                    let anc = [anchor[0] as f32, anchor[1] as f32, az];

                    let st = r.project(top).map(|(s, _)| s);
                    let sa = r.project(anc).map(|(s, _)| s);
                    if let (Some(st), Some(sa)) = (st, sa) {
                        r.line_segment_screen(st, sa, 0.7, CABLE_COLOR);
                    }
                }
            }
        }
    }
}

/// Draw all roads in 3D.
pub fn draw_roads_3d(r: &mut impl Render3D, roads: &[Road]) {
    for road in roads {
        draw_road_3d(r, road);
    }
}
