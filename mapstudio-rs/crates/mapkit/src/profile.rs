//! What height a road is at, station by station — the vertical alignment.
//!
//! Ported from Egregoria (`simulation/src/map/objects/road.rs::heightfinder`,
//! MIT), because draping a road on the DEM is not how a road works and it shows.
//! A drape gives you a ribbon that dives into every gully and over every hump at
//! whatever grade the terrain happens to have; a real road holds a **maximum
//! grade**, and where the ground falls away faster than that, the road stops
//! following it and becomes a viaduct.
//!
//! [`heightfinder`] does exactly that, in four steps:
//!
//! 1. Sample the ground along the centre line, and pin the two ends to the
//!    heights the road's own **nodes** were placed at.
//! 2. Walk the contour forwards, then backwards, allowing the height to fall by
//!    at most `max_slope` per metre. Anywhere the ground drops faster than the
//!    walk can, the road is above it — *airborne*.
//! 3. Group the airborne stations into spans, widened a little at each end so
//!    the deck meets the ground on a flat rather than at a cliff.
//! 4. Interpolate each span with a cubic that matches the ground's slope at both
//!    abutments, so the viaduct leaves and rejoins the terrain smoothly.
//!
//! The result is a [`Profile`]: one height per station, plus the spans that are
//! off the ground. The spans are the reason this is worth porting rather than
//! clamping the grade — they are where a bridge *should* be, derived from the
//! terrain instead of drawn by hand.
//!
//! Deliberately pure: it takes a sampled contour, not a DEM. That keeps
//! `mapmap-area` free of the elevation crate and, more usefully, makes every
//! case below testable with an array of numbers.

use serde::{Deserialize, Serialize};

/// Steepest grade a road holds before it leaves the ground. Egregoria's value:
/// 25%, which is about the limit of a paved public road anywhere.
pub const MAX_SLOPE: f64 = 0.25;

/// How far past the last airborne station an abutment is placed, in stations.
///
/// Without it the deck starts exactly where the ground gives way — a joint on
/// the lip of a gully, which is both structurally silly and visually wrong.
const ABUTMENT_STATIONS: usize = 3;

/// A road's vertical alignment.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    /// Height at station `i`, i.e. at `i * step` metres along the centre line.
    pub heights: Vec<f32>,
    /// Station spacing in metres.
    pub step: f64,
    /// Half-open station ranges where the road is off the ground. Each is a
    /// candidate viaduct.
    pub airborne: Vec<(usize, usize)>,
    /// A span needed a steeper grade than `max_slope` to cross.
    ///
    /// **Not clamped, and deliberately so** — Egregoria returns this as a
    /// build error rather than quietly bending the alignment, and the reason is
    /// sound: the fixes for a too-steep crossing are a longer span, a cutting,
    /// or a switchback, and all three change where the road *goes*. Inventing
    /// one would move the road away from the points the user placed. So the
    /// profile is built as asked and says it is out of spec; the shell shows
    /// the number.
    pub too_steep: bool,
}

impl Profile {
    /// Height at `t` metres along the centre line, linearly between stations.
    pub fn at(&self, t: f64) -> f32 {
        if self.heights.is_empty() {
            return 0.0;
        }
        if self.step <= 0.0 {
            return self.heights[0];
        }
        let f = (t / self.step).max(0.0);
        let i = f.floor() as usize;
        if i + 1 >= self.heights.len() {
            return *self.heights.last().unwrap();
        }
        let u = (f - i as f64) as f32;
        self.heights[i] + (self.heights[i + 1] - self.heights[i]) * u
    }

    /// Whether the road is off the ground at `t` metres.
    pub fn is_airborne(&self, t: f64) -> bool {
        if self.step <= 0.0 {
            return false;
        }
        let i = (t / self.step).max(0.0) as usize;
        self.airborne.iter().any(|(a, b)| i >= *a && i <= *b)
    }

    /// Total length the profile covers, metres.
    pub fn length(&self) -> f64 {
        if self.heights.len() < 2 {
            0.0
        } else {
            (self.heights.len() - 1) as f64 * self.step
        }
    }

