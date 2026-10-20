//! Centre-line geometry shared by the 2D plans and the 3D mesh builders.
//!
//! Everything works on plain `[x_east, y_north]` metre polylines so the same
//! math backs egui painters, wgpu strip builders and software projectors.

/// Total polyline length in metres.
pub fn length(points: &[[f64; 2]]) -> f64 {
    points
        .windows(2)
        .map(|w| {
            let dx = w[1][0] - w[0][0];
            let dy = w[1][1] - w[0][1];
            (dx * dx + dy * dy).sqrt()
        })
        .sum()
}

/// Point `t` metres along the polyline (clamped to its ends).
pub fn point_at(points: &[[f64; 2]], t: f64) -> Option<[f64; 2]> {
    let (&first, &last) = (points.first()?, points.last()?);
    if t <= 0.0 {
        return Some(first);
    }
    let mut walked = 0.0;
    for w in points.windows(2) {
        let dx = w[1][0] - w[0][0];
        let dy = w[1][1] - w[0][1];
        let seg = (dx * dx + dy * dy).sqrt();
        if seg > 1e-9 && walked + seg >= t {
            let f = (t - walked) / seg;
            return Some([w[0][0] + dx * f, w[0][1] + dy * f]);
        }
        walked += seg;
    }
    Some(last)
}

/// Unit tangent of the segment containing station `t` (falls back to the last
/// non-degenerate segment).
pub fn direction_at(points: &[[f64; 2]], t: f64) -> Option<[f64; 2]> {
    if points.len() < 2 {
        return None;
    }
    let mut walked = 0.0;
    let mut last_dir = None;
    for w in points.windows(2) {
        let dx = w[1][0] - w[0][0];
        let dy = w[1][1] - w[0][1];
        let seg = (dx * dx + dy * dy).sqrt();
        if seg > 1e-9 {
            let dir = [dx / seg, dy / seg];
            last_dir = Some(dir);
            if walked + seg >= t {
                return Some(dir);
            }
        }
        walked += seg;
    }
    last_dir
}

/// Left-hand unit normal of `dir`.
pub fn left_normal(dir: [f64; 2]) -> [f64; 2] {
    [-dir[1], dir[0]]
}

/// Point at station `t`, shifted `lateral` metres to the left of travel.
pub fn offset_point(points: &[[f64; 2]], t: f64, lateral: f64) -> Option<[f64; 2]> {
    let p = point_at(points, t)?;
    let n = left_normal(direction_at(points, t)?);
    Some([p[0] + n[0] * lateral, p[1] + n[1] * lateral])
}

/// Stations every `step` metres plus every vertex station and the exact end,
/// sorted and deduplicated — the sampling both mesh builders use so lane lines
/// and decks land on the same cross-sections.
pub fn stations(points: &[[f64; 2]], step: f64) -> Vec<f64> {
    let total = length(points);
    if total <= 1e-9 {
        return vec![0.0];
    }
    let mut out = Vec::new();
    let mut t = 0.0;
    while t < total {
        out.push(t);
        t += step.max(0.05);
    }
    out.push(total);
    // vertex stations keep sharp corners crisp
    let mut walked = 0.0;
    for w in points.windows(2) {
        let dx = w[1][0] - w[0][0];
        let dy = w[1][1] - w[0][1];
        walked += (dx * dx + dy * dy).sqrt();
        out.push(walked.min(total));
    }
    out.sort_by(|a, b| a.partial_cmp(b).unwrap());
    out.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    out
}

/// Closed outline polygon of a `width`-metre strip around the centre line
/// (left edge start→end, then right edge end→start). Good for 2D fill and
/// point-in-road picking.
pub fn outline(points: &[[f64; 2]], width: f64) -> Vec<[f64; 2]> {
    if points.len() < 2 {
        return Vec::new();
    }
    let half = width / 2.0;
    let ts = stations(points, (length(points) / 64.0).clamp(0.5, 20.0));
    let mut left = Vec::with_capacity(ts.len());
    let mut right = Vec::with_capacity(ts.len());
    for &t in &ts {
        if let Some(p) = offset_point(points, t, half) {
            left.push(p);
        }
        if let Some(p) = offset_point(points, t, -half) {
            right.push(p);
        }
    }
    right.reverse();
    left.extend(right);
    left
}

