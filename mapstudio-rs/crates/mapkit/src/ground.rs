//! **Ground cover drawn as an area** — water, vegetation, land.
//!
//! The DEM viewer already *has* water and vegetation: they arrive as land-cover
//! polygons in `land.mapdata` and are meshed by the loader. But they arrive
//! read-only. There was no way to say "there is a lake here" over ground the
//! data does not cover, no way to plant a stand of trees beside a new road, and
//! no way to draw the compound, the field or the beach that every site plan
//! has — the area tools could draw a road, a bridge, a wall and an item, and
//! then stopped at the ground itself.
//!
//! A [`GroundArea`] is that: a closed plan polygon plus what it is made of. It
//! is deliberately the same shape as the land-cover polygons the loader reads,
//! so the two render through one path and a drawn lake looks like a surveyed
//! one.
//!
//! # Water is flat, land is not
//!
//! [`GroundCover::is_water`] is not decoration. Everything else is *draped* —
//! every vertex takes the terrain height under it, so a lawn follows the hill
//! it is on. Water cannot: a lake that follows the terrain is a sheet of blue
//! poured down a hillside. A water area is laid at **one** height for the whole
//! polygon (see [`GroundArea::water_level`]), which is what a water surface is.

use serde::{Deserialize, Serialize};

/// What a piece of ground is made of.
///
/// The list is the land-cover kinds `mapdata` actually carries, plus the two
/// hard surfaces a site plan needs. Anything paved with *lanes* on it is a
/// road — see [`crate::model::Road`] — not a ground area.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GroundCover {
    /// Lake, river, bay, pond. Laid flat — see the module note.
    Water,
    /// Woodland and forest: scattered trees over the ground under them.
    Vegetation,
    /// Open green: grass, meadow, park, lawn.
    #[default]
    Grass,
    /// Bare earth — a field, a compound, a graded plot.
    Bare,
    /// Sand: a beach, a dune, a pit.
    Sand,
    /// Rock and stone.
    Rock,
    /// Hard standing: a car park, a yard, a plaza.
    Paved,
}

impl GroundCover {
    pub const ALL: [GroundCover; 7] = [
        GroundCover::Water,
        GroundCover::Vegetation,
        GroundCover::Grass,
        GroundCover::Bare,
        GroundCover::Sand,
        GroundCover::Rock,
        GroundCover::Paved,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GroundCover::Water => "Water",
            GroundCover::Vegetation => "Vegetation",
            GroundCover::Grass => "Grass",
            GroundCover::Bare => "Bare earth",
            GroundCover::Sand => "Sand",
            GroundCover::Rock => "Rock",
            GroundCover::Paved => "Paved",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            GroundCover::Water => "🌊",
            GroundCover::Vegetation => "🌲",
            GroundCover::Grass => "🌱",
            GroundCover::Bare => "🟫",
            GroundCover::Sand => "🏖",
            GroundCover::Rock => "🪨",
            GroundCover::Paved => "⬜",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            GroundCover::Water => {
                "A lake, river or pond. Laid flat at one level for the whole area — \
                 water that followed the terrain would be a sheet of blue poured down \
                 the hillside."
            }
            GroundCover::Vegetation => {
                "Woodland: trees scattered over the ground inside the area, on the \
                 terrain rather than on a slab of green paint."
            }
            GroundCover::Grass => "Open green — a park, a meadow, a lawn.",
            GroundCover::Bare => "Bare earth: a field, a compound, a graded plot.",
            GroundCover::Sand => "Sand — a beach, a dune, a pit.",
            GroundCover::Rock => "Rock and stone.",
            GroundCover::Paved => "Hard standing: a car park, a yard, a plaza.",
        }
    }

    /// Whether this cover is a water surface — see the module note.
    pub fn is_water(self) -> bool {
        matches!(self, GroundCover::Water)
    }

    /// Whether trees are scattered over the area as well as colouring it.
    pub fn has_trees(self) -> bool {
        matches!(self, GroundCover::Vegetation)
    }

    /// Base colour, sRGB bytes (2D plan).
    ///
    /// Matched to the loader's land-cover palette so a drawn lake and a
    /// surveyed one are the same blue.
    pub fn color_rgb(self) -> [u8; 3] {
        match self {
            GroundCover::Water => [64, 122, 176],
            GroundCover::Vegetation => [58, 96, 52],
            GroundCover::Grass => [116, 158, 88],
            GroundCover::Bare => [150, 126, 96],
            GroundCover::Sand => [214, 196, 148],
            GroundCover::Rock => [128, 126, 122],
            GroundCover::Paved => [146, 146, 144],
        }
    }

    /// Base colour, linear RGBA (3D).
    pub fn color_linear(self) -> [f32; 4] {
        let c = self.color_rgb();
        let l = |v: u8| (v as f32 / 255.0).powf(2.2);
        [l(c[0]), l(c[1]), l(c[2]), 1.0]
    }
}

