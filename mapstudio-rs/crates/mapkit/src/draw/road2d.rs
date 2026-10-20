//! 2D plan-view road + bridge drawing.
//!
//! All geometry is world metres `[x_east, y_north]`.  The caller provides a
//! [`Render2D`] implementor that maps to screen pixels.

use crate::draw::{surface_fill, Render2D, CENTRE_LINE, PIER, STEEL, WHITE_LINE};
use crate::geom;
use crate::model::Road;

/// Draw one road in 2D plan view: surface strip, edge lines, centre line,
/// and bridge structures (pylons as dots, piers as lines).
pub fn draw_road_2d(r: &mut impl Render2D, road: &Road) {
    if road.points.len() < 2 {
        return;
    }

    let half = road.width / 2.0;
    let fill = surface_fill(road.surface);

    // ── surface strip ────────────────────────────────────────────────────
    let outline = geom::outline(&road.points, road.width);
    if outline.len() >= 3 {
        r.fill_polygon(&outline, fill);
    }

    // ── edge lines ───────────────────────────────────────────────────────
    if road.edge_lines && road.surface.has_markings() {
        let left: Vec<[f64; 2]> = road
            .points
            .iter()
            .filter_map(|&p| {
                let t = geom::nearest(&road.points, p)?.0;
                geom::offset_point(&road.points, t, half)
            })
            .collect();
        let right: Vec<[f64; 2]> = road
            .points
            .iter()
            .filter_map(|&p| {
                let t = geom::nearest(&road.points, p)?.0;
                geom::offset_point(&road.points, t, -half)
            })
            .collect();
        if left.len() >= 2 {
            r.stroke_polyline(&left, 0.15, WHITE_LINE);
        }
        if right.len() >= 2 {
            r.stroke_polyline(&right, 0.15, WHITE_LINE);
        }
    }

    // ── centre / separator lines ─────────────────────────────────────────
    if road.surface.has_markings() {
        for (off, is_center) in road.separator_offsets() {
            let pts: Vec<[f64; 2]> = (0..=64)
                .map(|i| {
                    let t = road.length() * i as f64 / 64.0;
                    geom::offset_point(&road.points, t, off)
                        .unwrap_or([0.0, 0.0])
                })
                .collect();
            let colour = if is_center { CENTRE_LINE } else { WHITE_LINE };
            r.stroke_polyline(&pts, 0.12, colour);
        }
    }

    // ── bridge structures (2D plan symbols) ──────────────────────────────
    for br in &road.bridges {
        let span = br.span();
        if span < 1.0 {
            continue;
        }

        // pylon dots
        let n = br.pylon_count.max(1);
        for k in 0..n {
            let t = br.start + span * (k as f64 + 0.5) / n as f64;
            if let Some(p) = geom::point_at(&road.points, t) {
                r.fill_circle(p, 1.0, STEEL);
            }
        }

        // pier lines perpendicular to the road
        let piers = (span / br.pier_spacing.max(4.0)) as u32;
        for k in 0..piers {
            let t = br.start + span * (k as f64 + 0.5) / piers.max(1) as f64;
            if let (Some(p), Some(dir)) = (
                geom::point_at(&road.points, t),
                geom::direction_at(&road.points, t),
            ) {
                let n = geom::left_normal(dir);
                let hw = half * 0.6;
                r.line_segment(
                    [p[0] + n[0] * hw, p[1] + n[1] * hw],
                    [p[0] - n[0] * hw, p[1] - n[1] * hw],
                    0.4,
                    PIER,
                );
            }
        }

        // bridge deck outline (slightly wider than the road)
        let deck_half = half + 0.5;
        let _deck_outline = geom::outline(&road.points, deck_half * 2.0);
        // only draw the portion within the bridge span
        let pts: Vec<[f64; 2]> = (0..=32)
            .filter_map(|i| {
                let t = br.start + span * i as f64 / 32.0;
                geom::offset_point(&road.points, t, deck_half)
            })
            .collect();
        let pts_r: Vec<[f64; 2]> = (0..=32)
            .filter_map(|i| {
                let t = br.start + span * i as f64 / 32.0;
                geom::offset_point(&road.points, t, -deck_half)
            })
            .collect();
        if pts.len() >= 2 {
            r.stroke_polyline(&pts, 0.25, STEEL);
        }
        if pts_r.len() >= 2 {
            r.stroke_polyline(&pts_r, 0.25, STEEL);
        }
    }
}

/// Draw all roads in a2D plan view.
pub fn draw_roads_2d(r: &mut impl Render2D, roads: &[Road]) {
    for road in roads {
        draw_road_2d(r, road);
    }
}
