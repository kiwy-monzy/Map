//! Load OSM PBF into in-memory features + R-tree spatial index.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::{Context, Result};
use osmpbf::{Element, ElementReader, RelMemberType};
use rstar::{RTree, RTreeObject, AABB};

use crate::palette::Palette;
use crate::style::RoadClass;

pub type Coords = Vec<(f64, f64)>; // lon, lat

#[derive(Clone, Debug)]
pub struct LineFeature {
    pub coords: Coords,
    pub class: FeatureClass,
}

#[derive(Clone, Debug)]
pub enum FeatureClass {
    Road {
        road: RoadClass,
        name: Option<String>,
        bridge: bool,
        tunnel: bool,
        oneway: bool,
    },
    Railway {
        kind: &'static str,
        name: Option<String>,
    },
    Waterway {
        kind: &'static str,
        name: Option<String>,
    },
    Boundary {
        level: u8,
        admin_level: u8,
    },
}

#[derive(Clone, Debug)]
pub struct AreaFeature {
    pub outer: Coords,
    pub color: u32,
    pub kind: AreaKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaKind {
    Landcover,
    Water,
    Building,
}

#[derive(Clone, Debug)]
pub struct LabelFeature {
    pub lon: f64,
    pub lat: f64,
    pub name: String,
    pub rank: u8,
}

pub struct MapData {
    pub lines: Vec<LineFeature>,
    pub areas: Vec<AreaFeature>,
    pub labels: Vec<LabelFeature>,
    line_index: RTree<IndexedLine>,
    area_index: RTree<IndexedArea>,
    label_index: RTree<IndexedLabel>,
}

struct IndexedLine {
    idx: usize,
    env: AABB<[f64; 2]>,
    min_zoom: u8,
}
struct IndexedArea {
    idx: usize,
    env: AABB<[f64; 2]>,
    min_zoom: u8,
}
struct IndexedLabel {
    idx: usize,
    env: AABB<[f64; 2]>,
    min_zoom: u8,
}

impl RTreeObject for IndexedLine {
    type Envelope = AABB<[f64; 2]>;
    fn envelope(&self) -> Self::Envelope {
        self.env
    }
}
impl RTreeObject for IndexedArea {
    type Envelope = AABB<[f64; 2]>;
    fn envelope(&self) -> Self::Envelope {
        self.env
    }
}
impl RTreeObject for IndexedLabel {
    type Envelope = AABB<[f64; 2]>;
    fn envelope(&self) -> Self::Envelope {
        self.env
    }
}

fn env_of(coords: &Coords) -> AABB<[f64; 2]> {
    if coords.is_empty() {
        return AABB::from_corners([0.0, 0.0], [0.0, 0.0]);
    }
    let mut minx = f64::MAX;
    let mut miny = f64::MAX;
    let mut maxx = f64::MIN;
    let mut maxy = f64::MIN;
    for &(x, y) in coords {
        minx = minx.min(x);
        miny = miny.min(y);
        maxx = maxx.max(x);
        maxy = maxy.max(y);
    }
    AABB::from_corners([minx, miny], [maxx, maxy])
}

type TagMap<'a> = HashMap<&'a str, &'a str>;

fn collect_tags<'a, I>(iter: I) -> TagMap<'a>
where
    I: Iterator<Item = (&'a str, &'a str)>,
{
    iter.collect()
}

fn is_closed(coords: &Coords) -> bool {
    coords.len() >= 4
        && (coords[0].0 - coords[coords.len() - 1].0).abs() < 1e-9
        && (coords[0].1 - coords[coords.len() - 1].1).abs() < 1e-9
}

fn way_interesting(tags: &TagMap) -> bool {
    let g = |k: &str| tags.get(k).copied();
    if let Some(b) = g("building") {
        if b != "no" {
            return true;
        }
    }
    if let Some(hw) = g("highway") {
        if hw != "proposed" && hw != "construction" && hw != "raceway" {
            if RoadClass::from_tags(hw, |k| g(k)).is_some() {
                return true;
            }
        }
    }
    if let Some(rw) = g("railway") {
        if matches!(
            rw,
            "rail" | "subway" | "light_rail" | "tram" | "narrow_gauge" | "monorail"
        ) {
            return true;
        }
    }
    if let Some(ww) = g("waterway") {
        if matches!(
            ww,
            "river" | "stream" | "canal" | "drain" | "ditch" | "riverbank" | "dock"
        ) {
            return true;
        }
    }
    if g("natural") == Some("water") || g("natural") == Some("wood") {
        return true;
    }
    if let Some(lu) = g("landuse") {
        if !lu.is_empty() {
            return true;
        }
    }
    if let Some(le) = g("leisure") {
        if matches!(
            le,
            "park" | "garden" | "pitch" | "track" | "golf_course" | "stadium" | "playground"
        ) {
            return true;
        }
    }
    if let Some(a) = g("amenity") {
        if matches!(
            a,
            "grave_yard" | "place_of_worship" | "parking" | "hospital" | "school" | "university"
        ) {
            return true;
        }
    }
    if let Some(t) = g("tourism") {
        if matches!(t, "camp_site" | "attraction" | "museum" | "hotel") {
            return true;
        }
    }
    if g("aeroway") == Some("runway") || g("aeroway") == Some("taxiway") {
        return true;
    }
    if g("boundary") == Some("administrative") {
        return true;
    }
    false
}

fn place_rank(place: &str) -> Option<u8> {
    Some(match place {
        "country" | "state" => 0,
        "city" => 1,
        "town" => 3,
        "suburb" | "municipality" => 5,
        "village" => 6,
        "quarter" | "neighbourhood" => 8,
        "hamlet" => 9,
        "isolated_dwelling" | "locality" => 11,
        _ => return None,
    })
}

fn label_min_zoom(rank: u8) -> u8 {
    match rank {
        0 => 2,
        1 => 5,
        3 => 9,
        4 => 12,  // motorway names
        5 => 11,  // suburb
        6 => 12,  // village
        7 => 13,  // trunk names
        8 => 14,  // neighbourhood
        9 => 13,  // hamlet
        10 => 14, // primary names
        11 => 15, // locality
        12 => 15, // secondary names
        13 => 15, // tertiary names
        14 => 13, // waterway names
        15 => 16, // minor road names
        _ => 16,
    }
}

fn boundary_level(al: u8) -> u8 {
    match al {
        2 => 4,
        3..=4 => 4,
        5..=6 => 8,
        7..=8 => 10,
        _ => 12,
    }
}

struct MpRelation {
    /// Owned tag pairs (k, v) as static-leaked strings for load lifetime
    tags: Vec<(&'static str, &'static str)>,
    outer_ways: Vec<i64>,
    admin_level: Option<u8>,
    is_admin: bool,
}

fn leak_pair(k: &str, v: &str) -> (&'static str, &'static str) {
    (
        Box::leak(k.to_string().into_boxed_str()),
        Box::leak(v.to_string().into_boxed_str()),
    )
}

pub fn load_pbf<P: AsRef<Path>>(path: P, palette: &Palette) -> Result<MapData> {
    let path = path.as_ref();

    // ---- pass 0: relations ----
    tracing::info!("pass 0: relations (multipolygon + admin)");
    let mut mps: HashMap<i64, MpRelation> = HashMap::new();
    let mut admin_way_level: HashMap<i64, u8> = HashMap::new();
    {
        let reader: ElementReader<_> = ElementReader::from_path(path).context("open pbf p0")?;
        reader
            .for_each(|element| {
                if let Element::Relation(rel) = element {
                    let tags = collect_tags(rel.tags());
                    let rtype = tags.get("type").copied();
                    if rtype != Some("multipolygon") && rtype != Some("boundary") {
                        return;
                    }
                    let mut outer_ways = Vec::new();
                    for m in rel.members() {
                        let outer = m.role().map(|r| r == "outer").unwrap_or(false);
                        if outer && m.member_type == RelMemberType::Way {
                            outer_ways.push(m.member_id);
                        }
                    }
                    if outer_ways.is_empty() {
                        return;
                    }
                    let admin_level = tags
                        .get("admin_level")
                        .and_then(|s| s.parse::<u8>().ok());
                    let is_admin = tags.get("boundary") == Some(&"administrative");
                    let mut keep_tags = Vec::new();
                    for k in [
                        "natural",
                        "landuse",
                        "leisure",
                        "amenity",
                        "waterway",
                        "name",
                        "boundary",
                        "admin_level",
                    ] {
                        if let Some(v) = tags.get(k) {
                            keep_tags.push(leak_pair(k, v));
                        }
                    }
                    let has_fill = keep_tags.iter().any(|(k, _)| {
                        matches!(*k, "natural" | "landuse" | "leisure" | "amenity" | "waterway")
                    });
                    if is_admin {
                        if let Some(al) = admin_level {
                            for id in &outer_ways {
                                admin_way_level.insert(*id, al);
                            }
                        }
                    }
                    if has_fill || is_admin {
                        mps.insert(
                            rel.id(),
                            MpRelation {
                                tags: keep_tags,
                                outer_ways,
                                admin_level,
                                is_admin,
                            },
                        );
                    }
                }
            })
            .context("read pbf p0")?;
    }
    tracing::info!(mps = mps.len(), admin_ways = admin_way_level.len(), "relations");

    let extra_ways: HashSet<i64> = mps
        .values()
        .flat_map(|m| m.outer_ways.iter().copied())
        .chain(admin_way_level.keys().copied())
        .collect();

    // ---- pass 1: needed node ids ----
    tracing::info!("pass 1: collecting way node ids");
    let needed: HashSet<i64> = {
        let reader: ElementReader<_> = ElementReader::from_path(path).context("open pbf p1")?;
        let mut needed: HashSet<i64> = HashSet::with_capacity(1 << 22);
        reader
            .for_each(|element| {
                if let Element::Way(way) = element {
                    let id = way.id();
                    let tags = collect_tags(way.tags());
                    if way_interesting(&tags) || extra_ways.contains(&id) {
                        needed.extend(way.refs());
                    }
                }
            })
            .context("read pbf p1")?;
        tracing::info!(count = needed.len(), "needed nodes");
        needed
    };

    // ---- pass 2: nodes + ways ----
    tracing::info!("pass 2: nodes + ways");
    let reader: ElementReader<_> = ElementReader::from_path(path).context("open pbf p2")?;
    let mut coords: HashMap<i64, (f64, f64)> = HashMap::with_capacity(needed.len());
    let mut lines: Vec<LineFeature> = Vec::new();
    let mut areas: Vec<AreaFeature> = Vec::new();
    let mut way_geoms: HashMap<i64, Coords> = HashMap::new();
    let mut way_tags: HashMap<i64, TagMap<'static>> = HashMap::new();
    let mut skipped_ways = 0usize;

    reader
        .for_each(|element| match element {
            Element::Node(node) => {
                if needed.contains(&node.id()) {
                    coords.insert(node.id(), (node.lon(), node.lat()));
                }
            }
            Element::DenseNode(node) => {
                if needed.contains(&node.id()) {
                    coords.insert(node.id(), (node.lon(), node.lat()));
                }
            }
            Element::Way(way) => {
                let id = way.id();
                let tags_owned = collect_tags(way.tags());
                let interesting = way_interesting(&tags_owned);
                let is_extra = extra_ways.contains(&id);
                if !interesting && !is_extra {
                    return;
                }
                let refs: Vec<i64> = way.refs().collect();
                let mut geom: Coords = Vec::with_capacity(refs.len());
                let mut missing = false;
                for nid in &refs {
                    match coords.get(nid) {
                        Some(&p) => geom.push(p),
                        None => {
                            missing = true;
                            break;
                        }
                    }
                }
                if missing || geom.len() < 2 {
                    skipped_ways += 1;
                    return;
                }

                if is_extra {
                    way_geoms.insert(id, geom.clone());
                    let mut tm: TagMap<'static> = TagMap::new();
                    for (k, v) in tags_owned.iter() {
                        tm.insert(leak_pair(k, v).0, leak_pair(k, v).1);
                    }
                    way_tags.insert(id, tm);
                }
                if !interesting {
                    return;
                }

                let g = |k: &str| tags_owned.get(k).copied();
                let name = g("name").map(|s| s.to_string());

                if let Some(b) = g("building") {
                    if b != "no" && is_closed(&geom) {
                        let major = matches!(
                            b,
                            "train_station" | "cathedral" | "church" | "mosque" | "temple"
                        ) || g("amenity") == Some("place_of_worship");
                        areas.push(AreaFeature {
                            outer: geom,
                            color: if major {
                                palette.building_major_fill
                            } else {
                                palette.building_fill
                            },
                            kind: AreaKind::Building,
                        });
                        return;
                    }
                }

                if crate::style::is_water_area(|k| g(k), palette) && is_closed(&geom) {
                    areas.push(AreaFeature {
                        outer: geom,
                        color: palette.water,
                        kind: AreaKind::Water,
                    });
                    return;
                }

                if let Some(kind) = crate::style::is_waterway_line(|k| g(k)) {
                    lines.push(LineFeature {
                        coords: geom,
                        class: FeatureClass::Waterway { kind, name },
                    });
                    return;
                }

                if is_closed(&geom) {
                    if let Some(color) = crate::style::landcover_color(|k| g(k), palette) {
                        areas.push(AreaFeature {
                            outer: geom.clone(),
                            color,
                            kind: AreaKind::Landcover,
                        });
                    }
                }

                if let Some(a) = g("aeroway") {
                    if matches!(a, "runway" | "taxiway") {
                        lines.push(LineFeature {
                            coords: geom,
                            class: FeatureClass::Road {
                                road: RoadClass::Other,
                                name,
                                bridge: false,
                                tunnel: false,
                                oneway: false,
                            },
                        });
                        return;
                    }
                }

                if let Some(hw) = g("highway") {
                    if let Some(road) = RoadClass::from_tags(hw, |k: &str| g(k)) {
                        let bridge = g("bridge") == Some("yes") || g("bridge") == Some("viaduct");
                        let tunnel = g("tunnel") == Some("yes") || g("tunnel") == Some("culvert");
                        let oneway = g("oneway") == Some("yes") || g("oneway") == Some("1");
                        lines.push(LineFeature {
                            coords: geom,
                            class: FeatureClass::Road {
                                road,
                                name,
                                bridge,
                                tunnel,
                                oneway,
                            },
                        });
                        return;
                    }
                }

                if g("boundary") == Some("administrative") {
                    let al: u8 = g("admin_level")
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(11);
                    lines.push(LineFeature {
                        coords: geom,
                        class: FeatureClass::Boundary {
                            level: boundary_level(al),
                            admin_level: al,
                        },
                    });
                    return;
                }

                if let Some(kind) = crate::style::railway_class(|k| g(k)) {
                    lines.push(LineFeature {
                        coords: geom,
                        class: FeatureClass::Railway { kind, name },
                    });
                }
            }
            Element::Relation(_) => {}
        })
        .context("read pbf p2")?;

    // road / waterway name labels at line midpoints
    let mut labels: Vec<LabelFeature> = Vec::new();
    for f in &lines {
        let (name, rank) = match &f.class {
            FeatureClass::Road { name, road, .. } => match name {
                Some(n) if f.coords.len() >= 2 => {
                    let r = match road {
                        RoadClass::Motorway => 4,
                        RoadClass::Trunk => 7,
                        RoadClass::Primary => 10,
                        RoadClass::Secondary => 12,
                        RoadClass::Tertiary => 13,
                        RoadClass::Minor => 15,
                        _ => continue,
                    };
                    (n, r)
                }
                _ => continue,
            },
            FeatureClass::Waterway { name, .. } => match name {
                Some(n) if f.coords.len() >= 2 => (n, 14),
                _ => continue,
            },
            _ => continue,
        };
        let mid = f.coords.len() / 2;
        let (lon, lat) = f.coords[mid];
        labels.push(LabelFeature {
            lon,
            lat,
            name: name.clone(),
            rank,
        });
    }

    tracing::info!(
        lines = lines.len(),
        areas = areas.len(),
        skipped_ways,
        mp_ways_cached = way_geoms.len(),
        "features from ways"
    );

    // ---- materialize multipolygon outers ----
    for mp in mps.values() {
        let tag_get = |k: &str| mp.tags.iter().find(|(kk, _)| *kk == k).map(|(_, v)| *v);
        let color = if crate::style::is_water_area(|k| tag_get(k), palette) {
            Some(palette.water)
        } else {
            crate::style::landcover_color(|k| tag_get(k), palette)
        };
        if let Some(color) = color {
            let kind = if color == palette.water {
                AreaKind::Water
            } else {
                AreaKind::Landcover
            };
            for wid in &mp.outer_ways {
                if let Some(geom) = way_geoms.get(wid) {
                    if geom.len() >= 3 {
                        let mut g = geom.clone();
                        let first = g[0];
                        let last = g[g.len() - 1];
                        if (first.0 - last.0).abs() > 1e-9 || (first.1 - last.1).abs() > 1e-9 {
                            g.push(first);
                        }
                        areas.push(AreaFeature {
                            outer: g,
                            color,
                            kind,
                        });
                    }
                }
            }
        }
        if mp.is_admin {
            if let Some(al) = mp.admin_level {
                for wid in &mp.outer_ways {
                    if let Some(geom) = way_geoms.get(wid) {
                        lines.push(LineFeature {
                            coords: geom.clone(),
                            class: FeatureClass::Boundary {
                                level: boundary_level(al),
                                admin_level: al,
                            },
                        });
                    }
                }
            }
        }
    }
    // free way cache
    way_geoms.clear();
    way_tags.clear();

    tracing::info!(lines = lines.len(), areas = areas.len(), "after multipolygons");

    // ---- pass 3: place labels ----
    tracing::info!("pass 3: place labels");
    {
        let reader: ElementReader<_> = ElementReader::from_path(path).context("open pbf p3")?;
        reader
            .for_each(|element| {
                let (lon, lat, tags) = match element {
                    Element::Node(node) => (node.lon(), node.lat(), collect_tags(node.tags())),
                    Element::DenseNode(node) => (node.lon(), node.lat(), collect_tags(node.tags())),
                    _ => return,
                };
                if let Some(place) = tags.get("place").copied() {
                    if let Some(rank) = place_rank(place) {
                        if let Some(name) = tags.get("name").copied() {
                            labels.push(LabelFeature {
                                lon,
                                lat,
                                name: name.to_string(),
                                rank,
                            });
                        }
                    }
                }
            })
            .context("read pbf p3")?;
    }
    tracing::info!(labels = labels.len(), "labels");

    // indexes
    let line_index = RTree::bulk_load(
        lines
            .iter()
            .enumerate()
            .map(|(idx, f)| {
                let min_zoom = match &f.class {
                    FeatureClass::Road { road, .. } => road.min_zoom(),
                    FeatureClass::Waterway { kind, .. } => crate::style::min_zoom_waterway(kind),
                    FeatureClass::Railway { .. } => 6,
                    FeatureClass::Boundary { level, .. } => *level,
                };
                IndexedLine {
                    idx,
                    env: env_of(&f.coords),
                    min_zoom,
                }
            })
            .collect(),
    );
    let area_index = RTree::bulk_load(
        areas
            .iter()
            .enumerate()
            .map(|(idx, f)| {
                let min_zoom = match f.kind {
                    AreaKind::Building => 14,
                    AreaKind::Water => 5,
                    AreaKind::Landcover => 6,
                };
                IndexedArea {
                    idx,
                    env: env_of(&f.outer),
                    min_zoom,
                }
            })
            .collect(),
    );
    let label_index = RTree::bulk_load(
        labels
            .iter()
            .enumerate()
            .map(|(idx, f)| IndexedLabel {
                idx,
                env: AABB::from_corners([f.lon, f.lat], [f.lon, f.lat]),
                min_zoom: label_min_zoom(f.rank),
            })
            .collect(),
    );

    Ok(MapData {
        lines,
        areas,
        labels,
        line_index,
        area_index,
        label_index,
    })
}

impl MapData {
    pub fn query_lines(&self, z: u8, w: f64, s: f64, e: f64, n: f64) -> Vec<usize> {
        let env = AABB::from_corners([w, s], [e, n]);
        self.line_index
            .locate_in_envelope_intersecting(&env)
            .filter(|i| i.min_zoom <= z)
            .map(|i| i.idx)
            .collect()
    }
    pub fn query_areas(&self, z: u8, w: f64, s: f64, e: f64, n: f64) -> Vec<usize> {
        let env = AABB::from_corners([w, s], [e, n]);
        self.area_index
            .locate_in_envelope_intersecting(&env)
            .filter(|i| i.min_zoom <= z)
            .map(|i| i.idx)
            .collect()
    }
    pub fn query_labels(&self, z: u8, w: f64, s: f64, e: f64, n: f64) -> Vec<usize> {
        let env = AABB::from_corners([w, s], [e, n]);
        self.label_index
            .locate_in_envelope_intersecting(&env)
            .filter(|i| i.min_zoom <= z)
            .map(|i| i.idx)
            .collect()
    }
}
