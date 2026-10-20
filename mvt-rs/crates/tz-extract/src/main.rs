mod extract;
mod model;
mod output;
mod wkb;

use std::collections::HashMap as StdMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use hashbrown::HashSet;
use log::{info, warn};

use crate::extract::*;
use crate::model::*;

/// Extract Tanzania OSM data (admin tree, roads, buildings) into a bundled data model.
#[derive(Parser, Debug)]
struct Args {
    /// Path to the .osm.pbf file
    #[arg(
        short,
        long,
        default_value = r"C:\Users\PC\AppData\Roaming\local.knowlia-office\osm\tanzania-260401.osm.pbf"
    )]
    input: PathBuf,

    /// Output directory for SQLite + bundle files
    #[arg(
        short,
        long,
        default_value = r"C:\Users\PC\AppData\Roaming\local.knowlia-office\osm\extract"
    )]
    out: PathBuf,
}

fn main() -> Result<()> {
    simple_logger::SimpleLogger::new()
        .with_level(log::LevelFilter::Info)
        .init()?;
    let args = Args::parse();

    if !args.input.exists() {
        anyhow::bail!("input PBF not found: {}", args.input.display());
    }
    std::fs::create_dir_all(&args.out).context("creating output dir")?;

    let started = std::time::Instant::now();

    // ── Pass 1: relations
    let p1 = pass1_relations(&args.input)?;

    // ── collect needed way IDs (admin + building relation members)
    let mut needed_ways: HashSet<i64> = HashSet::new();
    for r in p1.admin_relations.iter().chain(p1.building_relations.iter()) {
        for w in r.outer_ways.iter().chain(r.inner_ways.iter()) {
            needed_ways.insert(*w);
        }
    }

    // ── Pass 2: ways
    let p2 = pass2_ways(&args.input, &needed_ways)?;

    // ── gather all node IDs we need (member ways + highways + building ways)
    info!("Collecting needed node IDs...");
    let mut needed_nodes: HashSet<i64> = HashSet::new();
    for nodes in p2.way_nodes.values() {
        for n in nodes {
            needed_nodes.insert(*n);
        }
    }
    info!("Need {} unique node coords", needed_nodes.len());

    // ── Pass 3: nodes
    let coords = pass3_nodes(&args.input, &needed_nodes)?;

    // ── Assemble admin polygons
    info!("Assembling admin polygons...");
    let mut admins: Vec<AdminNode> = Vec::with_capacity(p1.admin_relations.len());
    for r in &p1.admin_relations {
        let rings = stitch_rings(&r.outer_ways, &p2.way_nodes, &coords);
        let bbox = if rings.is_empty() {
            Bbox::empty()
        } else {
            rings_bbox(&rings)
        };
        admins.push(AdminNode {
            osm_id: r.osm_id,
            admin_level: r.admin_level,
            name: r.name.clone(),
            name_en: r.name_en.clone(),
            name_sw: r.name_sw.clone(),
            parent_osm_id: None,
            bbox,
            rings,
        });
    }
    // Drop empty admins to keep tree clean (boundary likely outside PBF extract)
    admins.retain(|a| !a.rings.is_empty());
    info!("Kept {} admin polygons with valid geometry", admins.len());

    // ── Compute parent relationships:
    // each admin's parent is the smallest-area admin with strictly-lower level
    // whose bbox contains this one's bbox.
    info!("Computing admin parent links...");
    let by_index: Vec<usize> = (0..admins.len()).collect();
    let snapshot: Vec<(i64, i32, Bbox)> = admins
        .iter()
        .map(|a| (a.osm_id, a.admin_level, a.bbox))
        .collect();
    for i in &by_index {
        let (_, lvl, bb) = snapshot[*i];
        let mut best: Option<(usize, f64)> = None;
        for j in &by_index {
            if i == j {
                continue;
            }
            let (_, lvl_j, bb_j) = snapshot[*j];
            if lvl_j >= lvl {
                continue;
            }
            if bb_j.contains_bbox(&bb) {
                let area = bb_j.area();
                if best.map_or(true, |(_, a)| area < a) {
                    best = Some((*j, area));
                }
            }
        }
        if let Some((parent_idx, _)) = best {
            admins[*i].parent_osm_id = Some(snapshot[parent_idx].0);
        }
    }

    // ── Build admin spatial index for road/building tagging
    // Sort by area ascending so we pick the smallest containing admin first.
    info!("Sorting admin units by area for spatial tagging...");
    let mut admin_idx: Vec<usize> = (0..admins.len()).collect();
    admin_idx.sort_by(|a, b| {
        admins[*a]
            .bbox
            .area()
            .partial_cmp(&admins[*b].bbox.area())
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let find_admin_for = |lon: f64, lat: f64, admins: &[AdminNode]| -> Option<i64> {
        for &i in &admin_idx {
            let a = &admins[i];
            if !a.bbox.contains_point(lon, lat) {
                continue;
            }
            if point_in_rings(&a.rings, lon, lat) {
                return Some(a.osm_id);
            }
        }
        None
    };

    // ── Build roads
    info!("Building {} road records...", p2.highway_ways.len());
    let mut roads: Vec<Road> = Vec::with_capacity(p2.highway_ways.len());
    let mut skipped_roads = 0usize;
    for h in &p2.highway_ways {
        let node_ids = match p2.way_nodes.get(&h.osm_id) {
            Some(n) => n,
            None => {
                skipped_roads += 1;
                continue;
            }
        };
        let pts: Vec<(f64, f64)> = node_ids
            .iter()
            .filter_map(|n| coords.get(n).map(|&(x, y)| (x as f64, y as f64)))
            .collect();
        if pts.len() < 2 {
            skipped_roads += 1;
            continue;
        }
        let mid = pts[pts.len() / 2];
        let admin_id = find_admin_for(mid.0, mid.1, &admins);
        roads.push(Road {
            osm_id: h.osm_id,
            highway_type: h.highway_type.clone(),
            name: h.name.clone(),
            admin_osm_id: admin_id,
            coords: pts,
            tags: h.tags.clone(),
        });
    }
    if skipped_roads > 0 {
        warn!("Skipped {} roads with incomplete geometry", skipped_roads);
    }

    // ── Build buildings (way-based; we skip building relations for simplicity —
    //    multipolygon buildings are a small fraction)
    info!("Building {} building records...", p2.building_ways.len());
    let mut buildings: Vec<Building> = Vec::with_capacity(p2.building_ways.len());
    let mut skipped_b = 0usize;
    for b in &p2.building_ways {
        let node_ids = match p2.way_nodes.get(&b.osm_id) {
            Some(n) => n,
            None => {
                skipped_b += 1;
                continue;
            }
        };
        let mut ring: Vec<(f64, f64)> = node_ids
            .iter()
            .filter_map(|n| coords.get(n).map(|&(x, y)| (x as f64, y as f64)))
            .collect();
        if ring.len() < 3 {
            skipped_b += 1;
            continue;
        }
        if ring[0] != *ring.last().unwrap() {
            ring.push(ring[0]);
        }
        let center = ring[ring.len() / 2];
        let admin_id = find_admin_for(center.0, center.1, &admins);
        buildings.push(Building {
            osm_id: b.osm_id,
            building_type: b.building_type.clone(),
            name: b.name.clone(),
            admin_osm_id: admin_id,
            ring,
            tags: b.tags.clone(),
        });
    }
    if skipped_b > 0 {
        warn!("Skipped {} buildings with incomplete geometry", skipped_b);
    }

    // ── Compute counts
    let mut counts = BundleCounts::default();
    counts.admin = admins.len();
    counts.roads = roads.len();
    counts.buildings = buildings.len();
    for r in &roads {
        *counts.roads_by_type.entry(r.highway_type.clone()).or_default() += 1;
    }
    for b in &buildings {
        *counts
            .buildings_by_type
            .entry(b.building_type.clone())
            .or_default() += 1;
    }
    for a in &admins {
        *counts.admin_by_level.entry(a.admin_level).or_default() += 1;
    }

    let road_types: Vec<String> = {
        let mut v: Vec<_> = counts.roads_by_type.keys().cloned().collect();
        v.sort();
        v
    };
    let building_types: Vec<String> = {
        let mut v: Vec<_> = counts.buildings_by_type.keys().cloned().collect();
        v.sort();
        v
    };

    // ── Build compact tree
    info!("Building tree...");
    let tree = build_tree(&admins);

    let bundle = Bundle {
        tree,
        road_types,
        building_types,
        counts,
    };

    // ── Write outputs
    let admin_db = args.out.join("admin.sqlite");
    let roads_db = args.out.join("roads.sqlite");
    let buildings_db = args.out.join("buildings.sqlite");
    let bundle_bin = args.out.join("bundle.bin");
    let bundle_st = args.out.join("bundle.safetensors");

    // Write the tiny bundle files FIRST so even if a later SQLite write OOMs
    // (Tanzania buildings are ~4 GB) we still have the tree the Tauri viewer
    // and downstream candle pipelines need.
    output::write_bundle_bin(&bundle_bin, &bundle)?;
    output::write_bundle_safetensors(&bundle_st, &bundle)?;
    output::write_admin_sqlite(&admin_db, &admins)?;
    // Drop coords + node ID sets we no longer need before the large writes.
    drop(coords);
    drop(p2.way_nodes);
    output::write_roads_sqlite(&roads_db, &roads)?;
    drop(roads);
    output::write_buildings_sqlite(&buildings_db, &buildings)?;

    info!("=== DONE in {:.1}s ===", started.elapsed().as_secs_f64());
    info!("  admin:     {}", bundle.counts.admin);
    info!("  roads:     {}", bundle.counts.roads);
    info!("  buildings: {}", bundle.counts.buildings);
    info!("  outputs in: {}", args.out.display());

    Ok(())
}

fn build_tree(admins: &[AdminNode]) -> Vec<TreeNode> {
    // index by osm_id
    let mut by_id: StdMap<i64, &AdminNode> = StdMap::new();
    for a in admins {
        by_id.insert(a.osm_id, a);
    }
    // group children by parent
    let mut children_of: StdMap<Option<i64>, Vec<i64>> = StdMap::new();
    for a in admins {
        children_of.entry(a.parent_osm_id).or_default().push(a.osm_id);
    }

    fn build(
        id: i64,
        by_id: &StdMap<i64, &AdminNode>,
        children_of: &StdMap<Option<i64>, Vec<i64>>,
    ) -> TreeNode {
        let a = by_id[&id];
        let kids = children_of
            .get(&Some(id))
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|c| build(c, by_id, children_of))
            .collect();
        TreeNode {
            osm_id: a.osm_id,
            admin_level: a.admin_level,
            name: a.name.clone(),
            bbox: a.bbox,
            children: kids,
        }
    }

    children_of
        .get(&None)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|id| build(id, &by_id, &children_of))
        .collect()
}
