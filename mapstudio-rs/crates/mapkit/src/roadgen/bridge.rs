//! Carrying a segment over a gap — the bridge, sectioned the way bridges are.
//!
//! The addon has no bridge node: a road in the Godot road generator is a
//! surface with an optional underside thickness, and anything holding it up is
//! whatever you modelled yourself. This is the piece that was missing, and the
//! shape it takes is not arbitrary — it is how a girder or box bridge is
//! actually described:
//!
//! ```text
//!   abutment          pier        pier        pier          abutment
//!      |               |           |           |               |
//!      ╞═══ span 1 ════╪══ span 2 ═╪══ span 3 ═╪═══ span 4 ════╡   ← deck
//!      |               ║           ║           ║               |
//!    embankment        ║           ║           ║          embankment
//! ```
//!
//! * The **deck** is continuous; it is the road surface, lifted.
//! * It rests on **abutments** at the two ends and on **piers** in between.
//! * The gaps between supports are **spans**, and the span length is what a
//!   designer picks first: it decides how deep the deck has to be and how many
//!   piers there are. Everything else follows from it.
//! * A **block** here is one span — the unit the user controls. Dropping the
//!   pier at the start of a block merges it with the one before, which is how a
//!   real bridge clears a river or a road below: one long span among short ones.
//! * The road has to **climb to the deck** before the span begins. That climb is
//!   the approach ramp, and a bridge without one meets the ground at a wall the
//!   height of the deck.
//!
//! Heights here are metres **above the ground under them**, like everything else
//! in [`crate::roadgen`] — so a pier is emitted from `0` up to the soffit and the
//! host's drape plants its foot on whatever terrain is actually there. That is
//! what lets one bridge cross a valley whose floor it never had to measure.

use serde::{Deserialize, Serialize};

/// Rise the approach ramps climb at when no explicit length is given — 6%, a
/// normal highway approach grade.
const RAMP_GRADE: f64 = 0.06;

/// Whether the structure carries the road **over** a gap or **under** an
/// obstacle.
///
/// One type, not two, because they are the same thing with the sign flipped: a
/// grade-separated stretch of road, reached by a ramp at each end, with
/// structure where the ground is not. Everything that differs — piers under a
/// deck versus a bore over a cutting — is geometry, and the stations, the ramps,
/// the spans and the per-block control are identical.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StructureKind {
    #[default]
    Bridge,
    Tunnel,
}

impl StructureKind {
    pub const ALL: [StructureKind; 2] = [StructureKind::Bridge, StructureKind::Tunnel];

    pub fn label(self) -> &'static str {
        match self {
            StructureKind::Bridge => "Bridge",
            StructureKind::Tunnel => "Tunnel",
        }
    }

    /// Which way the road leaves the ground: up for a bridge, down for a
    /// tunnel.
    pub fn sign(self) -> f64 {
        match self {
            StructureKind::Bridge => 1.0,
            StructureKind::Tunnel => -1.0,
        }
    }
}

/// A bridge carrying the segment between two road points.
///
/// Stored on the container rather than on the segment: segments are derived and
/// thrown away on every rebuild, and a bridge is something the user made.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SegmentBridge {
    pub id: String,
    /// Over a gap, or under an obstacle. See [`StructureKind`].
    #[serde(default)]
    pub kind: StructureKind,
    /// The two road points whose segment this bridges, by index.
    pub a: u32,
    pub b: u32,

    /// Station along the segment where the deck starts, metres.
    pub start: f64,
    /// …and where it ends.
    pub end: f64,
    /// Deck height above the ground, metres.
    pub deck: f64,
    /// Structural depth below the running surface — the girder.
    pub deck_depth: f64,
    /// Approach ramp length at each end. `0` derives one from the deck height.
    pub ramp: f64,

    /// Distance between piers, metres. **The number that decides the rest**:
    /// how many blocks the bridge has, and therefore how many piers.
    pub span: f64,
    /// Width of each pier across the road.
    pub pier_width: f64,
    /// Thickness of each pier along the road.
    pub pier_depth: f64,
    /// Depth of the cap beam sitting on each pier under the deck.
    pub pier_cap: f64,
    /// One entry per interior pier, in order: `false` drops that pier and
    /// merges its two spans into one long one.
    #[serde(default)]
    pub piers: Vec<bool>,

    pub railings: bool,
    pub barrier_height: f64,
}