/// A closed area of ground, in the scene's local metre grid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroundArea {
    pub id: String,
    pub name: String,
    /// The outline, plan only. Not closed explicitly — the last point joins the
    /// first, the same convention the land-cover polygons use.
    pub points: Vec<[f64; 2]>,
    pub cover: GroundCover,
    /// Height offset, metres. For land covers it lifts the surface off the
    /// terrain (a raised bed, a platform); for water it is measured from the
    /// *lowest* ground inside the outline — see [`Self::water_level`].
    #[serde(default)]
    pub offset: f64,
}

impl GroundArea {
    pub fn new(points: Vec<[f64; 2]>, cover: GroundCover) -> Self {
        Self {
            id: crate::model::new_id("ground"),
            name: cover.label().to_string(),
            points,
            cover,
            offset: 0.0,
        }
    }

    /// Whether the outline can be filled at all.
    pub fn is_valid(&self) -> bool {
        self.points.len() >= 3
    }

    /// Plan area, square metres. Sign-free — the shoelace is taken absolute, so
    /// a polygon wound either way reports the same size.
    pub fn area(&self) -> f64 {
        if self.points.len() < 3 {
            return 0.0;
        }
        let mut acc = 0.0;
        for i in 0..self.points.len() {
            let a = self.points[i];
            let b = self.points[(i + 1) % self.points.len()];
            acc += a[0] * b[1] - b[0] * a[1];
        }
        (acc * 0.5).abs()
    }

    /// Perimeter, metres.
    pub fn perimeter(&self) -> f64 {
        if self.points.len() < 2 {
            return 0.0;
        }
        let mut acc = 0.0;
        for i in 0..self.points.len() {
            let a = self.points[i];
            let b = self.points[(i + 1) % self.points.len()];
            acc += ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        }
        acc
    }

    /// Plan centroid — the average of the vertices, which is enough to label
    /// and to pick with.
    pub fn centre(&self) -> [f64; 2] {
        if self.points.is_empty() {
            return [0.0, 0.0];
        }
        let n = self.points.len() as f64;
        let sx: f64 = self.points.iter().map(|p| p[0]).sum();
        let sy: f64 = self.points.iter().map(|p| p[1]).sum();
        [sx / n, sy / n]
    }

    /// Axis-aligned bounds, `[x0, y0, x1, y1]`.
    pub fn bbox(&self) -> [f64; 4] {
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for p in &self.points {
            b[0] = b[0].min(p[0]);
            b[1] = b[1].min(p[1]);
            b[2] = b[2].max(p[0]);
            b[3] = b[3].max(p[1]);
        }
        if self.points.is_empty() {
            return [0.0; 4];
        }
        b
    }

    /// Is this plan point inside the outline? Even-odd crossing count.
    pub fn contains(&self, p: [f64; 2]) -> bool {
        let n = self.points.len();
        if n < 3 {
            return false;
        }
        let mut inside = false;
        let mut j = n - 1;
        for i in 0..n {
            let (a, b) = (self.points[i], self.points[j]);
            if (a[1] > p[1]) != (b[1] > p[1]) {
                let t = (p[1] - a[1]) / (b[1] - a[1]);
                if p[0] < a[0] + t * (b[0] - a[0]) {
                    inside = !inside;
                }
            }
            j = i;
        }
        inside
    }

