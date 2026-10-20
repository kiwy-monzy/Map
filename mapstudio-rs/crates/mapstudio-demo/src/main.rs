//! mapstudio-demo — pull the buildings and roads of a place out of Mapbox
//! vector tiles, lay the drawn demo network (roads, extradosed bridge,
//! railway, property lines) on the same mercator ground, and render the
//! whole thing to PNGs — 2D plan and 3D aerials.

mod sw;

use anyhow::Result;
use clap::{Parser, Subcommand};

use mapkit::mercator::{self, TileStyle};
use mapkit::sinza;
use mapkit::tiles::TileClient;

use mapkit::draw::{Render2D, Render3D};
use sw::{Cam3, Frame, OrthoCam, SwRender2D, SwRender3D, TileBitmap};

#[derive(Parser)]
#[command(name = "mapstudio-demo", about = "MapMap Studio demo renderer")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// The Sinza ward demo: extract, build scene, render PNGs.
    Sinza {
        /// output directory
        #[arg(default_value = "out")]
        out: String,
        /// tile radius (1 = 3×3, 2 = 5×5)
        #[arg(long, default_value = "1")]
        radius: i32,
        /// raster background: osm | streets | satellite
        #[arg(long, default_value = "osm")]
        basemap: String,
    },
    /// Debug: project subquad corners of one tile with the aerial camera.
    Projcheck,
    /// Debug: dump layer names + counts of a vector tile.
    Layers {
        z: u32,
        x: i32,
        y: i32,
    },
    /// Render an existing scene JSON.
    Render {
        scene_json: String,
        #[arg(default_value = "out")]
        out: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Sinza { out, radius, basemap } => {
            let style = match basemap.as_str() {
                "streets" => TileStyle::MapboxStreets,
                "satellite" => TileStyle::MapboxSatellite,
                _ => TileStyle::Osm,
            };
            run_sinza(&out, radius, style)
        }
        Cmd::Projcheck => {
            let scene = sinza::sinza_demo_scene();
            let target = glam::Vec3::ZERO;
            let cam = sw::Cam3::orbit(target, 0.75, 0.62, 2600.0, 1600, 1000);
            let (w0, w1) = mercator::tile_bounds(19953, 17002, 15, scene.origin_lat, scene.origin_lon);
            let sub = 4;
            println!("tile w0={w0:?} w1={w1:?}");
            // outer edge: south-west boundary, i from 0..sub at j=sub (south edge)
            let mut prev: Option<[f32; 2]> = None;
            for i in 0..=sub {
                let fx = i as f64 / sub as f64;
                let x = w0[0] + (w1[0] - w0[0]) * fx;
                let y = w0[1] + (w1[1] - w0[1]) * 1.0; // south edge
                let p = cam.project([x as f32, y as f32, 0.05]);
                println!("S edge fx={fx}: {p:?}");
                let _ = prev;
                prev = p.map(|(s, _)| s);
            }
            // corner set of subquad (1,1)
            for (i, j) in [(1usize, 1usize), (2, 1), (1, 2), (2, 2)] {
                let fx0 = i as f64 / sub as f64;
                let fy0 = j as f64 / sub as f64;
                let x = w0[0] + (w1[0] - w0[0]) * fx0;
                let y = w0[1] + (w1[1] - w0[1]) * fy0;
                println!("corner ({i},{j}) world=({x:.1},{y:.1}) -> {:?}",
                    cam.project([x as f32, y as f32, 0.05]));
            }
            Ok(())
        }
        Cmd::Layers { z, x, y } => {
            let client = TileClient::new(token(), "tilecache");
            let url = mercator::vector_tile_url(z, x, y, &client.access_token);
            let body = client.fetch_raw("vector", url)?;
            let tile = mapkit::mvt::tile_debug(&body)?;
            for (name, count) in tile {
                println!("{name}: {count}");
            }
            Ok(())
        }
        Cmd::Render { scene_json, out } => {
            let scene = mapkit::scene::MapScene::load_json(&scene_json)?;
            std::fs::create_dir_all(&out)?;
            let tiles = fetch_rasters(&scene, TileStyle::Osm);
            render_all(&scene, &out, &tiles);
            Ok(())
        }
    }
}