impl SegmentBridge {
    /// A bridge over `start..end` of the segment joining `a` and `b`.
    ///
    /// The span, the deck depth and the pier size are all derived from the
    /// crossing rather than fixed: a constant 10 m span puts seventy piers under
    /// a 700 m bridge, and a constant 3 m one puts four inside a 40 m bridge's
    /// own width.
    pub fn new(a: u32, b: u32, start: f64, end: f64, deck: f64) -> Self {
        let length = (end - start).max(0.0);
        let span = span_for(length);
        let mut bridge = Self {
            id: crate::model::new_id("span"),
            kind: StructureKind::Bridge,
            a,
            b,
            start,
            end,
            deck: deck.max(0.5),
            // A girder is roughly a twentieth of its span deep. That ratio is
            // why a long-span bridge looks heavy and a short one looks thin.
            deck_depth: (span / 20.0).clamp(0.4, 3.0),
            ramp: 0.0,
            span,
            // **Sized from the bridge, not fixed.** A pier is proportioned to
            // what it carries and how far it reaches: 1.8 m of column under a
            // 300 m deck standing 20 m up reads as a matchstick, and the same
            // column under a 40 m footbridge reads as a plinth. A twentieth of
            // the span plus a fortieth of the height is close to the stocky
            // proportion a concrete pier actually has.
            pier_width: (span / 20.0 + deck / 40.0).clamp(1.0, 4.5),
            pier_depth: (span / 30.0 + deck / 60.0).clamp(0.8, 3.0),
            pier_cap: (span / 45.0).clamp(0.5, 1.6),
            piers: Vec::new(),
            railings: true,
            barrier_height: 1.1,
        };
        bridge.piers = vec![true; bridge.interior_pier_count()];
        bridge
    }

    pub fn length(&self) -> f64 {
        (self.end - self.start).max(0.0)
    }

    /// How many piers stand between the two abutments.
    pub fn interior_pier_count(&self) -> usize {
        let n = (self.length() / self.span.max(1.0)).round() as i64;
        (n - 1).clamp(0, 64) as usize
    }

    /// Stations of every interior pier, whether or not it is built.
    ///
    /// Evenly divided rather than laid out at exactly `span`: a bridge's spans
    /// are equal and its total length is what it is, so the span setting picks
    /// the *count* and the crossing decides the exact spacing.
    pub fn pier_stations(&self) -> Vec<f64> {
        let n = self.interior_pier_count();
        if n == 0 {
            return Vec::new();
        }
        let step = self.length() / (n + 1) as f64;
        (1..=n).map(|k| self.start + step * k as f64).collect()
    }

    /// The piers that are actually built, as `(index, station)`.
    ///
    /// A dropped pier is what turns two short blocks into one long span — the
    /// way a real bridge clears the river it crosses.
    pub fn built_piers(&self) -> Vec<(usize, f64)> {
        if self.kind == StructureKind::Tunnel {
            // Nothing holds a tunnel up from below — the ground does.
            return Vec::new();
        }
        self.pier_stations()
            .into_iter()
            .enumerate()
            .filter(|(i, _)| self.piers.get(*i).copied().unwrap_or(true))
            .collect()
    }

    /// The blocks the deck is divided into, as station ranges.
    ///
    /// One per gap between consecutive *built* supports, so dropping a pier
    /// merges two blocks into one and the list gets shorter — which is the
    /// thing the user is controlling when they untick it.
    pub fn blocks(&self) -> Vec<(f64, f64)> {
        let mut supports = vec![self.start];
        supports.extend(self.built_piers().into_iter().map(|(_, t)| t));
        supports.push(self.end);
        supports.windows(2).map(|w| (w[0], w[1])).collect()
    }

    /// Keep [`Self::piers`] the right length after the span or the extent
    /// changes. New piers default to built.
    pub fn sync_piers(&mut self) {
        let want = self.interior_pier_count();
        if self.piers.len() != want {
            self.piers.resize(want, true);
        }
    }

    /// Length of the approach ramp at each end.
    ///
    /// Explicit when set; otherwise the climb needed to reach the deck at 6%,
    /// bounded so a 60 m deck does not generate a kilometre of ramp.
    pub fn approach(&self) -> f64 {
        if self.ramp > 0.0 {
            return self.ramp;
        }
        (self.deck.max(0.0) / RAMP_GRADE).clamp(10.0, 400.0)
    }

    /// Station range the bridge occupies including both ramps.
    pub fn extent(&self) -> (f64, f64) {
        let r = self.approach();
        (self.start - r, self.end + r)
    }

    /// How far the carriageway is lifted at station `t`, ramps included.
    ///
    /// Zero clear of the bridge, the full deck across the span, and a smooth
    /// climb in between — zero slope at both the toe and the abutment, because
    /// a road does not change grade instantaneously at either.
    pub fn lift_at(&self, t: f64) -> f64 {
        if self.length() < 1e-6 {
            return 0.0;
        }
        let deck = self.deck * self.kind.sign();
        if t >= self.start && t <= self.end {
            return deck;
        }
        let r = self.approach();
        if r < 1e-6 {
            return 0.0;
        }
        if t < self.start && t >= self.start - r {
            return deck * smoothstep((t - (self.start - r)) / r);
        }
        if t > self.end && t <= self.end + r {
            return deck * smoothstep(((self.end + r) - t) / r);
        }
        0.0
    }