/// Closest point on the polyline to `p`: returns `(t_metres, distance)`.
pub fn nearest(points: &[[f64; 2]], p: [f64; 2]) -> Option<(f64, f64)> {
    if points.is_empty() {
        return None;
    }
    let mut best: Option<(f64, f64)> = None;
    let mut walked = 0.0;
    for w in points.windows(2) {
        let ax = w[0][0];
        let ay = w[0][1];
        let dx = w[1][0] - ax;
        let dy = w[1][1] - ay;
        let seg2 = dx * dx + dy * dy;
        let seg = seg2.sqrt();
        let f = if seg2 > 1e-12 {
            (((p[0] - ax) * dx + (p[1] - ay) * dy) / seg2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cx = ax + dx * f;
        let cy = ay + dy * f;
        let d = ((p[0] - cx).powi(2) + (p[1] - cy).powi(2)).sqrt();
        if best.map_or(true, |(_, bd)| d < bd) {
            best = Some((walked + seg * f, d));
        }
        walked += seg;
    }
    if points.len() == 1 {
        let d = ((p[0] - points[0][0]).powi(2) + (p[1] - points[0][1]).powi(2)).sqrt();
        return Some((0.0, d));
    }
    best
}

// ── triangulation ───────────────────────────────────────────────────────────

/// Ear-clipping triangulation of a (possibly concave) simple polygon.
///
/// Returns vertex-index triples into `points`. O(n²) worst case, which is
/// fine for footprints, parcels and ground covers (tens of vertices); the
/// fan-from-first-vertex shortcut this replaces leaked long slivers outside
/// every strongly concave ring — a lake with a peninsula became a star.
pub fn triangulate(points: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let n = points.len();
    if n < 3 {
        return Vec::new();
    }
    let area: f64 = (0..n)
        .map(|i| {
            let a = points[i];
            let b = points[(i + 1) % n];
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        * 0.5;
    if area.abs() < 1e-12 {
        return Vec::new();
    }
    let ccw = area > 0.0;

    let cross = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| -> f64 {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let in_tri = |p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]| -> bool {
        // consistent-orientation side tests (a,b,c assumed convex in ring order)
        let d1 = cross(a, b, p);
        let d2 = cross(b, c, p);
        let d3 = cross(c, a, p);
        if ccw {
            d1 >= -1e-12 && d2 >= -1e-12 && d3 >= -1e-12
        } else {
            d1 <= 1e-12 && d2 <= 1e-12 && d3 <= 1e-12
        }
    };

    let mut rest: Vec<usize> = (0..n).collect();
    let mut tris = Vec::with_capacity(n - 2);
    let mut guard = 0usize;
    while rest.len() > 3 && guard < 20_000 {
        guard += 1;
        let mut clipped = false;
        let m = rest.len();
        for k in 0..m {
            let i0 = rest[(k + m - 1) % m];
            let i1 = rest[k];
            let i2 = rest[(k + 1) % m];
            let (a, b, c) = (points[i0], points[i1], points[i2]);
            let is_convex = if ccw { cross(a, b, c) > 1e-12 } else { cross(a, b, c) < -1e-12 };
            if !is_convex {
                continue;
            }
            let mut contains_other = false;
            for &j in &rest {
                if j == i0 || j == i1 || j == i2 {
                    continue;
                }
                if in_tri(points[j], a, b, c) {
                    contains_other = true;
                    break;
                }
            }
            if contains_other {
                continue;
            }
            tris.push([i0, i1, i2]);
            rest.remove(k);
            clipped = true;
            break;
        }
        if !clipped {
            break; // degenerate remainder — drop silently
        }
    }
    if rest.len() == 3 {
        tris.push([rest[0], rest[1], rest[2]]);
    }
    tris
}

#[cfg(test)]
mod triangulate_tests {
    use super::*;

    /// A star-shaped concave polygon: the old fan triangulation leaked
    /// triangles outside the ring; ear clipping cannot.
    #[test]
    fn concave_ring_triangulates_inside_itself() {
        // A "plus" / cross polygon — strongly concave.
        let pts: Vec<[f64; 2]> = vec![
            [0.0, 0.0],
            [3.0, 0.0],
            [3.0, 3.0],
            [6.0, 3.0],
            [6.0, 6.0],
            [3.0, 6.0],
            [3.0, 9.0],
            [0.0, 9.0],
            [0.0, 6.0],
            [-3.0, 6.0],
            [-3.0, 3.0],
            [0.0, 3.0],
        ];
        let tris = triangulate(&pts);
        assert!(!tris.is_empty());
        // every triangle centroid must lie inside the cross
        for t in &tris {
            let c = [
                (pts[t[0]][0] + pts[t[1]][0] + pts[t[2]][0]) / 3.0,
                (pts[t[0]][1] + pts[t[1]][1] + pts[t[2]][1]) / 3.0,
            ];
            let inside = point_in_cross(c);
            assert!(inside, "triangle centroid {c:?} outside the cross");
        }
        assert_eq!(tris.len(), pts.len() - 2);
    }

    fn point_in_cross(p: [f64; 2]) -> bool {
        // vertical bar x∈[0,3] y∈[0,9] ∪ horizontal bar x∈[-3,6] y∈[3,6]
        let vertical = (0.0..=3.0).contains(&p[0]) && (0.0..=9.0).contains(&p[1]);
        let horizontal = (-3.0..=6.0).contains(&p[0]) && (3.0..=6.0).contains(&p[1]);
        vertical || horizontal
    }

    #[test]
    fn convex_and_degenerate_rings_behave() {
        let tri = vec![[0.0, 0.0], [4.0, 0.0], [0.0, 4.0]];
        assert_eq!(triangulate(&tri).len(), 1);
        let line = vec![[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]];
        assert!(triangulate(&line).is_empty());
    }
}