fn token() -> String {
    std::env::var("MAPBOX_ACCESS_TOKEN")
        .ok()
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| mercator::DEFAULT_ACCESS_TOKEN.to_string())
}

/// Fetch the 3×3 (or 5×5) raster tiles around the scene origin.
fn fetch_rasters(scene: &mapkit::scene::MapScene, style: TileStyle)
    -> Vec<((u32, i32, i32), TileBitmap, [f64; 2], [f64; 2])>
{
    let client = TileClient::new(token(), "tilecache");
    let (bx, by) = mercator::lat_lon_to_tile(scene.origin_lat, scene.origin_lon, 15);
    let mut out = Vec::new();
    for dx in -2..=2 {
        for dy in -2..=2 {
            let (x, y) = (bx + dx, by + dy);
            let (w0, w1) = mercator::tile_bounds(x, y, 15, scene.origin_lat, scene.origin_lon);
            match client.fetch_raster(style, 15, x, y) {
                Ok(img) => out.push(((15, x, y), TileBitmap::from(&img), w0, w1)),
                Err(e) => eprintln!("tile {x},{y}: {e}"),
            }
        }
    }
    out
}

fn run_sinza(out: &str, radius: i32, style: TileStyle) -> Result<()> {
    std::fs::create_dir_all(out)?;
    println!("── MapMap Studio · Sinza ward demo ──────────────────────");
    println!("ward centre: {:.4}, {:.4} (tile {:?} @z15)",
        sinza::SINZA_LAT, sinza::SINZA_LON, sinza::SINZA_TILE);

    let client = TileClient::new(token(), "tilecache");

    // 1. drawn scene
    let mut scene = sinza::sinza_demo_scene();
    println!("drawn ways: {} (roads, railway, bridge), parcels: {}",
        scene.roads.len(), scene.parcels.len());

    // 2. extraction — the "pull buildings and roads of a place" step
    let (bx, by) = mercator::lat_lon_to_tile(sinza::SINZA_LAT, sinza::SINZA_LON, 15);
    let mut ex = mapkit::mvt::ExtractedMap::default();
    let mut ok = 0;
    for dx in -radius..=radius {
        for dy in -radius..=radius {
            match client.fetch_vector(15, bx + dx, by + dy, sinza::SINZA_LAT, sinza::SINZA_LON, &mut ex) {
                Ok(()) => ok += 1,
                Err(e) => eprintln!("vector tile ({},{}) failed: {e}", bx + dx, by + dy),
            }
        }
    }
    println!("extracted {ok} vector tiles → {} buildings, {} OSM roads, {} ground areas",
        ex.buildings.len(), ex.roads.len(), ex.ground.len());
    scene.merge_extraction(&ex);

    // 3. persist
    let scene_path = format!("{out}/sinza-scene.json");
    scene.save_json(&scene_path)?;
    println!("scene  → {scene_path}");
    let geo_path = format!("{out}/sinza.geojson");
    scene.save_geojson(&geo_path)?;
    println!("geojson → {geo_path}");

    // 4. rasters for the background
    let tiles = fetch_rasters(&scene, style);
    println!("raster tiles fetched: {}", tiles.len());

    // 5. renders
    render_all(&scene, out, &tiles);
    println!("done.");
    Ok(())
}

/// All renders: 3D aerials + bridge closeup + 2D plan.
fn render_all(
    scene: &mapkit::scene::MapScene,
    out: &str,
    tiles: &[((u32, i32, i32), TileBitmap, [f64; 2], [f64; 2])],
) {
    render_3d(scene, out, tiles, "sinza-3d-aerial.png", 1600, 1000, 0.75, 0.58, 1500.0, glam::Vec3::ZERO, false);
    render_3d(scene, out, tiles, "sinza-3d-street.png", 1600, 1000, -0.6, 1.38, 420.0, glam::Vec3::new(-120.0, -180.0, 2.0), false);
    // the bridge beauty shot runs vector-only so the pylons and cables read
    render_3d(scene, out, tiles, "sinza-3d-bridge.png", 1600, 1000, -1.5708, 1.3, 380.0, glam::Vec3::new(-230.0, -1542.0, 6.0), true);
    render_3d(scene, out, tiles, "sinza-3d-top.png", 1600, 1000, -1.5708, 0.05, 2200.0, glam::Vec3::ZERO, false);
    render_plan(scene, out, tiles, "sinza-2d-plan.png", 1800, 1300, 1.15, false);
    render_plan(scene, out, tiles, "sinza-2d-map.png", 1800, 1300, 0.9, true);
}