    /// Whether `t` is on the deck itself, as opposed to an approach ramp.
    ///
    /// The distinction is load-bearing: the deck gets a fascia, a barrier and
    /// piers under it, while the ramp is ordinary road on an embankment.
    pub fn on_deck(&self, t: f64) -> bool {
        self.length() > 1e-6 && t >= self.start && t <= self.end
    }

    /// Whether this bridge belongs to the segment joining `a` and `b`, in
    /// either order.
    pub fn joins(&self, a: u32, b: u32) -> bool {
        (self.a == a && self.b == b) || (self.a == b && self.b == a)
    }
}

/// One span every ~30 m for a short crossing, stretching to 60 m for a long
/// one, and never so many that the piers become a forest.
pub fn span_for(length: f64) -> f64 {
    if length <= 0.0 {
        return 25.0;
    }
    (length / 6.0).clamp(20.0, 60.0).max(length / 24.0)
}

/// Smooth 0→1 with zero slope at both ends.
fn smoothstep(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The step at each end is what the ramp exists to remove.** A 14 m deck
    /// with no approach meets the ground at a 14 m wall.
    #[test]
    fn the_deck_is_reached_by_a_ramp_not_a_cliff() {
        let b = SegmentBridge::new(0, 1, 200.0, 500.0, 14.0);
        let r = b.approach();
        assert!(r > 0.0);
        assert_eq!(b.lift_at(200.0 - r - 1.0), 0.0, "lift before the toe");
        assert!(b.lift_at(200.0 - r).abs() < 1e-9, "zero at the toe");
        assert!((b.lift_at(200.0) - 14.0).abs() < 1e-9, "full deck at the abutment");
        assert!((b.lift_at(350.0) - 14.0).abs() < 1e-9, "flat across the span");
        assert!(b.lift_at(500.0 + r).abs() < 1e-9, "back down at the far toe");

        // Monotonic up the ramp, and no metre climbs more than a road could.
        let mut prev = 0.0;
        let mut t = 200.0 - r;
        while t <= 200.0 {
            let h = b.lift_at(t);
            assert!(h >= prev - 1e-9, "the ramp dipped at {t}");
            assert!(h - prev < 0.2, "the ramp climbed {:.3} m in one metre", h - prev);
            prev = h;
            t += 1.0;
        }
    }

    /// The span setting picks how many blocks there are, and the blocks divide
    /// the crossing evenly.
    #[test]
    fn the_span_divides_the_bridge_into_equal_blocks() {
        let mut b = SegmentBridge::new(0, 1, 0.0, 300.0, 8.0);
        b.span = 50.0;
        b.sync_piers();
        assert_eq!(b.interior_pier_count(), 5);
        let stations = b.pier_stations();
        assert_eq!(stations.len(), 5);
        for w in stations.windows(2) {
            assert!((w[1] - w[0] - 50.0).abs() < 1e-9, "{stations:?}");
        }
        // Six equal blocks between the two abutments.
        let blocks = b.blocks();
        assert_eq!(blocks.len(), 6);
        assert_eq!(blocks[0].0, 0.0);
        assert_eq!(blocks[5].1, 300.0);
    }

    /// **Dropping a pier merges its two blocks.** That is what a bridge does to
    /// clear the river underneath it, and it is the control the user has per
    /// block.
    #[test]
    fn dropping_a_pier_merges_two_blocks_into_one_long_span() {
        let mut b = SegmentBridge::new(0, 1, 0.0, 300.0, 8.0);
        b.span = 50.0;
        b.sync_piers();
        let before = b.blocks();
        assert_eq!(before.len(), 6);

        b.piers[2] = false;
        let after = b.blocks();
        assert_eq!(after.len(), 5, "the block was not merged");
        assert_eq!(b.built_piers().len(), 4);
        // The merged block is twice as long as its neighbours.
        let longest = after
            .iter()
            .map(|(a, c)| c - a)
            .fold(0.0f64, f64::max);
        assert!((longest - 100.0).abs() < 1e-6, "{after:?}");
        // …and the deck still runs end to end, with no gap.
        assert_eq!(after.first().unwrap().0, 0.0);
        assert_eq!(after.last().unwrap().1, 300.0);
        for w in after.windows(2) {
            assert_eq!(w[0].1, w[1].0, "a block boundary went missing");
        }
    }

    /// Every pier can be dropped, and the result is a single clear span rather
    /// than a broken list.
    #[test]
    fn a_bridge_with_no_piers_is_one_span() {
        let mut b = SegmentBridge::new(0, 1, 0.0, 120.0, 6.0);
        b.sync_piers();
        b.piers.iter_mut().for_each(|p| *p = false);
        assert!(b.built_piers().is_empty());
        assert_eq!(b.blocks(), vec![(0.0, 120.0)]);
    }

    /// Changing the span re-plans the piers instead of leaving a stale list.
    #[test]
    fn changing_the_span_resizes_the_pier_list() {
        let mut b = SegmentBridge::new(0, 1, 0.0, 400.0, 10.0);
        b.span = 100.0;
        b.sync_piers();
        assert_eq!(b.piers.len(), 3);
        b.span = 50.0;
        b.sync_piers();
        assert_eq!(b.piers.len(), 7);
        // The ones that were there keep their setting.
        b.piers[0] = false;
        b.span = 50.0;
        b.sync_piers();
        assert!(!b.piers[0]);
    }

    /// Span and deck depth scale with the crossing — a 700 m bridge does not
    /// get seventy piers and a 40 m one does not get four in its own width.
    #[test]
    fn piers_and_depth_scale_with_the_crossing() {
        let long = SegmentBridge::new(0, 1, 0.0, 700.0, 20.0);
        assert!((4..=24).contains(&long.interior_pier_count()), "{}", long.interior_pier_count());
        let short = SegmentBridge::new(0, 1, 0.0, 40.0, 5.0);
        assert!(short.interior_pier_count() <= 2, "{}", short.interior_pier_count());
        assert!(long.deck_depth > short.deck_depth);
    }

    /// **A pier is proportioned to what it carries.** A long, tall crossing
    /// gets a stocky column; a short low one gets a slim one. Fixed sizes gave
    /// matchsticks under a motorway viaduct.
    #[test]
    fn pier_size_follows_the_span_and_the_height() {
        let big = SegmentBridge::new(0, 1, 0.0, 400.0, 24.0);
        let small = SegmentBridge::new(0, 1, 0.0, 40.0, 4.0);
        assert!(
            big.pier_width > small.pier_width * 1.5,
            "{} vs {}",
            big.pier_width,
            small.pier_width
        );
        assert!(big.pier_cap > small.pier_cap);
        // …and neither runs away: a pier is never wider than a lane or two.
        for b in [&big, &small] {
            assert!((1.0..=4.5).contains(&b.pier_width), "{}", b.pier_width);
            assert!(b.pier_depth <= b.pier_width, "a pier deeper than it is wide");
        }
    }

    #[test]
    fn only_the_deck_carries_a_fascia_not_the_ramps() {
        let b = SegmentBridge::new(0, 1, 100.0, 200.0, 9.0);
        assert!(b.on_deck(150.0));
        assert!(!b.on_deck(90.0), "the ramp is not deck");
        assert!(b.lift_at(90.0) > 0.0, "…but it is still lifted");
    }

    /// **A tunnel is the same structure with the sign flipped.** The stations,
    /// the ramps and the blocks are identical; the road goes down instead of up
    /// and nothing holds it there, because the ground does.
    #[test]
    fn a_tunnel_descends_and_needs_no_piers() {
        let mut t = SegmentBridge::new(0, 1, 100.0, 300.0, 9.0);
        t.kind = StructureKind::Tunnel;
        t.sync_piers();

        assert!(t.lift_at(200.0) < 0.0, "the tunnel went up: {}", t.lift_at(200.0));
        assert!((t.lift_at(200.0) + 9.0).abs() < 1e-9);
        // The ramps still bring the road down to it and back up again.
        let r = t.approach();
        assert!(t.lift_at(100.0 - r).abs() < 1e-9, "not level at the portal toe");
        assert_eq!(t.lift_at(100.0 - r - 1.0), 0.0);
        // Nothing stands under a tunnel.
        assert!(t.built_piers().is_empty());
        // …but the blocks are still there, so the same per-block control works.
        assert_eq!(t.blocks(), vec![(100.0, 300.0)]);

        // Flip it back and the piers return.
        t.kind = StructureKind::Bridge;
        assert!(!t.built_piers().is_empty());
        assert!(t.lift_at(200.0) > 0.0);
    }

    #[test]
    fn a_bridge_knows_which_segment_it_belongs_to() {
        let b = SegmentBridge::new(3, 7, 0.0, 50.0, 5.0);
        assert!(b.joins(3, 7));
        assert!(b.joins(7, 3));
        assert!(!b.joins(3, 8));
    }
}
