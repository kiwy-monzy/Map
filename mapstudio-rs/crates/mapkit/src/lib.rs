//! MapMap area kit — the one shared "roads + bridges" library.
//!
//! Three apps draw the same road/bridge content with three incompatible egui
//! stacks (mapmap-scene on egui 0.34, mapmap-engine-demo on Egregoria's egui
//! fork, WHYLIA on egui 0.33), so everything here is UI-framework free:
//!
//! * [`model`] — the serialisable road / bridge data types (the former
//!   `mapmap-scene/src/scene.rs` road block, previously re-ported by hand into
//!   the engine demo).
//! * [`building`] — the aedifex building model: site → building → level →
//!   walls, slabs, openings and placed items. Same story as `model`: it was
//!   written inside the scene builder's binary, where the two apps that draw
//!   the same walls through the same renderer could not reach it.
//! * [`toolbar`] — the drawing toolbar described *as data* (icons, labels,
//!   tips), so each shell renders the same buttons with its own egui.
//! * [`ground`] — **ground cover as an area**: water, vegetation, land. The
//!   land-cover polygons a viewer loads are read-only; this is the same shape,
//!   drawable. Water is laid flat and everything else is draped, which is the
//!   whole difference between a lake and blue paint down a hillside.
//! * [`geom`] — centre-line math shared by the 2D plans and the 3D mesh
//!   builders (lengths, stations, lateral offsets, outlines, bridge lift).
//! * [`profile`] — a road's *vertical* alignment: the grade-limited height
//!   profile along the centre line, and the spans where the ground falls away
//!   faster than a road can follow. Ported from Egregoria's `heightfinder`.
//! * [`junction`] — where roads meet: the interface each road stops short by,
//!   and the filleted pad that fills the gap. Ported from Egregoria's
//!   `Intersection::update_interface_radius` and `intersection_mesh`.
//! * [`roadgen`] — the **Godot road-generator node model**, ported: manager,
//!   container, road point, intersection, segment, lane and lane agent, plus a
//!   wave-function-collapse generator that builds a network through the same
//!   API. [`model`] is a polyline with a width, which is what the terrain tools
//!   cut and bridge; `roadgen` is what a *network* is made of — a cross-section
//!   per node, a direction per lane, junctions that own their ground, and the
//!   connection restrictions that keep the graph a road graph.
//! * [`sample`] — the Dar es Salaam demo network (roads + the extradosed
//!   bridge), so the demo, the scene builder and WHYLIA can show the same data.
//!
//! Map layer (new in 0.2 — the mercator / extraction half):
//!
//! * [`mercator`] — Web-Mercator tile math and the lat/lon ↔ local-metres
//!   transform every layer shares, so a raster tile, an extracted building and
//!   a drawn property line all land on one ground plane.
//! * [`tiles`] — shiftable raster map tiles (OSM / Mapbox streets / satellite)
//!   with a disk cache: the background the property lines are traced over.
//! * [`mvt`] — Mapbox Vector Tile decoding: buildings (with heights), roads
//!   (with class / name / structure), water and land cover polygons pulled out
//!   of `mapbox-streets-v8` tiles. This is the mapbox-3d-builder extraction
//!   path, folded into the kit.
//! * [`parcel`] — property lines: closed parcel boundaries traced on the map
//!   reference, with owner / label / colour, ready for cadastral overlay.
//! * [`scene`] — the map scene that ties all of it together, serialisable and
//!   GeoJSON-exportable.
//! * [`sinza`] — the Sinza ward (Dar es Salaam) demo scene.

pub mod building;
pub mod draw;
pub mod geom;
pub mod ground;
pub mod junction;
pub mod mercator;
pub mod model;
pub mod mvt;
pub mod parcel;
pub mod profile;
pub mod roadgen;
pub mod scene;
pub mod sinza;
pub mod sample;
pub mod tiles;
pub mod toolbar;
