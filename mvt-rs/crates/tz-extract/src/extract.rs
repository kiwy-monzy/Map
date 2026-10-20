use std::collections::HashMap as StdMap;
use std::path::Path;

use anyhow::{Context, Result};
use hashbrown::{HashMap, HashSet};
use log::info;

use osm_io::osm::model::element::Element;
use osm_io::osm::model::relation::Member;
use osm_io::osm::pbf;

use crate::model::*;

/// Result of pass 1 — admin relations and building relations metadata.
pub struct Pass1 {
    pub admin_relations: Vec<RelationMeta>,
    pub building_relations: Vec<RelationMeta>,
}

#[derive(Debug, Clone)]
pub struct RelationMeta {
    pub osm_id: i64,
    pub name: String,
    pub name_en: Option<String>,
    pub name_sw: Option<String>,
    pub admin_level: i32, // 0 if not admin
    pub outer_ways: Vec<i64>,
    pub inner_ways: Vec<i64>,
    pub tags: StdMap<String, String>,
}

/// Result of pass 2 — way geometries (node ID lists), plus tag-keyed classification.
pub struct Pass2 {
    /// Way ID -> node IDs (only for ways we care about: admin/building member ways,
    /// highway ways, and standalone building ways).
    pub way_nodes: HashMap<i64, Vec<i64>>,
    /// Highway ways: id -> (highway_type, name, all tags)
    pub highway_ways: Vec<RawHighway>,
    /// Standalone building ways (building=*)
    pub building_ways: Vec<RawBuilding>,
}

pub struct RawHighway {
    pub osm_id: i64,
    pub highway_type: String,
    pub name: Option<String>,
    pub tags: StdMap<String, String>,
}

pub struct RawBuilding {
    pub osm_id: i64,
    pub building_type: String,
    pub name: Option<String>,
    pub tags: StdMap<String, String>,
}

/// Node id -> (lon, lat). f32 to save memory at the cost of ~1m precision globally.
pub type NodeCoords = HashMap<i64, (f32, f32)>;

pub fn pass1_relations(pbf_path: &Path) -> Result<Pass1> {
    info!("Pass 1: scanning relations...");
    let reader = pbf::reader::Reader::new(&pbf_path.to_path_buf())
        .context("opening PBF (pass 1)")?;

    let mut admin = Vec::<RelationMeta>::new();
    let mut buildings = Vec::<RelationMeta>::new();

    let mut total_rel = 0usize;

    for element in reader.elements()? {
        if let Element::Relation { relation } = element {
            total_rel += 1;
            let tags: StdMap<String, String> = relation
                .tags()
                .iter()
                .map(|t| (t.k().to_string(), t.v().to_string()))
                .collect();

            let is_admin = tags.get("boundary").map(|v| v.as_str()) == Some("administrative");
            let is_building = tags.contains_key("building")
                || tags.get("type").map(|v| v.as_str()) == Some("multipolygon")
                    && tags.contains_key("building");

            if !is_admin && !is_building {
                continue;
            }

            let admin_level = tags
                .get("admin_level")
                .and_then(|v| v.parse::<i32>().ok())
                .unwrap_or(0);

            let mut outer = Vec::new();
            let mut inner = Vec::new();
            for m in relation.members() {
                if let Member::Way { member } = m {
                    match member.role().as_str() {
                        "outer" | "" => outer.push(member.id()),
                        "inner" => inner.push(member.id()),
                        _ => outer.push(member.id()),
                    }
                }
            }

            let meta = RelationMeta {
                osm_id: relation.id(),
                name: tags
                    .get("name")
                    .cloned()
                    .unwrap_or_else(|| format!("unnamed_{}", relation.id())),
                name_en: tags.get("name:en").cloned(),
                name_sw: tags.get("name:sw").cloned(),
                admin_level,
                outer_ways: outer,
                inner_ways: inner,
                tags,
            };

            if is_admin {
                admin.push(meta);
            } else {
                buildings.push(meta);
            }
        }
    }

    info!(
        "Pass 1 done: {} relations scanned, {} admin, {} building",
        total_rel,
        admin.len(),
        buildings.len()
    );
    Ok(Pass1 {
        admin_relations: admin,
        building_relations: buildings,
    })
}

