//! `RoadManager` — the top of the road hierarchy.
//!
//! Ports `road_manager.gd`. It owns containers and supplies the defaults they
//! inherit, which is the whole of the override chain the addon documents:
//!
//! ```text
//! RoadManager (defaults)
//!     ↓ overridden by
//! RoadContainer (this road)
//!     ↓ overridden by
//! RoadPoint (this cross-section)
//! ```
//!
//! Keeping the chain rather than flattening it is what lets "make every road in
//! this scene denser" be one number instead of an edit to every point.

use serde::{Deserialize, Serialize};

use super::container::RoadContainer;
use super::segment::{SegmentMesh, DEFAULT_DENSITY};

/// Top-level manager for all road containers — Godot `RoadManager`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RoadManager {
    pub name: String,
    pub containers: Vec<RoadContainer>,

    // ── road generation ─────────────────────────────────────────────────────
    /// Default loop-cut spacing, metres.
    pub density: f64,
    /// Default underside thickness. `-1` means no underside at all.
    pub underside_thickness: f64,

    // ── collision ───────────────────────────────────────────────────────────
    /// Group name applied to the static bodies a host generates for the road.
    pub collider_group_name: String,
    pub collider_meta_name: String,
    pub collision_layer: u32,
    pub collision_mask: u32,

    // ── lanes and AI ────────────────────────────────────────────────────────
    pub ai_lane_group: String,

    // ── editor ──────────────────────────────────────────────────────────────
    /// Rebuild on every transform or edit.
    pub auto_refresh: bool,
}

impl Default for RoadManager {
    fn default() -> Self {
        Self {
            name: "RoadManager".into(),
            containers: Vec::new(),
            density: DEFAULT_DENSITY,
            underside_thickness: -1.0,
            collider_group_name: String::new(),
            collider_meta_name: String::new(),
            collision_layer: 1,
            collision_mask: 1,
            ai_lane_group: "road_lanes".into(),
            auto_refresh: true,
        }
    }
}

impl RoadManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a container and return its index.
    pub fn add_container(&mut self, c: RoadContainer) -> usize {
        self.containers.push(c);
        self.containers.len() - 1
    }

    pub fn container_count(&self) -> usize {
        self.containers.len()
    }

    pub fn point_count(&self) -> usize {
        self.containers.iter().map(|c| c.points.len()).sum()
    }

    pub fn intersection_count(&self) -> usize {
        self.containers.iter().map(|c| c.intersections.len()).sum()
    }

    pub fn segment_count(&self) -> usize {
        self.containers.iter().map(|c| c.segments.len()).sum()
    }

    pub fn lane_count(&self) -> usize {
        self.containers.iter().map(|c| c.lanes.len()).sum()
    }

    /// Rebuild every container's segments — Godot `rebuild_all_containers`.
    pub fn rebuild_all_containers(&mut self) {
        for c in &mut self.containers {
            c.rebuild_segments();
        }
    }

    /// Drop connections that the other end does not agree with, everywhere.
    /// Returns how many were cleared.
    pub fn validate_all(&mut self) -> usize {
        self.containers.iter_mut().map(|c| c.validate_junctions()).sum()
    }

    /// Whether anything is waiting to be rebuilt.
    pub fn is_dirty(&self) -> bool {
        self.containers.iter().any(|c| c.dirty)
    }

    /// Every container's geometry as one mesh, with the defaults applied.
    pub fn build_mesh(&self) -> SegmentMesh {
        let mut out = SegmentMesh::default();
        for c in &self.containers {
            out.verts
                .extend(c.build_mesh(self.density, self.underside_thickness).verts);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roadgen::point::{GraphId, RoadPoint};

    #[test]
    fn the_manager_counts_what_its_containers_hold() {
        let mut m = RoadManager::new();
        let mut c = RoadContainer::new("a");
        c.add_point(RoadPoint::new("p0", [0.0, 0.0, 0.0], 0.0));
        c.add_point(RoadPoint::new("p1", [100.0, 0.0, 0.0], 0.0));
        c.connect_facing(GraphId::Point(0), GraphId::Point(1)).unwrap();
        m.add_container(c);
        assert_eq!(m.container_count(), 1);
        assert_eq!(m.point_count(), 2);
        assert_eq!(m.segment_count(), 1);
        assert!(!m.build_mesh().is_empty());
    }

    /// **The override chain.** A container with no opinion inherits the
    /// manager's density; one with an opinion keeps it.
    #[test]
    fn a_container_inherits_the_managers_density_until_it_sets_its_own() {
        let mut m = RoadManager::new();
        m.density = 2.0;
        let mut c = RoadContainer::new("a");
        assert_eq!(c.effective_density(m.density), 2.0);
        c.density = 8.0;
        assert_eq!(c.effective_density(m.density), 8.0);
    }

    #[test]
    fn a_point_overrides_the_container_which_overrides_the_manager() {
        let m = RoadManager {
            underside_thickness: 0.5,
            ..Default::default()
        };
        let mut c = RoadContainer::new("a");
        let mut p = RoadPoint::default();
        // Nobody has an opinion but the manager.
        assert_eq!(c.effective_thickness(&p, m.underside_thickness), 0.5);
        c.underside_thickness = 1.0;
        assert_eq!(c.effective_thickness(&p, m.underside_thickness), 1.0);
        p.underside_thickness = 0.25;
        assert_eq!(c.effective_thickness(&p, m.underside_thickness), 0.25);
    }
}