    /// Steepest grade anywhere in the profile, as a fraction (0.08 = 8%).
    ///
    /// Answers "did the slope limit actually hold" without re-deriving it, and
    /// it is the number a road engineer asks for first.
    pub fn max_grade(&self) -> f64 {
        if self.step <= 0.0 {
            return 0.0;
        }
        self.heights
            .windows(2)
            .map(|w| ((w[1] - w[0]) as f64 / self.step).abs())
            .fold(0.0, f64::max)
    }
}

/// Build a vertical alignment from a sampled ground contour.
///
/// * `ground` — terrain height at each station, evenly spaced by `step` metres.
/// * `step` — station spacing. Egregoria samples at 1 m; 2 m is plenty at map
///   scale and halves the work.
/// * `start` / `end` — heights the road's first and last **nodes** were placed
///   at. These are pinned, which is what makes a junction meet: two roads ending
///   at one node agree on its height even if the DEM under them disagrees.
/// * `max_slope` — see [`MAX_SLOPE`].
pub fn heightfinder(
    ground: &[f32],
    step: f64,
    start: f32,
    end: f32,
    max_slope: f64,
) -> Profile {
    let n = ground.len();
    if n == 0 {
        return Profile::default();
    }
    if n == 1 {
        return Profile { heights: vec![start], step, ..Profile::default() };
    }

    let mut contour: Vec<f32> = ground.to_vec();
    contour[0] = start;
    contour[n - 1] = end;

    // Per-station descent budget. The slope limit is per *metre*, so a coarser
    // station spacing allows proportionally more fall between samples —
    // ignoring this makes the limit depend on the sampling rate, which is how
    // a "25% grade" road ends up at 12% or 50% depending on `step`.
    let budget = (max_slope * step) as f32;

    // Two passes: forwards, then backwards. One pass alone only catches ground
    // that falls away *ahead* of you — a road climbing out of a gully is
    // airborne on the way in and looks fine on the way out.
    let mut airborne = vec![false; n];

    let mut cur = contour[0];
    for (i, &h) in contour.iter().enumerate() {
        let diff = cur - h;
        airborne[i] = diff > budget;
        cur -= diff.min(budget);
    }

    let mut cur = contour[n - 1];
    for (i, &h) in contour.iter().enumerate().rev() {
        let diff = cur - h;
        airborne[i] |= diff > budget;
        cur -= diff.min(budget);
    }

    // The ends are anchored by definition — a road cannot be airborne at the
    // node it was pinned to.
    airborne[0] = false;
    airborne[n - 1] = false;

    // Interface stations: where airborne begins and ends, pushed out to sit on
    // solid ground.
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<usize> = None;
    for i in 1..n - 1 {
        if airborne[i] && !airborne[i - 1] {
            open = Some(i.saturating_sub(ABUTMENT_STATIONS));
        }
        if airborne[i] && !airborne[i + 1] {
            if let Some(a) = open.take() {
                spans.push((a, (i + ABUTMENT_STATIONS).min(n - 1)));
            }
        }
    }

    // Widening can make neighbouring spans overlap; merge rather than
    // interpolate one span over another's abutment.
    spans.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(spans.len());
    for (a, b) in spans {
        match merged.last_mut() {
            Some((_, prev_b)) if a <= *prev_b => *prev_b = (*prev_b).max(b),
            _ => merged.push((a, b)),
        }
    }

    // Interpolate each span with a cubic matched to the ground's slope at both
    // abutments. A straight line would leave a visible kink where the deck
    // meets the road; matching the derivative is what makes it read as one
    // continuous alignment.
    let mut too_steep = false;
    for &(i1, i2) in &merged {
        if i2 <= i1 {
            continue;
        }
        let h1 = contour[i1];
        let h2 = contour[i2];
        // The **mean** grade over the span, which is Egregoria's own test — and
        // it has to be the mean, not the cubic's 1.5x peak. The airborne walk
        // generates spans exactly long enough to descend at `max_slope`, so
        // every span it produces sits at the limit by construction and a peak
        // test would flag all of them. What this catches is the case the walk
        // cannot fix: a drop between two *pinned* nodes too close together to
        // ramp down, where the span cannot be lengthened without moving the
        // road off the points the user placed.
        if (h2 - h1).abs() as f64 / ((i2 - i1) as f64 * step) > max_slope * 1.02 {
            too_steep = true;
        }
        let span = i2 - i1;

        // **Tangents are per-station slopes; the cubic's parameter runs 0..1
        // across the whole span.** Converting one to the other is the chain
        // rule — multiply by the number of stations — and nothing else.
        //
        // Scaling by the height *difference* instead, which is what this did,
        // has the wrong dimensions and no bound: a 2 m station on a cliff gives
        // a 40 m delta, a 300 m drop gives a scale of 300, and the cubic's
        // `t³-2t²+t` term (peak ≈0.15) then lifts the middle of the span
        // 1.8 km into the air. That is the black spike a road turned into as
        // soon as the contour became the real terrain instead of a straight
        // chord between the clicked nodes — the chord had no slope at its
        // abutments, so the bug could not show while it was there.
        let stations = span as f32;

        // And the slopes are clamped to what a road holds before they are
        // scaled. The abutment sits on solid ground, but "solid" can be the lip
        // of a gorge: an unclamped terrain slope at the joint makes the deck
        // leave the ground at the terrain's angle, which is the one thing the
        // grade limit exists to prevent.
        let limit = (max_slope * step) as f32;
        let d1 = (h1 - contour[i1.saturating_sub(1)]).clamp(-limit, limit) * stations;
        let d2 = (contour[(i2 + 1).min(n - 1)] - h2).clamp(-limit, limit) * stations;

        for j in 0..=span {
            let t = j as f32 / stations;
            contour[i1 + j] = hermite(h1, h2, d1, d2, t);
        }
    }

    Profile { heights: contour, step, airborne: merged, too_steep }
}