pub fn pass2_ways(pbf_path: &Path, needed_way_ids: &HashSet<i64>) -> Result<Pass2> {
    info!(
        "Pass 2: scanning ways (need {} member ways + all highway/building ways)...",
        needed_way_ids.len()
    );
    let reader = pbf::reader::Reader::new(&pbf_path.to_path_buf())
        .context("opening PBF (pass 2)")?;

    let mut way_nodes: HashMap<i64, Vec<i64>> = HashMap::new();
    let mut highways = Vec::<RawHighway>::new();
    let mut buildings = Vec::<RawBuilding>::new();

    let mut total_ways = 0usize;
    let mut highway_count = 0usize;
    let mut building_count = 0usize;

    for element in reader.elements()? {
        if let Element::Way { way } = element {
            total_ways += 1;
            let tags: StdMap<String, String> = way
                .tags()
                .iter()
                .map(|t| (t.k().to_string(), t.v().to_string()))
                .collect();

            let highway = tags.get("highway").cloned();
            let building = tags.get("building").cloned();
            let is_needed = needed_way_ids.contains(&way.id());

            if highway.is_none() && building.is_none() && !is_needed {
                continue;
            }

            way_nodes.insert(way.id(), way.refs().clone());

            if let Some(ht) = highway {
                highway_count += 1;
                highways.push(RawHighway {
                    osm_id: way.id(),
                    highway_type: ht,
                    name: tags.get("name").cloned(),
                    tags: tags.clone(),
                });
            }
            if let Some(bt) = building {
                building_count += 1;
                buildings.push(RawBuilding {
                    osm_id: way.id(),
                    building_type: bt,
                    name: tags.get("name").cloned(),
                    tags,
                });
            }
        }
    }

    info!(
        "Pass 2 done: {} ways scanned, {} kept, {} highways, {} building ways",
        total_ways,
        way_nodes.len(),
        highway_count,
        building_count
    );
    Ok(Pass2 {
        way_nodes,
        highway_ways: highways,
        building_ways: buildings,
    })
}

pub fn pass3_nodes(pbf_path: &Path, needed_node_ids: &HashSet<i64>) -> Result<NodeCoords> {
    info!(
        "Pass 3: scanning nodes (need {} unique node coords)...",
        needed_node_ids.len()
    );
    let reader = pbf::reader::Reader::new(&pbf_path.to_path_buf())
        .context("opening PBF (pass 3)")?;

    let mut coords: NodeCoords = HashMap::with_capacity(needed_node_ids.len());
    let mut total_nodes = 0usize;

    for element in reader.elements()? {
        if let Element::Node { node } = element {
            total_nodes += 1;
            if needed_node_ids.contains(&node.id()) {
                let c = node.coordinate();
                coords.insert(node.id(), (c.lon() as f32, c.lat() as f32));
            }
        }
    }

    info!(
        "Pass 3 done: {} total nodes, {} coords stored",
        total_nodes,
        coords.len()
    );
    Ok(coords)
}

/// Stitch member-way fragments into closed rings.
/// OSM admin boundaries are made of multiple ways that share endpoints.
pub fn stitch_rings(
    ways: &[i64],
    way_nodes: &HashMap<i64, Vec<i64>>,
    coords: &NodeCoords,
) -> Vec<Vec<(f64, f64)>> {
    // Collect each way as a Vec of node IDs (filtered to known ways)
    let mut segs: Vec<Vec<i64>> = ways
        .iter()
        .filter_map(|w| way_nodes.get(w).cloned())
        .filter(|n| n.len() >= 2)
        .collect();

    let mut rings: Vec<Vec<(f64, f64)>> = Vec::new();

    while !segs.is_empty() {
        let mut cur = segs.swap_remove(0);
        loop {
            let last = *cur.last().unwrap();
            if last == cur[0] {
                break;
            }
            // find a segment starting (or ending) at `last`
            let mut found = None;
            for (i, s) in segs.iter().enumerate() {
                if s[0] == last {
                    found = Some((i, false));
                    break;
                } else if *s.last().unwrap() == last {
                    found = Some((i, true));
                    break;
                }
            }
            match found {
                Some((i, reverse)) => {
                    let mut s = segs.swap_remove(i);
                    if reverse {
                        s.reverse();
                    }
                    cur.extend(s.into_iter().skip(1));
                }
                None => break, // open ring — skip closing
            }
        }
        if cur.len() >= 4 && cur[0] == *cur.last().unwrap() {
            let ring: Vec<(f64, f64)> = cur
                .iter()
                .filter_map(|n| coords.get(n).map(|&(x, y)| (x as f64, y as f64)))
                .collect();
            if ring.len() >= 4 {
                rings.push(ring);
            }
        }
    }
    rings
}

/// Compute bbox of a set of rings.
pub fn rings_bbox(rings: &[Vec<(f64, f64)>]) -> Bbox {
    let mut b = Bbox::empty();
    for r in rings {
        for &(x, y) in r {
            b.expand(x, y);
        }
    }
    b
}

/// Compute bbox of a polyline.
pub fn line_bbox(line: &[(f64, f64)]) -> Bbox {
    let mut b = Bbox::empty();
    for &(x, y) in line {
        b.expand(x, y);
    }
    b
}

/// Ray-casting point-in-polygon over multi-ring polygon (outer rings counted; we ignore holes).
pub fn point_in_rings(rings: &[Vec<(f64, f64)>], x: f64, y: f64) -> bool {
    let mut inside = false;
    for ring in rings {
        let n = ring.len();
        if n < 4 {
            continue;
        }
        let mut j = n - 1;
        for i in 0..n {
            let (xi, yi) = ring[i];
            let (xj, yj) = ring[j];
            let intersect = ((yi > y) != (yj > y))
                && (x < (xj - xi) * (y - yi) / (yj - yi + f64::EPSILON) + xi);
            if intersect {
                inside = !inside;
            }
            j = i;
        }
    }
    inside
}
