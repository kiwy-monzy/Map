//! The Dar es Salaam demo network — the same roads + extradosed bridge the
//! engine demo shows, shared so the scene builder and WHYLIA can render the
//! identical data. Coordinates are local metres around the Dar origin
//! (-6.7924, 39.2083).

use crate::model::{Bridge, BridgeType, PylonStyle, Road, RoadSurface};

/// A small demonstrative road network centred on the map origin, plus one road
/// carrying an extradosed bridge — visible from ~1.5 km up over the Dar
/// basemap.
pub fn dar_roads() -> Vec<Road> {
    let mut roads = Vec::new();

    // Main east-west boulevard, 4 lanes.
    let mut a = Road::with_points(
        vec![[-1600.0, -350.0], [-200.0, -350.0], [1600.0, -100.0]],
        20.0,
    );
    a.lane_count = 4;
    roads.push(a);

    // North-south avenue, 2 lanes, concrete.
    let mut b = Road::with_points(vec![[150.0, -1500.0], [150.0, 1500.0]], 13.0);
    b.lane_count = 2;
    b.surface = RoadSurface::Concrete;
    roads.push(b);

    // A gravel side street (no markings).
    let mut c = Road::with_points(vec![[-1300.0, 250.0], [-500.0, 1050.0]], 9.0);
    c.lane_count = 2;
    c.surface = RoadSurface::Gravel;
    roads.push(c);

    // A road crossing "water" on an elevated extradosed bridge (like Dar's
    // Kigamboni/Nyerere bridge): straight span with the deck lifted, pylons +
    // stay cables + support pillars.
    let mut d = Road::with_points(vec![[-1700.0, 650.0], [1700.0, 650.0]], 22.0);
    d.lane_count = 4;
    let len = 3400.0;
    let mut br = Bridge::new(len * 0.22, len * 0.78);
    br.height = 18.0;
    br.deck_start = 15.0;
    br.deck_end = 15.0;
    br.flat = true;
    br.bridge_type = BridgeType::Extradosed;
    br.pylon_style = PylonStyle::AFrame;
    br.pylon_count = 3;
    br.pylon_height = 30.0;
    br.cable_count_per_side = 9;
    d.bridges.push(br);
    roads.push(d);

    roads
}