/// Draw the mercator basemap tiles as textured ground quads.
fn draw_tile_ground(
    r: &mut SwRender3D,
    tiles: &[((u32, i32, i32), TileBitmap, [f64; 2], [f64; 2])],
) {
    let flat = std::env::var("MAPDEMO_FLAT").is_ok();
    let sub: i64 = std::env::var("MAPDEMO_SUB").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    let one = std::env::var("MAPDEMO_ONE").ok().and_then(|v| v.parse::<usize>().ok());
    for (ti, (k, bmp, w0, w1)) in tiles.iter().enumerate() {
        if let Some(n) = one {
            if ti != n {
                continue;
            }
        }
        if flat {
            // solid debug colour per tile
            let seed = (k.1 as u32).wrapping_mul(73856093) ^ (k.2 as u32).wrapping_mul(19349663);
            let col = mapkit::draw::rgb((seed % 200) as u8 + 30, (seed % 137) as u8 + 60, 90);
            let corners = [
                [w0[0] as f32, w0[1] as f32, 0.05],
                [w1[0] as f32, w0[1] as f32, 0.05],
                [w1[0] as f32, w1[1] as f32, 0.05],
                [w0[0] as f32, w1[1] as f32, 0.05],
            ];
            fill_world(r, &corners, col);
            continue;
        }
        for i in 0..sub {
            for j in 0..sub {
                let fx0 = i as f64 / sub as f64;
                let fx1 = (i + 1) as f64 / sub as f64;
                let fy0 = j as f64 / sub as f64;
                let fy1 = (j + 1) as f64 / sub as f64;
                let x0 = w0[0] + (w1[0] - w0[0]) * fx0;
                let x1 = w0[0] + (w1[0] - w0[0]) * fx1;
                let y0 = w0[1] + (w1[1] - w0[1]) * fy0;
                let y1 = w0[1] + (w1[1] - w0[1]) * fy1;
                let corners = [
                    [x0 as f32, y1 as f32, 0.05],
                    [x1 as f32, y1 as f32, 0.05],
                    [x1 as f32, y0 as f32, 0.05],
                    [x0 as f32, y0 as f32, 0.05],
                ];
                // v=0 is the image's top (north) row: the SW corner [x0,y1]
                // maps to the image's bottom-left, the NW corner [x0,y0] to
                // the top-left.
                let uv = [
                    [fx0 as f32, fy1 as f32],
                    [fx1 as f32, fy1 as f32],
                    [fx1 as f32, fy0 as f32],
                    [fx0 as f32, fy0 as f32],
                ];
                r.ground_quad(corners, uv, bmp);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn skipped(layer: &str) -> bool {
    std::env::var("MAPDEMO_SKIP")
        .map(|v| v.split(',').any(|s| s.trim() == layer))
        .unwrap_or(false)
}

#[allow(clippy::too_many_arguments)]
fn render_3d(
    scene: &mapkit::scene::MapScene,
    out: &str,
    tiles: &[((u32, i32, i32), TileBitmap, [f64; 2], [f64; 2])],
    name: &str,
    w: usize,
    h: usize,
    yaw: f32,
    pitch: f32,
    distance: f32,
    target: glam::Vec3,
    showcase: bool,
) {
    let mut frame = Frame::new(w, h, [122, 166, 205]);
    let cam = Cam3::orbit(target, yaw, pitch, distance, w, h);
    let cam_pos = cam.pos;
    {
        let mut r = SwRender3D::new(&mut frame, cam);

        // 1. ground plane (a big grass slab under everything)
        let ext = 6000.0f32;
        let ground = [
            [target.x - ext, target.y - ext, 0.0],
            [target.x + ext, target.y - ext, 0.0],
            [target.x + ext, target.y + ext, 0.0],
            [target.x - ext, target.y + ext, 0.0],
        ];
        fill_world(&mut r, &ground, mapkit::draw::rgb(198, 206, 190));

        // 2. basemap tiles
        if !skipped("tiles") && !showcase {
            draw_tile_ground(&mut r, tiles);
        }

        // 3. ground cover areas (extracted water/green + drawn)
        for g in scene.ground.iter().filter(|_| !skipped("ground") && !showcase) {
            let c = g.cover.color_rgb();
            let pts3: Vec<[f32; 3]> = g
                .points
                .iter()
                .map(|p| [p[0] as f32, p[1] as f32, 0.12])
                .collect();
            fill_world(&mut r, &pts3, mapkit::draw::rgb(c[0], c[1], c[2]));
        }

        // 4. OSM roads — ribbons at ground level
        for road in scene.extracted.roads.iter().filter(|_| !skipped("osmroads") && !showcase) {
            if road.points.len() < 2 {
                continue;
            }
            let half = (road.width * 0.5) as f32;
            draw_ribbon(&mut r, &road.points, half, 0.18, mapkit::draw::rgb(250, 248, 240));
            // the asphalt core only on wide classes
            if road.width > 5.0 {
                draw_ribbon(&mut r, &road.points, half * 0.8, 0.22, mapkit::draw::rgb(96, 96, 100));
            }
        }

        // 5. drawn ways through the kit (roads, bridge, railway)
        let only_road = std::env::var("MAPDEMO_ONLYROAD").ok().and_then(|v| v.parse::<usize>().ok());
        for (ri, road) in scene.roads.iter().enumerate().filter(|(_, _r)| !skipped("roads")) {
            if let Some(n) = only_road {
                if ri != n {
                    continue;
                }
            }
            let road = road.clone();
            let _ = ri;
            mapkit::draw::road3d::draw_road_3d(&mut r, &road);
        }

        // 6. buildings — the extracted place
        let max_d = distance * 8.0;
        for b in scene.extracted.buildings.iter().filter(|_| !skipped("buildings") && !showcase) {
            draw_building(&mut r, b, cam_pos, max_d);
        }
    }
    let path = format!("{out}/{name}");
    if let Err(e) = frame.save_png(&path) {
        eprintln!("save {path}: {e}");
    } else {
        println!("render → {path}");
    }
}

/// Fill a world-space polygon (fan) through the renderer.
fn fill_world(r: &mut SwRender3D, pts3: &[[f32; 3]], color: u32) {
    // clip against the camera near plane first — a polygon that grazes the
    // camera otherwise projects to screen-wide streaks
    let clipped = r.clip_near(pts3);
    if clipped.len() < 3 {
        return;
    }
    let mut screen = Vec::with_capacity(clipped.len());
    let mut depths = Vec::with_capacity(clipped.len());
    for p in &clipped {
        match r.project(*p) {
            Some((s, d)) => {
                screen.push(s);
                depths.push(d);
            }
            None => return, // still touching the near plane: drop
        }
    }
    if screen.len() < 3 {
        return;
    }
    let c = [(color >> 16) as u8, (color >> 8) as u8, color as u8];
    // ear-clip in world space (handles concave rings), then draw each triangle
    let world64: Vec<[f64; 2]> = clipped.iter().map(|p| [p[0] as f64, p[1] as f64]).collect();
    for t in mapkit::geom::triangulate(&world64) {
        let (ia, ib, ic) = (t[0], t[1], t[2]);
        if ia < screen.len() && ib < screen.len() && ic < screen.len() {
            r.frame.tri(
                [screen[ia], screen[ib], screen[ic]],
                [depths[ia], depths[ib], depths[ic]],
                c,
            );
        }
    }
}

/// A flat ribbon strip along a centre line (OSM roads).
fn draw_ribbon(r: &mut SwRender3D, pts: &[[f64; 2]], half: f32, y: f32, color: u32) {
    for w in pts.windows(2) {
        let dx = (w[1][0] - w[0][0]) as f32;
        let dy = (w[1][1] - w[0][1]) as f32;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1e-3 {
            continue;
        }
        let nx = -dy / len * half;
        let ny = dx / len * half;
        let a = [w[0][0] as f32 + nx, w[0][1] as f32 + ny, y];
        let b = [w[0][0] as f32 - nx, w[0][1] as f32 - ny, y];
        let c = [w[1][0] as f32 - nx, w[1][1] as f32 - ny, y];
        let d = [w[1][0] as f32 + nx, w[1][1] as f32 + ny, y];
        fill_world(r, &[a, b, c, d], color);
    }
}

/// Extruded building: shaded walls + roof, straight into the z-buffer.
fn draw_building(
    r: &mut SwRender3D,
    b: &mapkit::scene::ExtractedBuildingData,
    cam_pos: glam::Vec3,
    max_d: f32,
) {
    let pts = &b.footprint;
    if pts.len() < 3 {
        return;
    }
    let n = pts.len();
    let h = b.height.max(1.5).min(150.0);
    let h0 = b.min_height.max(0.0).min(h - 1.0);

    // distance reject on centroid
    let mut cx = 0.0f64;
    let mut cy = 0.0f64;
    for p in pts {
        cx += p[0];
        cy += p[1];
    }
    cx /= n as f64;
    cy /= n as f64;
    let ddx = cx as f32 - cam_pos.x;
    let ddz = cy as f32 - cam_pos.z;
    if (ddx * ddx + ddz * ddz).sqrt() > max_d {
        return;
    }

    for i in 0..n {
        let a = pts[i];
        let c = pts[(i + 1) % n];
        let shade = if (c[1] - a[1]).abs() > (c[0] - a[0]).abs() {
            172
        } else {
            140
        };
        let corners = [
            [a[0] as f32, a[1] as f32, h0],
            [c[0] as f32, c[1] as f32, h0],
            [c[0] as f32, c[1] as f32, h],
            [a[0] as f32, a[1] as f32, h],
        ];
        fill_world(r, &corners, mapkit::draw::rgb(shade, shade - 6, shade - 12));
    }

    let roof: Vec<[f32; 3]> = pts.iter().map(|p| [p[0] as f32, p[1] as f32, h]).collect();
    fill_world(r, &roof, mapkit::draw::rgb(202, 196, 186));
}

/// The 2D plan: ortho top-down through `Render2D` — kit colours, tiles under.
fn render_plan(
    scene: &mapkit::scene::MapScene,
    out: &str,
    tiles: &[((u32, i32, i32), TileBitmap, [f64; 2], [f64; 2])],
    name: &str,
    w: usize,
    h: usize,
    scale: f64,
    with_tiles: bool,
) {
    let mut frame = Frame::new(w, h, [246, 244, 238]);
    let cam = OrthoCam {
        center: [0.0, 0.0],
        scale,
        w,
        h,
    };

    // basemap tiles (axis-aligned blit, north up). Screen rect: a = SW
    // corner (larger y), b = NE (smaller y) — clip the rect to the frame,
    // don't test corner order.
    if with_tiles {
        for (_k, bmp, w0, w1) in tiles {
            let a = cam.project([w0[0], w1[1]]);
            let b = cam.project([w1[0], w0[1]]);
            let (ax, ay) = (a[0], a[1]);
            let (bx, by) = (b[0], b[1]);
            let x0 = ax.max(0.0) as i64;
            let y0 = by.max(0.0) as i64;
            let x1 = (bx.min(frame.w as f32)) as i64;
            let y1 = (ay.min(frame.h as f32)) as i64;
            if x0 >= x1 || y0 >= y1 {
                continue;
            }
            let tw = (bx - ax).max(1.0);
            let th = (ay - by).max(1.0);
            for py in y0..y1 {
                let v = (py as f32 - by) / th;
                for px in x0..x1 {
                    let u = (px as f32 - ax) / tw;
                    let c = bmp.sample(u, v);
                    let fx = px as usize;
                    let fy = py as usize;
                    if fx < frame.w && fy < frame.h {
                        let o = (fy * frame.w + fx) * 3;
                        frame.color[o] = c[0];
                        frame.color[o + 1] = c[1];
                        frame.color[o + 2] = c[2];
                        frame.z[fy * frame.w + fx] = 2.0;
                    }
                }
            }
        }
    }

    let mut r = SwRender2D { frame: &mut frame, cam };

    // ground cover
    for g in scene.ground.iter().filter(|_| !skipped("ground")) {
        let c = g.cover.color_rgb();
        r.fill_polygon(&g.points, mapkit::draw::rgb(c[0], c[1], c[2]));
    }

    // OSM roads
    for road in scene.extracted.roads.iter().filter(|_| !skipped("osmroads")) {
        if road.points.len() < 2 {
            continue;
        }
        r.stroke_polyline(&road.points, (road.width * scale) as f32, mapkit::draw::rgb(250, 248, 240));
        r.stroke_polyline(&road.points, (road.width * scale * 0.6) as f32, mapkit::draw::rgb(252, 200, 90));
    }

    // building footprints
    for b in scene.extracted.buildings.iter().filter(|_| !skipped("buildings")) {
        r.fill_polygon(&b.footprint, mapkit::draw::rgb(196, 188, 176));
    }

    // drawn roads through the kit
    if !skipped("roads") {
        mapkit::draw::road2d::draw_roads_2d(&mut r, &scene.roads);
    }

    // parcels — the property lines
    for parcel in scene.parcels.iter().filter(|_| !skipped("parcels")) {
        let [cr, cg, cb] = parcel.color;
        if parcel.is_valid() && parcel.filled {
            r.fill_polygon(&parcel.points, mapkit::draw::rgb(cr, cg, cb));
        }
        let mut ring = parcel.points.clone();
        if !ring.is_empty() {
            ring.push(ring[0]);
        }
        r.stroke_polyline(&ring, 3.0, mapkit::draw::rgb(cr, cg, cb));
    }

    let path = format!("{out}/{name}");
    if let Err(e) = frame.save_png(&path) {
        eprintln!("save {path}: {e}");
    } else {
        println!("render → {path}");
    }
}

#[cfg(test)]
mod fill_tests {
    use super::*;
    use sw::{Cam3, Frame, SwRender3D};

    /// A 20 m-wide strip drawn through fill_world must actually fill
    /// (hundreds of pixels), not collapse to a hairline.
    #[test]
    fn wide_strip_fills() {
        // a road-like strip: 1.6 km long, 18 m wide, seen from 2.6 km
        let mut frame = Frame::new(1600, 1000, [198, 206, 190]);
        let cam = Cam3::orbit(glam::Vec3::ZERO, 0.75, 0.62, 2600.0, 1600, 1000);
        {
            let mut r = SwRender3D::new(&mut frame, cam);
            let strip = vec![
                [-800.0, -9.0, 0.3],
                [800.0, -9.0, 0.3],
                [800.0, 9.0, 0.3],
                [-800.0, 9.0, 0.3],
            ];
            fill_world(&mut r, &strip, mapkit::draw::rgb(255, 0, 0));
        }
        let reds = frame
            .color
            .chunks(3)
            .filter(|c| c[0] > 200 && c[1] < 80 && c[2] < 80)
            .count();
        assert!(reds > 1500, "strip filled only {reds} red pixels");
    }

    /// The full demo road pass exactly as render_3d does it — shekilango's
    /// asphalt surface must survive the ground, the markings and the z-buffer.
    #[test]
    fn demo_road_pass_fills() {
        let scene = sinza::sinza_demo_scene();
        let mut frame = Frame::new(1600, 1000, [122, 166, 205]);
        let cam = Cam3::orbit(glam::Vec3::ZERO, 0.75, 0.62, 2600.0, 1600, 1000);
        {
            let mut r = SwRender3D::new(&mut frame, cam);
            let ext = 6000.0f32;
            let ground = [
                [-ext, -ext, 0.0],
                [ext, -ext, 0.0],
                [ext, ext, 0.0],
                [-ext, ext, 0.0],
            ];
            fill_world(&mut r, &ground, mapkit::draw::rgb(198, 206, 190));
            for road in &scene.roads {
                let road = road.clone();
                mapkit::draw::road3d::draw_road_3d(&mut r, &road);
            }
        }
        let asphalt = frame
            .color
            .chunks(3)
            .filter(|c| c[0] < 90 && c[1] < 90 && c[2] < 100)
            .count();
        assert!(asphalt > 2000, "roads painted only {asphalt} asphalt px");
    }
}
