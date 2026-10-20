//! The Sinza ward demo scene — Dar es Salaam, Tanzania.
//!
//! Sinza sits in Kinondoni at about (-6.777, 39.211). The demo scene draws the
//! ward's road pattern on the mercator ground plane (Shekilango Road east–west
//! through the middle, New Bagamoyo Road along the east, the Mwenge–Kibaha
//! feeder streets between), lays a commuter-rail line, carries one collector
//! over the Msimbazi valley on an extradosed bridge — the little cousin of
//! Dar's Nyerere/Kigamboni crossing — and traces three cadastral property
//! lines around the blocks, all ready to be compared against the extracted
//! buildings from the vector tiles.

use crate::mercator;
use crate::model::{Bridge, BridgeType, PylonStyle, Road, RoadSurface, WayKind};
use crate::parcel::Parcel;
use crate::scene::MapScene;

/// Sinza ward centre.
pub const SINZA_LAT: f64 = -6.7766;
pub const SINZA_LON: f64 = 39.2113;

/// The z15 tile Sinza falls in.
pub const SINZA_TILE: (i32, i32) = (19953, 17002);

/// The 3×3 z15 tile block around the ward — the extraction window.
pub fn sinza_tile_range() -> (i32, i32, i32, i32) {
    let (x, y) = SINZA_TILE;
    (x - 1, y - 1, x + 1, y + 1)
}