/// Cubic Hermite between two heights with two tangents — Egregoria's `Spline1`.
fn hermite(p0: f32, p1: f32, m0: f32, m1: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    (2.0 * t3 - 3.0 * t2 + 1.0) * p0
        + (t3 - 2.0 * t2 + t) * m0
        + (-2.0 * t3 + 3.0 * t2) * p1
        + (t3 - t2) * m1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_ground_gives_a_flat_road_and_no_viaduct() {
        let p = heightfinder(&[10.0; 20], 2.0, 10.0, 10.0, MAX_SLOPE);
        assert!(p.heights.iter().all(|h| (*h - 10.0).abs() < 1e-4));
        assert!(p.airborne.is_empty());
        assert_eq!(p.max_grade(), 0.0);
    }

    #[test]
    fn a_gentle_hill_is_followed_not_bridged() {
        // 2 m stations climbing 0.2 m each — a 10% grade, well under the limit.
        let ground: Vec<f32> = (0..30).map(|i| i as f32 * 0.2).collect();
        let last = *ground.last().unwrap();
        let p = heightfinder(&ground, 2.0, 0.0, last, MAX_SLOPE);
        assert!(p.airborne.is_empty(), "a 10% hill must not become a viaduct");
        for (a, b) in p.heights.iter().zip(ground.iter()) {
            assert!((a - b).abs() < 1e-3);
        }
    }

    #[test]
    fn a_gully_becomes_a_viaduct() {
        // Flat, then a 40 m hole, then flat again. Nothing holds 25% across it.
        let mut ground = vec![100.0f32; 40];
        for g in ground.iter_mut().take(25).skip(15) {
            *g = 60.0;
        }
        let p = heightfinder(&ground, 2.0, 100.0, 100.0, MAX_SLOPE);
        assert_eq!(p.airborne.len(), 1, "expected one span, got {:?}", p.airborne);
        let (a, b) = p.airborne[0];
        // The abutments sit outside the hole, on the flat.
        assert!(a < 15 && b > 24, "span {a}..{b} does not clear the gully");
        // And the deck stays up rather than diving to the floor.
        let mid = p.heights[20];
        assert!(mid > 90.0, "deck sagged into the gully: {mid}");
    }

    #[test]
    fn a_cliff_is_smoothed_into_a_ramp_and_reported_as_too_steep() {
        let mut ground = vec![200.0f32; 30];
        for g in ground.iter_mut().skip(15) {
            *g = 100.0;
        }
        let p = heightfinder(&ground, 2.0, 200.0, 100.0, MAX_SLOPE);
        // The raw ground drops 100 m between two 2 m stations — a 5000% grade
        // at the lip. The alignment replaces that with one continuous ramp,
        // two orders of magnitude gentler…
        assert!(p.max_grade() < 5.0, "max grade {}", p.max_grade());
        assert!(p.max_grade() > MAX_SLOPE);
        // …and says so, rather than pretending a 440% road is fine.
        assert!(p.too_steep);
    }

    #[test]
    fn a_span_the_walk_could_ramp_is_not_flagged() {
        // The same 100 m drop, but with room to descend: the airborne walk
        // extends the span until 25% is enough, so this one is in spec even
        // though it is a long viaduct.
        let mut ground = vec![200.0f32; 300];
        for g in ground.iter_mut().skip(150) {
            *g = 100.0;
        }
        let p = heightfinder(&ground, 4.0, 200.0, 100.0, MAX_SLOPE);
        assert!(!p.airborne.is_empty());
        assert!(!p.too_steep, "mean grade over the span exceeded the limit");
    }

    #[test]
    fn the_end_nodes_are_pinned_even_against_the_dem() {
        // The DEM says 0 everywhere; the nodes were placed at 50 and 80.
        let p = heightfinder(&[0.0; 25], 2.0, 50.0, 80.0, MAX_SLOPE);
        assert_eq!(p.heights[0], 50.0);
        assert_eq!(*p.heights.last().unwrap(), 80.0);
    }

    #[test]
    fn station_spacing_does_not_change_the_grade_limit() {
        // The same 60 m ramp sampled at 1 m and at 4 m must reach the same
        // verdict. The budget is per metre; scaling it by `step` is what makes
        // that true, and getting it wrong is silent.
        let fine: Vec<f32> = (0..61).map(|i| 100.0 - i as f32 * 0.1).collect();
        let coarse: Vec<f32> = (0..16).map(|i| 100.0 - i as f32 * 0.4).collect();
        let a = heightfinder(&fine, 1.0, 100.0, 94.0, MAX_SLOPE);
        let b = heightfinder(&coarse, 4.0, 100.0, 94.0, MAX_SLOPE);
        assert_eq!(a.airborne.is_empty(), b.airborne.is_empty());
        assert!((a.max_grade() - b.max_grade()).abs() < 0.02);
    }

    /// **The spike, reproduced exactly.**
    ///
    /// A road on a mountainside that breaks into a coastal drop. Two conditions
    /// have to meet, and both are ordinary at Tanzania extent with a
    /// bathymetric DEM at 2.2× exaggeration:
    ///
    /// 1. the abutment sits on a slope that is steep but still walkable, so the
    ///    end tangent `d` is non-zero (on flat ground it is zero, which is why
    ///    gentle synthetic terrain never caught this);
    /// 2. the span drops thousands of metres, because the shoreline goes from
    ///    land to −2,969 m within one DEM cell.
    ///
    /// The old cubic used `d * |h2 - h1|` as its tangent — a per-station slope
    /// multiplied by a height — so those two numbers multiplied instead of
    /// staying independent, and the middle of the span went hundreds of metres
    /// to kilometres above the mountain it started on. On screen: a road
    /// rendered as a black triangle filling the sky.
    ///
    /// The tangent is now the slope times the *station count*, which is the
    /// chain rule and nothing else, clamped to the grade limit first.
    #[test]
    fn a_coastal_drop_does_not_launch_the_road_into_the_sky() {
        const STEP: f64 = 2.0;
        let mut ground = Vec::new();
        // 60 stations **climbing** a coastal ridge at 20% — under the limit, so
        // the road follows it and the abutment lands on a real slope. The
        // direction matters: an abutment the road descends into makes the cubic
        // overshoot *downwards*, which is a sag. Climbing into the drop is what
        // sends it up, and a road up over the ridge and down to the water is
        // the ordinary case here.
        for i in 0..60 {
            ground.push(2976.0 + i as f32 * 0.4);
        }
        // The shoreline: 6,500 m down over 40 stations. Nothing walks that.
        for i in 0..40 {
            ground.push(3000.0 - (i as f32 + 1.0) * 162.0);
        }
        // Sea floor.
        for _ in 0..60 {
            ground.push(-3500.0);
        }

        let start = ground[0];
        let end = *ground.last().unwrap();
        let p = heightfinder(&ground, STEP, start, end, MAX_SLOPE);

        let ceiling = ground.iter().copied().fold(f32::MIN, f32::max);
        let peak = p.heights.iter().copied().fold(f32::MIN, f32::max);
        assert!(
            peak <= ceiling + 20.0,
            "the alignment reached {peak:.0} m over a {ceiling:.0} m skyline — \
             that is the spike, {:.0} m of it",
            peak - ceiling
        );
        assert!(p.heights.iter().all(|h| h.is_finite()));
    }

    /// **A road is a road, not a launch ramp.**
    ///
    /// The alignment may leave the ground — that is what a viaduct is — but it
    /// may not exceed the terrain it is spanning by more than the span's own
    /// geometry allows. This pins the spike: a gorge with steep walls used to
    /// send the deck kilometres up, because the cubic's tangents were scaled by
    /// the height difference rather than the station count.
    #[test]
    fn a_span_across_a_gorge_does_not_launch_into_the_sky() {
        // 200 m deep, near-vertical walls — the worst case for abutment slope.
        let mut ground = vec![300.0f32; 200];
        for g in ground.iter_mut().take(140).skip(60) {
            *g = 100.0;
        }
        let p = heightfinder(&ground, 2.0, 300.0, 300.0, MAX_SLOPE);
        let peak = p.heights.iter().copied().fold(f32::MIN, f32::max);
        assert!(
            peak <= 320.0,
            "the deck reached {peak:.0} m over 300 m ground — it is a spike, not a bridge"
        );
        let floor = p.heights.iter().copied().fold(f32::MAX, f32::min);
        assert!(floor > 95.0, "the deck dived to {floor:.0} m");
        // Still one continuous alignment: no station jumps more than a road can
        // climb between two 2 m samples, with slack for the cubic's peak.
        for w in p.heights.windows(2) {
            let step_grade = (w[1] - w[0]).abs() as f64 / 2.0;
            assert!(
                step_grade < MAX_SLOPE * 1.6,
                "a {:.0}% step between adjacent stations",
                step_grade * 100.0
            );
        }
    }

    /// The same guarantee on a one-sided drop, where `h1` and `h2` differ and
    /// the cubic has a real slope to carry.
    #[test]
    fn an_asymmetric_span_stays_between_its_abutments() {
        let mut ground = vec![200.0f32; 160];
        for g in ground.iter_mut().take(120).skip(50) {
            *g = 20.0;
        }
        for g in ground.iter_mut().skip(120) {
            *g = 150.0;
        }
        let p = heightfinder(&ground, 2.0, 200.0, 150.0, MAX_SLOPE);
        let peak = p.heights.iter().copied().fold(f32::MIN, f32::max);
        assert!(peak <= 205.0, "overshot to {peak:.0} m above a 200 m abutment");
    }

    #[test]
    fn two_gullies_close_together_merge_into_one_span() {
        let mut ground = vec![100.0f32; 44];
        for g in ground.iter_mut().take(18).skip(12) {
            *g = 40.0;
        }
        for g in ground.iter_mut().take(28).skip(22) {
            *g = 40.0;
        }
        let p = heightfinder(&ground, 2.0, 100.0, 100.0, MAX_SLOPE);
        assert_eq!(p.airborne.len(), 1, "overlapping spans must merge: {:?}", p.airborne);
    }

    #[test]
    fn sampling_between_stations_interpolates() {
        let p = heightfinder(&[0.0, 10.0, 20.0], 5.0, 0.0, 20.0, MAX_SLOPE);
        assert_eq!(p.length(), 10.0);
        assert!((p.at(2.5) - 5.0).abs() < 1e-4);
        // Past the end clamps rather than extrapolating off a cliff.
        assert!((p.at(1_000.0) - 20.0).abs() < 1e-4);
    }

    #[test]
    fn an_empty_or_single_sample_contour_is_handled() {
        assert!(heightfinder(&[], 2.0, 0.0, 0.0, MAX_SLOPE).heights.is_empty());
        assert_eq!(heightfinder(&[5.0], 2.0, 7.0, 9.0, MAX_SLOPE).heights, vec![7.0]);
    }
}
