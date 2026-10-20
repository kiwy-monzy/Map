//! The Godot road-generator node model, ported.
//!
//! `mapmap-area`'s [`crate::model::Road`] is a *polyline with a width*: points,
//! lane count, surface, bridges. That is the right shape for drawing a road on a
//! DEM and the wrong shape for everything a road generator does — it has no
//! cross-section, no direction per lane, no notion of two roads meeting at a
//! node that owns the junction, and no way to say "this end of this road has
//! four lanes and that end has six". This module is the other model, ported from
//! `addons/road-generator/nodes` in the Godot road generator (MIT), and it lives
//! alongside `model` rather than replacing it: the polyline road is what the
//! terrain tools cut and bridge, and this is what a *network* is made of.
//!
//! The hierarchy is the addon's, with node paths replaced by arena indices —
//! there is no scene tree here, so a connection is a [`point::GraphId`]:
//!
//! ```text
//! RoadManager                 defaults every container inherits
//! └── RoadContainer           the graph: points, intersections, segments, lanes
//!     ├── RoadPoint           a cross-section at a place (RoadGraphNode)
//!     ├── RoadIntersection    the middle of a junction (RoadGraphNode)
//!     ├── RoadSegment         generated between two connected points
//!     └── RoadLane            generated AI path, one per lane
//! ```
//!
//! `RoadGraphNode` is not a type of its own: it exists in GDScript only so
//! `RoadPoint` and `RoadIntersection` can share a `container` reference and be
//! typed together, and [`point::GraphId`] is that shared reference here.
//!
//! # The rules, in one place
//!
//! The reason to port the node model rather than approximate it is that the
//! addon's *restrictions* are what make a road network stay a road network:
//!
//! * a road point has two ends, and each takes one connection —
//!   [`container::RoadContainer::connect`] refuses a third rather than
//!   overwriting;
//! * a `terminated` point is not an edge, so nothing connects or snaps to it;
//! * an intersection never connects to another intersection;
//! * a connection is a reciprocal pair, and
//!   [`container::RoadContainer::validate_junctions`] clears anything that is
//!   not;
//! * two ends whose lane arrays contradict each other produce **no segment** —
//!   see [`segment::match_lanes`].
//!
//! Each refusal is a [`container::ConnectError`] with a message, so a shell can
//! show the reason rather than leaving the user to infer it from a click that
//! did nothing.
//!
//! # Generation
//!
//! [`wfc`] collapses a tile set into a grid and turns it into a network through
//! the same public API a hand-drawn one uses, so a generated city is one you can
//! then edit.

pub mod bridge;
pub mod container;
pub mod intersection;
pub mod lane;
pub mod manager;
pub mod math;
pub mod point;
pub mod segment;
pub mod wfc;

pub use container::{ConnectError, RoadContainer};
pub use intersection::{BranchError, IntersectionKind, IntersectionSettings, RoadIntersection};
pub use lane::{
    AgentResult, Alignment, LaneChangeDir, LaneDir, LaneType, Marking, MoveDir, PointInit,
    RoadLane, RoadLaneAgent, TrafficUpdate,
};
pub use manager::RoadManager;
pub use point::{GraphId, RoadPoint};
pub use segment::{MatchedLane, RoadSegment, SegVert, SegmentMesh, SurfaceKind};

#[cfg(test)]
mod tests {
    use super::*;

    /// **The end-to-end shape of the thing**: a manager holding a container,
    /// points connected into a road, an intersection with branches, segments
    /// derived from the connections, lanes derived from the segments, and a
    /// mesh out the far end.
    #[test]
    fn a_network_goes_from_manager_to_mesh() {
        let mut manager = RoadManager::new();
        let mut c = RoadContainer::new("main");
        c.generate_ai_lanes = true;

        // A road west→east through a junction, with a spur heading north.
        let a = c.add_point(RoadPoint::new("west", [-200.0, 0.0, 0.0], 0.0));
        let b = c.add_point(RoadPoint::new("mid_w", [-40.0, 0.0, 0.0], 0.0));
        let d = c.add_point(RoadPoint::new("mid_e", [40.0, 0.0, 0.0], 0.0));
        let e = c.add_point(RoadPoint::new("east", [200.0, 0.0, 0.0], 0.0));
        let n = c.add_point(RoadPoint::new(
            "spur",
            [0.0, 40.0, 0.0],
            -std::f64::consts::FRAC_PI_2,
        ));
        let x = c.add_intersection(RoadIntersection::new("cross", [0.0, 0.0, 0.0]));

        c.connect_facing(GraphId::Point(a), GraphId::Point(b)).unwrap();
        c.connect_facing(GraphId::Point(b), GraphId::Intersection(x)).unwrap();
        c.connect_facing(GraphId::Point(d), GraphId::Intersection(x)).unwrap();
        c.connect_facing(GraphId::Point(n), GraphId::Intersection(x)).unwrap();
        c.connect_facing(GraphId::Point(d), GraphId::Point(e)).unwrap();

        assert_eq!(c.intersections[x as usize].branch_count(), 3);
        assert_eq!(c.segments.len(), 2, "west and east approaches");
        assert!(!c.lanes.is_empty());

        manager.add_container(c);
        let mesh = manager.build_mesh();
        assert!(mesh.triangle_count() > 50, "{}", mesh.triangle_count());
        assert_eq!(manager.validate_all(), 0, "the network invalidated itself");

        // The junction pad is in there: flat triangles at the origin.
        let at_origin = mesh
            .verts
            .iter()
            .filter(|v| v.pos[0].abs() < 30.0 && v.pos[1].abs() < 30.0)
            .count();
        assert!(at_origin > 6, "the intersection contributed {at_origin} vertices");
    }

    /// The spur cannot be attached to a second intersection directly — the one
    /// rule the addon states three separate times.
    #[test]
    fn two_intersections_still_need_a_point_between_them() {
        let mut c = RoadContainer::new("main");
        let x = c.add_intersection(RoadIntersection::new("a", [0.0, 0.0, 0.0]));
        let y = c.add_intersection(RoadIntersection::new("b", [100.0, 0.0, 0.0]));
        assert_eq!(
            c.connect_facing(GraphId::Intersection(x), GraphId::Intersection(y)),
            Err(ConnectError::IntersectionToIntersection)
        );
        // With a point in the middle it works.
        let p = c.add_point(RoadPoint::new("link", [50.0, 0.0, 0.0], 0.0));
        c.connect_facing(GraphId::Point(p), GraphId::Intersection(x)).unwrap();
        c.connect_facing(GraphId::Point(p), GraphId::Intersection(y)).unwrap();
        assert!(c.points[p as usize].is_fully_connected());
    }
}