/// Build the full demo scene (drawn ways + parcels; extraction is fetched
/// separately by the demo CLI / app).
pub fn sinza_demo_scene() -> MapScene {
    let mut scene = MapScene::new("Sinza Ward — Dar es Salaam", SINZA_LAT, SINZA_LON);

    // ── Shekilango Road — the ward spine, east–west, 4 lanes ────────────
    let mut shekilango = Road::with_points(
        vec![[-1200.0, -120.0], [-350.0, -160.0], [500.0, -190.0], [1400.0, -260.0]],
        18.0,
    );
    shekilango.lane_count = 4;
    shekilango.median = 1.5;
    shekilango.surface = RoadSurface::Asphalt;
    scene.roads.push(shekilango);

    // ── New Bagamoyo Road — along the east side, dual carriageway ───────
    let mut bagamoyo = Road::with_points(
        vec![[1180.0, -1400.0], [1260.0, -300.0], [1310.0, 500.0], [1420.0, 1500.0]],
        24.0,
    );
    bagamoyo.lane_count = 4;
    bagamoyo.median = 3.0;
    scene.roads.push(bagamoyo);

    // ── Mwambao / Kigogo feeder — north–south concrete ──────────────────
    let mut feeder = Road::with_points(
        vec![[-140.0, -1100.0], [-90.0, -100.0], [-60.0, 700.0], [-120.0, 1250.0]],
        12.0,
    );
    feeder.lane_count = 2;
    feeder.surface = RoadSurface::Concrete;
    scene.roads.push(feeder);

    // ── Sinza A / B residential streets — gravel & pavement ─────────────
    let mut street_a = Road::with_points(
        vec![[-980.0, 180.0], [-450.0, 260.0], [80.0, 320.0]],
        8.0,
    );
    street_a.lane_count = 2;
    street_a.surface = RoadSurface::Gravel;
    scene.roads.push(street_a);

    let mut street_b = Road::with_points(
        vec![[240.0, -800.0], [300.0, -260.0], [360.0, 180.0]],
        7.0,
    );
    street_b.lane_count = 2;
    street_b.surface = RoadSurface::Pavement;
    scene.roads.push(street_b);

    // ── the collector crossing the Msimbazi valley on a bridge ──────────
    // South of Sinza the ground falls into the Msimbazi valley; the collector
    // crosses it on an extradosed bridge — pylons, stay cables, piers, ramps.
    let mut valley_road = Road::with_points(
        vec![[-700.0, -1650.0], [-250.0, -1520.0], [300.0, -1500.0], [900.0, -1560.0]],
        16.0,
    );
    valley_road.lane_count = 4;
    let len = crate::geom::length(&valley_road.points);
    let mut br = Bridge::new(len * 0.18, len * 0.80);
    br.height = 18.0;
    br.deck_start = 14.0;
    br.deck_end = 14.0;
    br.flat = true;
    br.bridge_type = BridgeType::Extradosed;
    br.pylon_style = PylonStyle::AFrame;
    br.pylon_count = 2;
    br.pylon_height = 30.0;
    br.cable_count_per_side = 9;
    br.lighting = true;
    valley_road.bridges.push(br);
    scene.roads.push(valley_road);

    // ── the SGR feeder railway — a way whose lanes are rails ────────────
    let mut railway = Road::with_points(
        vec![[-1500.0, 620.0], [-700.0, 560.0], [200.0, 600.0], [1100.0, 520.0], [1550.0, 470.0]],
        6.5,
    );
    railway.lane_count = 1;
    railway.kind = WayKind::Railway;
    railway.surface = RoadSurface::Gravel;
    railway.show_arrows = false;
    railway.edge_lines = false;
    scene.roads.push(railway);

    // ── cadastral property lines around three blocks ────────────────────
    let mut block_a = Parcel::new(
        vec![
            [-620.0, -60.0],
            [-140.0, -90.0],
            [-120.0, 240.0],
            [-600.0, 210.0],
        ],
        "Sinza A — Plot Block 12",
    );
    block_a.reference = "LR-4271 Sec A".to_string();
    scene.parcels.push(block_a);

    let mut block_b = Parcel::new(
        vec![
            [380.0, -110.0],
            [820.0, -140.0],
            [860.0, 200.0],
            [400.0, 230.0],
        ],
        "Sinza B — Commercial Block",
    );
    block_b.reference = "LR-4272 Sec B".to_string();
    block_b.color = [230, 140, 40];
    scene.parcels.push(block_b);

    let mut block_c = Parcel::new(
        vec![
            [-260.0, -980.0],
            [220.0, -1010.0],
            [250.0, -560.0],
            [-230.0, -540.0],
        ],
        "Sinza C — Residential Plots",
    );
    block_c.reference = "LR-4280 Sec C".to_string();
    block_c.color = [60, 160, 110];
    scene.parcels.push(block_c);

    // ── a drawn green ground cover (Sinza recreation ground) ────────────
    scene.ground.push(crate::ground::GroundArea::new(
        vec![
            [-1020.0, 620.0],
            [-520.0, 660.0],
            [-540.0, 1020.0],
            [-1040.0, 980.0],
        ],
        crate::ground::GroundCover::Grass,
    ));

    scene
}

/// The lat/lon → world transform bound to this scene's origin.
pub fn sinza_world(lat: f64, lon: f64) -> [f64; 2] {
    let (x, y) = mercator::geo_to_world(lat, lon, SINZA_LAT, SINZA_LON);
    [x, y]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_scene_is_coherent() {
        let scene = sinza_demo_scene();
        assert_eq!(scene.roads.len(), 7);
        assert_eq!(scene.parcels.len(), 3);
        // the bridge road has exactly one bridge
        let bridge_road = scene.roads.iter().find(|r| !r.bridges.is_empty()).unwrap();
        assert!(bridge_road.is_rail() == false);
        let rail = scene.roads.iter().find(|r| r.is_rail()).unwrap();
        assert!(rail.bridges.is_empty());
        // parcels are valid and reasonably sized (>1000 m²)
        for p in &scene.parcels {
            assert!(p.is_valid());
            assert!(p.area_abs() > 10_000.0, "{} area {}", p.label, p.area_abs());
        }
        // tile sanity
        let (x0, y0, x1, y1) = sinza_tile_range();
        assert_eq!((x1 - x0 + 1) * (y1 - y0 + 1), 9);
    }
}