    /// **The single height a water area is laid at.**
    ///
    /// The lowest ground the outline touches, plus [`Self::offset`]. Taking the
    /// *lowest* rather than the average is what makes a lake read as a lake:
    /// against the average, every bank below it is flooded and every bank above
    /// it stands in a moat, whereas from the low point the water fills the
    /// hollow and the ground rises out of it — which is where a shoreline comes
    /// from.
    ///
    /// Returns `None` for a cover that is not water, because nothing else is
    /// laid flat.
    pub fn water_level(&self, ground: &dyn Fn(f32, f32) -> f32) -> Option<f64> {
        if !self.cover.is_water() || !self.is_valid() {
            return None;
        }
        let mut lo = f32::MAX;
        for p in &self.points {
            lo = lo.min(ground(p[0] as f32, p[1] as f32));
        }
        // The rim is not the bottom: a hollow dips below every point on its
        // edge, so the middle is sampled too. A coarse 5×5 is enough to catch
        // the basin without turning a UI redraw into a terrain scan.
        let [x0, y0, x1, y1] = self.bbox();
        for iy in 0..5 {
            for ix in 0..5 {
                let x = x0 + (x1 - x0) * (ix as f64 + 0.5) / 5.0;
                let y = y0 + (y1 - y0) * (iy as f64 + 0.5) / 5.0;
                if self.contains([x, y]) {
                    lo = lo.min(ground(x as f32, y as f32));
                }
            }
        }
        (lo != f32::MAX).then(|| lo as f64 + self.offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(n: f64) -> GroundArea {
        GroundArea::new(
            vec![[0.0, 0.0], [n, 0.0], [n, n], [0.0, n]],
            GroundCover::Grass,
        )
    }

    #[test]
    fn a_square_reports_its_own_area_and_perimeter() {
        let g = square(100.0);
        assert_eq!(g.area(), 10_000.0);
        assert_eq!(g.perimeter(), 400.0);
        assert_eq!(g.centre(), [50.0, 50.0]);
    }

    /// Winding is an accident of which way the user clicked round the shape,
    /// and it must not decide whether the area has a size.
    #[test]
    fn winding_does_not_change_the_area() {
        let mut g = square(50.0);
        let a = g.area();
        g.points.reverse();
        assert_eq!(g.area(), a);
    }

    #[test]
    fn two_points_are_not_an_area() {
        let g = GroundArea::new(vec![[0.0, 0.0], [10.0, 0.0]], GroundCover::Water);
        assert!(!g.is_valid());
        assert_eq!(g.area(), 0.0);
        assert!(!g.contains([5.0, 0.0]));
    }

    #[test]
    fn inside_and_outside_are_told_apart() {
        let g = square(100.0);
        assert!(g.contains([50.0, 50.0]));
        assert!(!g.contains([150.0, 50.0]));
        assert!(!g.contains([-1.0, -1.0]));
    }

    /// An L keeps the notch out: a bbox test would swallow it, which is the
    /// bug that put trees in the corner of every reserve.
    #[test]
    fn a_concave_outline_excludes_its_notch() {
        let g = GroundArea::new(
            vec![
                [0.0, 0.0],
                [100.0, 0.0],
                [100.0, 40.0],
                [40.0, 40.0],
                [40.0, 100.0],
                [0.0, 100.0],
            ],
            GroundCover::Vegetation,
        );
        assert!(g.contains([20.0, 20.0]));
        assert!(g.contains([80.0, 20.0]));
        assert!(!g.contains([80.0, 80.0]), "the notch is outside the L");
    }

    /// **Water fills the hollow.** Against the average height half the lake is
    /// buried and half floats; against the lowest ground the shoreline is where
    /// the terrain rises out of it.
    #[test]
    fn water_is_laid_at_the_lowest_ground_it_touches() {
        let mut g = square(100.0);
        g.cover = GroundCover::Water;
        // A slope from 0 m at the west to 100 m at the east.
        let slope = |x: f32, _y: f32| x;
        assert_eq!(g.water_level(&slope), Some(0.0));

        // The offset raises the water line off that floor.
        g.offset = 2.5;
        assert_eq!(g.water_level(&slope), Some(2.5));
    }

    /// A basin dips below every point on its rim, so sampling the outline alone
    /// would float the water over the bottom of the lake.
    #[test]
    fn water_finds_a_hollow_the_outline_does_not_touch() {
        let mut g = square(100.0);
        g.cover = GroundCover::Water;
        let basin = |x: f32, y: f32| {
            if (30.0..70.0).contains(&x) && (30.0..70.0).contains(&y) {
                -20.0
            } else {
                5.0
            }
        };
        assert_eq!(g.water_level(&basin), Some(-20.0));
    }

    #[test]
    fn only_water_has_a_level() {
        let g = square(10.0);
        assert!(g.water_level(&|_, _| 0.0).is_none());
        assert!(!g.cover.is_water());
        assert!(GroundCover::Vegetation.has_trees());
    }

    #[test]
    fn a_ground_area_round_trips_through_json() {
        let mut g = square(80.0);
        g.cover = GroundCover::Sand;
        g.offset = 1.5;
        let s = serde_json::to_string(&g).expect("serialize");
        let back: GroundArea = serde_json::from_str(&s).expect("deserialize");
        assert_eq!(back, g);
    }

    /// Scenes written before ground areas gained an offset must still load.
    #[test]
    fn an_area_saved_without_an_offset_still_loads() {
        let json = r#"{"id":"g1","name":"Lake","points":[[0,0],[10,0],[10,10]],"cover":"water"}"#;
        let g: GroundArea = serde_json::from_str(json).expect("deserialize");
        assert_eq!(g.offset, 0.0);
        assert!(g.is_valid());
    }
}
