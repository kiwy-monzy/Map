//! Render a 256×256 PNG tile in openstreetmap-carto colors.
//!
//! Geometry + styling are decided once per tile into a `PaintCmd` list, which
//! is then rasterized either on the GPU (vello/wgpu, feature `gpu`) or on the
//! CPU (tiny-skia). Labels are always drawn on the CPU after downsampling so
//! text looks identical on both paths.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use fontdue::{Font, FontSettings};
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, StrokeDash, Transform,
};

use crate::mercator::{project, tile_bounds, TILE_SIZE};
use crate::osm::{AreaKind, Coords, FeatureClass, MapData};
use crate::palette::Palette;
use crate::style;

/// Supersampling factor: rendering happens at TILE_SIZE * SS, then is
/// box-downsampled to TILE_SIZE.
pub const SS: f32 = 2.0;

/// GPU selection policy (only effective with the `gpu` feature).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuMode {
    /// Prefer Vulkan, fall back to other backends, then CPU.
    Auto,
    /// Only accept a Vulkan adapter, otherwise CPU.
    Vulkan,
    /// Never use the GPU.
    Off,
}

/// One rasterization primitive in supersampled canvas coordinates.
#[derive(Clone, Debug)]
pub struct PaintCmd {
    /// Polyline / polygon vertices.
    pub points: Arc<Vec<(f32, f32)>>,
    /// Close the path (filled areas).
    pub closed: bool,
    /// 0xRRGGBB.
    pub color: u32,
    pub alpha: f32,
    /// Stroke width in canvas px; `0.0` means fill.
    pub width: f32,
    pub cap: CapKind,
    pub join: JoinKind,
    /// Alternating on/off dash lengths in canvas px.
    pub dash: Option<Vec<f32>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapKind {
    Butt,
    Round,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinKind {
    Bevel,
    Round,
}

impl PaintCmd {
    fn fill(points: Vec<(f32, f32)>, color: u32) -> Self {
        Self {
            points: Arc::new(points),
            closed: true,
            color,
            alpha: 1.0,
            width: 0.0,
            cap: CapKind::Butt,
            join: JoinKind::Bevel,
            dash: None,
        }
    }

    fn stroke(
        points: Arc<Vec<(f32, f32)>>,
        color: u32,
        alpha: f32,
        width: f32,
        cap: CapKind,
        join: JoinKind,
        dash: Option<Vec<f32>>,
    ) -> Self {
        Self {
            points,
            closed: false,
            color,
            alpha,
            width,
            cap,
            join,
            dash,
        }
    }
}

#[derive(Clone)]
pub struct LabelPlacement {
    pub rect: (f32, f32, f32, f32),
    pub text: String,
    pub rank: u8,
}

struct GlyphRun {
    /// left of run
    x: f32,
    /// top of run (bitmap top)
    y: f32,
    w: f32,
    h: f32,
    /// grayscale coverage
    cover: Vec<u8>,
    cw: usize,
    ch: usize,
}

pub struct Renderer {
    data: Arc<MapData>,
    palette: Arc<Palette>,
    regular: Font,
    bold: Font,
    #[cfg(feature = "gpu")]
    gpu: Option<crate::gpu::GpuContext>,
    /// Set after the first GPU error; all subsequent tiles use the CPU.
    gpu_failed: AtomicBool,
}

impl Renderer {
    pub fn new(
        data: Arc<MapData>,
        palette: Arc<Palette>,
        gpu_mode: GpuMode,
        font_regular: &str,
        font_bold: &str,
    ) -> anyhow::Result<Self> {
        let regular = load_font(font_regular)?;
        let bold = if font_bold != font_regular && std::path::Path::new(font_bold).exists() {
            load_font(font_bold)?
        } else {
            load_font(font_regular)?
        };

        #[cfg(feature = "gpu")]
        let gpu = match gpu_mode {
            GpuMode::Off => {
                tracing::info!("GPU disabled (--gpu off); using CPU rasterization");
                None
            }
            mode => match crate::gpu::detect(mode) {
                Some(ctx) => Some(ctx),
                None => {
                    tracing::warn!("no usable GPU adapter found; using CPU rasterization");
                    None
                }
            },
        };
        #[cfg(not(feature = "gpu"))]
        {
            let _ = gpu_mode;
            tracing::info!("built without the `gpu` feature; using CPU rasterization");
        }

        Ok(Self {
            data,
            palette,
            regular,
            bold,
            #[cfg(feature = "gpu")]
            gpu,
            gpu_failed: AtomicBool::new(false),
        })
    }

    pub fn render_tile(
        &self,
        z: u8,
        x: u32,
        y: u32,
    ) -> anyhow::Result<(Vec<u8>, Vec<LabelPlacement>)> {
        let (w, s, e, n) = tile_bounds(z, x, y);
        let pad_x = (e - w) * 0.2;
        let pad_y = (n - s) * 0.2;
        let (pw, ps, pe, pn) = (w - pad_x, s - pad_y, e + pad_x, n + pad_y);

        let cmds = self.build_tile_commands(z, x, y, pw, ps, pe, pn);
        let pixmap = self.rasterize(&cmds)?;
        // downsample geometry first, then draw labels crisply at 1x
        let mut out = downsample(&pixmap, 256, 256);

        let mut label_ids = self.data.query_labels(z, pw, ps, pe, pn);
        let mut placements: Vec<LabelPlacement> = Vec::new();
        let mut taken: Vec<(f32, f32, f32, f32)> = Vec::new();
        let mut placed_names: Vec<(String, f32, f32)> = Vec::new();
        label_ids.sort_by_key(|&i| (self.data.labels[i].rank, self.data.labels[i].name.len()));
        for i in label_ids {
            let lab = &self.data.labels[i];
            let (px, py) = project(lab.lon, lab.lat, z, x, y, 1.0);
            if px < -80.0 || py < -40.0 || px > TILE_SIZE + 80.0 || py > TILE_SIZE + 40.0 {
                continue;
            }
            // dedup duplicate place nodes (same name within ~60px)
            if placed_names
                .iter()
                .any(|(nm, nx, ny)| *nm == lab.name && (nx - px).hypot(ny - py) < 60.0)
            {
                continue;
            }
            let size = label_size(lab.rank, z);
            let bold = lab.rank <= 1;
            if let Some(placement) =
                self.draw_label(&mut out, &lab.name, px, py, size, lab.rank, bold, &mut taken)
            {
                placements.push(placement);
                placed_names.push((lab.name.clone(), px, py));
            }
        }

        let mut buf = Vec::new();
        {
            let mut encoder = png::Encoder::new(std::io::Cursor::new(&mut buf), 256, 256);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(|e| anyhow::anyhow!("{e}"))?;
            writer
                .write_image_data(out.data())
                .map_err(|e| anyhow::anyhow!("{e}"))?;
        }
        let placements = placements
            .into_iter()
            .map(|p| LabelPlacement {
                rect: (p.rect.0 / SS, p.rect.1 / SS, p.rect.2 / SS, p.rect.3 / SS),
                text: p.text,
                rank: p.rank,
            })
            .collect();
        Ok((buf, placements))
    }

    // -----------------------------------------------------------------------
    // Command building — all carto styling decisions live here.
    // -----------------------------------------------------------------------

    fn build_tile_commands(
        &self,
        z: u8,
        tx: u32,
        ty: u32,
        pw: f64,
        ps: f64,
        pe: f64,
        pn: f64,
    ) -> Vec<PaintCmd> {
        let size = TILE_SIZE * SS;
        let mut cmds = vec![PaintCmd::fill(
            vec![(0.0, 0.0), (size, 0.0), (size, size), (0.0, size)],
            self.palette.land,
        )];

        // areas: landcover, then water
        let area_ids = self.data.query_areas(z, pw, ps, pe, pn);
        let mut landcover = Vec::new();
        let mut water = Vec::new();
        let mut buildings = Vec::new();
        for &i in &area_ids {
            match self.data.areas[i].kind {
                AreaKind::Landcover => landcover.push(i),
                AreaKind::Water => water.push(i),
                AreaKind::Building => buildings.push(i),
            }
        }
        for i in landcover {
            if let Some(cmd) = self.area_fill_cmd(z, tx, ty, i) {
                cmds.push(cmd);
            }
        }
        for i in water {
            if let Some(cmd) = self.area_fill_cmd(z, tx, ty, i) {
                cmds.push(cmd);
            }
        }

        // boundaries (under roads, over land)
        if z >= 4 {
            let line_ids = self.data.query_lines(z, pw, ps, pe, pn);
            for &i in &line_ids {
                if matches!(self.data.lines[i].class, FeatureClass::Boundary { .. }) {
                    self.push_boundary_cmds(&mut cmds, z, tx, ty, i);
                }
            }
        }

        let line_ids = self.data.query_lines(z, pw, ps, pe, pn);
        let mut waterways = Vec::new();
        let mut railways = Vec::new();
        let mut roads: Vec<usize> = Vec::new();
        for &i in &line_ids {
            match &self.data.lines[i].class {
                FeatureClass::Boundary { .. } => {}
                FeatureClass::Waterway { .. } => waterways.push(i),
                FeatureClass::Railway { .. } => railways.push(i),
                FeatureClass::Road { .. } => roads.push(i),
            }
        }

        for &i in &waterways {
            self.push_waterway_cmd(&mut cmds, z, tx, ty, i);
        }

        for i in buildings {
            if let Some(cmd) = self.area_fill_cmd(z, tx, ty, i) {
                cmds.push(cmd);
            }
        }

        for &i in &railways {
            self.push_railway_cmds(&mut cmds, z, tx, ty, i);
        }

        let order = |i: usize| -> u8 {
            match &self.data.lines[i].class {
                FeatureClass::Road { road, .. } => match road {
                    style::RoadClass::Path => 0,
                    style::RoadClass::Track => 1,
                    style::RoadClass::Service => 2,
                    style::RoadClass::Pedestrian => 3,
                    style::RoadClass::Minor => 4,
                    style::RoadClass::Tertiary => 5,
                    style::RoadClass::Secondary => 6,
                    style::RoadClass::Primary => 7,
                    style::RoadClass::Trunk => 8,
                    style::RoadClass::Motorway => 9,
                    style::RoadClass::Other => 4,
                },
                _ => 0,
            }
        };
        roads.sort_by_key(|&i| order(i));

        for &i in &roads {
            self.push_road_cmd(&mut cmds, z, tx, ty, i, true);
        }
        for &i in &roads {
            self.push_road_cmd(&mut cmds, z, tx, ty, i, false);
        }

        cmds
    }

    fn area_fill_cmd(&self, z: u8, tx: u32, ty: u32, idx: usize) -> Option<PaintCmd> {
        let area = &self.data.areas[idx];
        if area.kind == AreaKind::Building && z < 14 {
            return None;
        }
        // skip specks at low zoom
        if z < 10 && area.kind == AreaKind::Landcover && area.outer.len() < 4 {
            return None;
        }
        let pts = project_all(&area.outer, z, tx, ty, SS);
        if pts.len() < 3 {
            return None;
        }
        Some(PaintCmd::fill(pts, area.color))
    }

    /// carto admin.mss: white halo under a translucent purple line that
    /// widens with zoom; solid for country/state, dashed for districts; thin
    /// dashed centerline on country borders from z8.
    fn push_boundary_cmds(&self, cmds: &mut Vec<PaintCmd>, z: u8, tx: u32, ty: u32, idx: usize) {
        let feat = &self.data.lines[idx];
        let FeatureClass::Boundary { level, admin_level } = &feat.class else {
            return;
        };
        if z < *level || z < 4 {
            return;
        }
        let p = &self.palette;
        let al = *admin_level;
        let pts = decimate(&feat.coords, z, tx, ty, SS, 0.35);
        if pts.len() < 2 {
            return;
        }
        let pts = Arc::new(pts);

        let mut push = |color: u32, alpha: f32, width_1x: f32, dash_1x: Option<Vec<f32>>| {
            cmds.push(PaintCmd::stroke(
                Arc::clone(&pts),
                color,
                alpha,
                width_1x * SS,
                CapKind::Butt,
                JoinKind::Bevel,
                dash_1x.map(|v| v.into_iter().map(|d| d * SS).collect()),
            ));
        };

        let white = 0xffffff;
        if al <= 2 {
            // country border (admin_level=2)
            let w = match z {
                4 => 1.2,
                5 => 1.5,
                6 => 1.8,
                7 => 2.2,
                8 => 3.0,
                9 => 3.5,
                10 => 4.5,
                11 => 5.5,
                12 => 6.0,
                13 => 7.0,
                _ => 8.0,
            };
            let col = if z >= 10 { p.admin_wide } else { p.admin_boundaries };
            push(white, 1.0, if z >= 8 { w + 3.0 } else { w + 1.5 }, None);
            push(col, 0.55, w, None);
            if z >= 8 {
                let nw = match z {
                    8 => 0.6,
                    9 => 0.8,
                    10 => 1.0,
                    11 => 1.2,
                    12 | 13 => 1.4,
                    _ => 1.8,
                };
                let dash = if z >= 14 {
                    Some(vec![36.0, 2.0, 8.0, 2.0])
                } else if z >= 12 {
                    Some(vec![27.0, 1.5, 6.0, 1.5])
                } else if z >= 10 {
                    Some(vec![18.0, 1.0, 4.0, 1.0])
                } else {
                    None
                };
                push(white, 1.0, nw + 1.4, None);
                push(p.admin_narrow, 0.75, nw, dash);
            }
        } else if al <= 4 {
            // state / region (admin_level 3–4)
            let w = match z {
                4 => 0.4,
                5 => 0.5,
                6 => 0.6,
                7 => 0.8,
                8 => 1.0,
                9 => 1.5,
                10 => 2.0,
                11 => 2.8,
                12 => 3.0,
                13 => 3.5,
                _ => 4.0,
            };
            let col = if z >= 10 { p.admin_wide } else { p.admin_boundaries };
            push(white, 1.0, w + 1.2, None);
            push(col, 0.5, w, None);
        } else if al <= 6 {
            // district (admin_level 5–6), dashed per carto
            let (w, dash) = match z {
                8 => (0.6, Some(vec![4.0, 0.6, 2.0, 0.6])),
                9 => (0.8, Some(vec![6.0, 1.0, 3.0, 1.0])),
                10 => (1.2, Some(vec![10.0, 1.5, 4.5, 1.5])),
                11 => (1.7, None),
                12 | 13 => (2.1, Some(vec![16.0, 2.0, 6.0, 2.0])),
                _ => (2.4, Some(vec![20.0, 2.0, 8.0, 2.0])),
            };
            push(white, 1.0, w + 1.0, None);
            push(p.admin_boundaries, 0.5, w, dash);
        } else {
            // minor (admin_level 7+)
            if z < 11 {
                return;
            }
            let (w, dash) = match z {
                11 => (1.2, Some(vec![6.0, 1.5, 1.5, 1.5])),
                12 | 13 => (1.5, Some(vec![9.0, 2.0, 2.0, 2.0])),
                _ => (1.8, Some(vec![12.0, 2.0, 3.0, 2.0])),
            };
            push(white, 1.0, w + 0.8, None);
            push(p.admin_boundaries, 0.5, w, dash);
        }
    }

    fn push_waterway_cmd(&self, cmds: &mut Vec<PaintCmd>, z: u8, tx: u32, ty: u32, idx: usize) {
        let feat = &self.data.lines[idx];
        let FeatureClass::Waterway { kind, .. } = &feat.class else {
            return;
        };
        if z < style::min_zoom_waterway(kind) {
            return;
        }
        let w = style::waterway_width(kind, z);
        let pts = decimate(&feat.coords, z, tx, ty, SS, min_px_for(z));
        if pts.len() < 2 {
            return;
        }
        cmds.push(PaintCmd::stroke(
            Arc::new(pts),
            self.palette.water,
            1.0,
            w * SS,
            CapKind::Round,
            JoinKind::Round,
            None,
        ));
    }

    /// carto: solid thin gray line below z12; dark line with white dashes above.
    fn push_railway_cmds(&self, cmds: &mut Vec<PaintCmd>, z: u8, tx: u32, ty: u32, idx: usize) {
        let feat = &self.data.lines[idx];
        if !matches!(feat.class, FeatureClass::Railway { .. }) {
            return;
        }
        if z < 8 {
            return;
        }
        let (color, width) = if z < 12 {
            (self.palette.rail_low_zoom, 0.8)
        } else {
            let w = match z {
                12 => 2.0,
                13..=17 => 3.0,
                _ => 4.0,
            };
            (self.palette.rail_color, w)
        };
        let pts = Arc::new(decimate(&feat.coords, z, tx, ty, SS, min_px_for(z)));
        if pts.len() < 2 {
            return;
        }
        cmds.push(PaintCmd::stroke(
            Arc::clone(&pts),
            color,
            1.0,
            width * SS,
            CapKind::Round,
            JoinKind::Round,
            None,
        ));
        if z >= 12 {
            let wd = if z >= 13 { 1.0 } else { 0.75 };
            cmds.push(PaintCmd::stroke(
                Arc::clone(&pts),
                0xffffff,
                1.0,
                wd * SS,
                CapKind::Butt,
                JoinKind::Round,
                Some(vec![8.0 * SS, 8.0 * SS]),
            ));
        }
    }

    fn push_road_cmd(
        &self,
        cmds: &mut Vec<PaintCmd>,
        z: u8,
        tx: u32,
        ty: u32,
        idx: usize,
        casing_pass: bool,
    ) {
        let feat = &self.data.lines[idx];
        let FeatureClass::Road {
            road,
            bridge,
            tunnel,
            ..
        } = &feat.class
        else {
            return;
        };
        if z < road.min_zoom() {
            return;
        }
        let p = &self.palette;
        let (mut fill, casing) = road.colors(z, p);
        if *tunnel {
            fill = road.tunnel_fill(p);
        }
        let width = road.width(z, p) * SS;
        let pts = decimate(&feat.coords, z, tx, ty, SS, min_px_for(z));
        if pts.len() < 2 {
            return;
        }
        let pts = Arc::new(pts);

        if casing_pass {
            let col = if *bridge {
                p.bridge_casing
            } else if *tunnel {
                p.tunnel_casing
            } else {
                casing
            };
            let cw = road.casing_width(z, p) * SS;
            let cw = if *bridge { cw.max(width + 2.0) } else { cw };
            cmds.push(PaintCmd::stroke(
                pts,
                col,
                1.0,
                cw,
                CapKind::Round,
                JoinKind::Round,
                None,
            ));
        } else {
            cmds.push(PaintCmd::stroke(
                pts,
                fill,
                1.0,
                width,
                CapKind::Round,
                JoinKind::Round,
                None,
            ));
        }
    }

    // -----------------------------------------------------------------------
    // Rasterization backends
    // -----------------------------------------------------------------------

    fn rasterize(&self, cmds: &[PaintCmd]) -> anyhow::Result<Pixmap> {
        let size = (TILE_SIZE * SS) as u32;
        #[cfg(feature = "gpu")]
        if !self.gpu_failed.load(Ordering::Relaxed) {
            if let Some(gpu) = &self.gpu {
                match gpu.render(cmds, size) {
                    Ok(pixels) => {
                        return tiny_skia::IntSize::from_wh(size, size)
                            .and_then(|s| Pixmap::from_vec(pixels, s))
                            .ok_or_else(|| anyhow::anyhow!("GPU returned bad pixel buffer"))
                    }
                    Err(err) => {
                        tracing::warn!(?err, "GPU render failed; falling back to CPU rasterization");
                        self.gpu_failed.store(true, Ordering::Relaxed);
                    }
                }
            }
        }
        let mut pixmap = Pixmap::new(size, size).expect("pixmap");
        draw_cpu(&mut pixmap, cmds);
        Ok(pixmap)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_label(
        &self,
        pixmap: &mut Pixmap,
        text: &str,
        cx: f32,
        cy: f32,
        size: f32,
        rank: u8,
        use_bold: bool,
        taken: &mut Vec<(f32, f32, f32, f32)>,
    ) -> Option<LabelPlacement> {
        if text.is_empty() {
            return None;
        }
        let font = if use_bold { &self.bold } else { &self.regular };

        // Build horizontal glyph run with proper baseline
        let ascent = size * 0.8;
        let descent = size * 0.25;
        let line_h = ascent + descent;

        let mut runs: Vec<GlyphRun> = Vec::new();
        let mut pen_x = 0.0f32;
        for ch in text.chars() {
            if ch == ' ' {
                pen_x += size * 0.32;
                continue;
            }
            let (metrics, bitmap) = font.rasterize(ch, size);
            if metrics.width > 0 && metrics.height > 0 {
                // y: baseline at `ascent`; bitmap top is ascent - height + yMax approximation
                // fontdue height is bitmap height; place so visual center sits on mid of em
                let top = ascent - metrics.height as f32 - metrics.ymin as f32;
                runs.push(GlyphRun {
                    x: pen_x + metrics.xmin as f32,
                    y: top,
                    w: metrics.width as f32,
                    h: metrics.height as f32,
                    cover: bitmap,
                    cw: metrics.width,
                    ch: metrics.height,
                });
            }
            pen_x += metrics.advance_width;
        }
        if runs.is_empty() || pen_x < 1.0 {
            return None;
        }

        let total_w = pen_x.ceil();
        let pad = 3.0 * SS;
        let x0 = cx - total_w / 2.0;
        let y0 = cy - line_h / 2.0;
        let rect = (x0 - pad, y0 - pad, total_w + pad * 2.0, line_h + pad * 2.0);

        // never emit a label that would be clipped at the tile edge
        let pwf = pixmap.width() as f32;
        let phf = pixmap.height() as f32;
        if rect.0 < 0.0 || rect.1 < 0.0 || rect.0 + rect.2 > pwf || rect.1 + rect.3 > phf {
            return None;
        }
        for t in taken.iter() {
            if rects_overlap(rect, *t) {
                return None;
            }
        }

        // palette-driven label colors (carto placenames/roads/water)
        let p = &self.palette;
        let text_rgb: [u8; 3] = if rank == 0 {
            hex_rgb(p.country_label)
        } else if rank == 14 {
            hex_rgb(p.water_text)
        } else if matches!(rank, 4 | 7 | 10 | 12 | 13 | 15) {
            hex_rgb(p.road_text)
        } else if rank == 11 {
            hex_rgb(p.place_text_light)
        } else {
            hex_rgb(p.place_text)
        };

        let pw = pixmap.width() as i32;
        let ph = pixmap.height() as i32;
        let data = pixmap.data_mut();

        // halo: 12-direction offset, palette radius/opacity (carto halo)
        let hr = self.palette.halo_radius * 1.15;
        for (dx, dy) in [
            (-hr, 0.0f32),
            (hr, 0.0),
            (0.0, -hr),
            (0.0, hr),
            (-hr * 0.7, -hr * 0.7),
            (hr * 0.7, -hr * 0.7),
            (-hr * 0.7, hr * 0.7),
            (hr * 0.7, hr * 0.7),
            (-hr * 1.1, 0.0),
            (hr * 1.1, 0.0),
            (0.0, -hr * 1.1),
            (0.0, hr * 1.1),
        ] {
            blit_run(
                data,
                pw,
                ph,
                &runs,
                x0 + dx,
                y0 + dy,
                [255, 255, 255],
                self.palette.halo_fill[3],
            );
        }
        blit_run(data, pw, ph, &runs, x0, y0, text_rgb, 1.0);

        taken.push(rect);
        Some(LabelPlacement {
            rect,
            text: text.to_string(),
            rank,
        })
    }
}

fn project_all(coords: &Coords, z: u8, tx: u32, ty: u32, scale: f32) -> Vec<(f32, f32)> {
    coords
        .iter()
        .map(|&(lon, lat)| project(lon, lat, z, tx, ty, scale))
        .collect()
}

fn min_px_for(z: u8) -> f32 {
    match z {
        0..=8 => 1.0,
        9..=11 => 0.7,
        12..=14 => 0.5,
        _ => 0.3,
    }
}

/// CPU rasterization backend (tiny-skia).
fn draw_cpu(pixmap: &mut Pixmap, cmds: &[PaintCmd]) {
    for cmd in cmds {
        let mut pb = PathBuilder::new();
        let Some(&(x0, y0)) = cmd.points.first() else {
            continue;
        };
        pb.move_to(x0, y0);
        for &(px, py) in &cmd.points[1..] {
            pb.line_to(px, py);
        }
        if cmd.closed {
            pb.close();
        }
        let Some(path) = pb.finish() else { continue };

        let mut paint = Paint::default();
        paint.set_color_rgba8(
            ((cmd.color >> 16) & 0xff) as u8,
            ((cmd.color >> 8) & 0xff) as u8,
            (cmd.color & 0xff) as u8,
            (cmd.alpha * 255.0).round().clamp(0.0, 255.0) as u8,
        );
        paint.anti_alias = true;

        if cmd.width <= 0.0 {
            pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        } else {
            let stroke = Stroke {
                width: cmd.width,
                line_cap: match cmd.cap {
                    CapKind::Butt => LineCap::Butt,
                    CapKind::Round => LineCap::Round,
                },
                line_join: match cmd.join {
                    JoinKind::Bevel => LineJoin::Bevel,
                    JoinKind::Round => LineJoin::Round,
                },
                dash: cmd
                    .dash
                    .as_ref()
                    .and_then(|d| StrokeDash::new(d.clone(), 0.0)),
                ..Stroke::default()
            };
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }
}

fn blit_run(
    data: &mut [u8],
    pw: i32,
    ph: i32,
    runs: &[GlyphRun],
    origin_x: f32,
    origin_y: f32,
    color: [u8; 3],
    alpha_mul: f32,
) {
    for run in runs {
        let bx = origin_x + run.x;
        let by = origin_y + run.y;
        for row in 0..run.ch {
            for col in 0..run.cw {
                let a = run.cover[row * run.cw + col];
                if a == 0 {
                    continue;
                }
                let px = (bx + col as f32).round() as i32;
                let py = (by + row as f32).round() as i32;
                if px < 0 || py < 0 || px >= pw || py >= ph {
                    continue;
                }
                let idx = (py * pw + px) as usize * 4;
                let src_a = f32::from(a) / 255.0 * alpha_mul;
                if src_a <= 0.01 {
                    continue;
                }
                for k in 0..3 {
                    let dst = f32::from(data[idx + k]);
                    let src = f32::from(color[k]);
                    data[idx + k] = (src * src_a + dst * (1.0 - src_a)) as u8;
                }
                if data[idx + 3] < 255 {
                    data[idx + 3] = 255;
                }
            }
        }
    }
}

fn label_size(rank: u8, z: u8) -> f32 {
    // carto-inspired sizes (before SS)
    match rank {
        0 => match z {
            0..=4 => 11.0,
            5..=7 => 13.0,
            8..=10 => 15.0,
            _ => 16.0,
        },
        1 => match z {
            0..=5 => 11.0,
            6..=8 => 13.0,
            9..=11 => 14.0,
            12..=14 => 15.0,
            _ => 14.0,
        },
        3 => match z {
            0..=8 => 11.0,
            9..=11 => 12.0,
            12..=14 => 13.0,
            _ => 13.0,
        },
        5 => match z {
            0..=10 => 10.0,
            11..=13 => 11.0,
            _ => 12.0,
        },
        6 => match z {
            0..=11 => 10.0,
            12..=14 => 11.0,
            _ => 12.0,
        },
        8 => match z {
            0..=13 => 9.5,
            _ => 10.5,
        },
        9 => 10.0,
        _ => 9.5,
    }
}

fn rects_overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 < b.0 + b.2 && a.0 + a.2 > b.0 && a.1 < b.1 + b.3 && a.1 + a.3 > b.1
}

fn hex_rgb(c: u32) -> [u8; 3] {
    [((c >> 16) & 0xff) as u8, ((c >> 8) & 0xff) as u8, (c & 0xff) as u8]
}

fn decimate(coords: &Coords, z: u8, tx: u32, ty: u32, scale: f32, min_px: f32) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(coords.len());
    let mut last: Option<(f32, f32)> = None;
    for &(lon, lat) in coords {
        let (px, py) = project(lon, lat, z, tx, ty, scale);
        match last {
            None => {
                out.push((px, py));
                last = Some((px, py));
            }
            Some((lx, ly)) => {
                let dx = px - lx;
                let dy = py - ly;
                if (dx * dx + dy * dy).sqrt() >= min_px {
                    out.push((px, py));
                    last = Some((px, py));
                }
            }
        }
    }
    if let Some(&(lon, lat)) = coords.last() {
        let p = project(lon, lat, z, tx, ty, scale);
        if let Some(&l) = out.last() {
            if (l.0 - p.0).abs() > 0.01 || (l.1 - p.1).abs() > 0.01 {
                out.push(p);
            }
        }
    }
    if out.len() == 1 {
        if let Some(&(lon, lat)) = coords.iter().nth(1) {
            out.push(project(lon, lat, z, tx, ty, scale));
        }
    }
    out
}

fn downsample(src: &Pixmap, w: u32, h: u32) -> Pixmap {
    let mut dst = Pixmap::new(w, h).expect("dst pixmap");
    let sw = src.width();
    let sh = src.height();
    let fx = sw as f32 / w as f32;
    let fy = sh as f32 / h as f32;
    let sdata = src.data();
    let ddata = dst.data_mut();
    for y in 0..h {
        let y0 = (y as f32 * fy) as u32;
        let y1 = (((y + 1) as f32 * fy) as u32).min(sh);
        for x in 0..w {
            let x0 = (x as f32 * fx) as u32;
            let x1 = (((x + 1) as f32 * fx) as u32).min(sw);
            let mut r = 0u32;
            let mut g = 0u32;
            let mut b = 0u32;
            let mut a = 0u32;
            let mut n = 0u32;
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let i = (yy * sw + xx) as usize * 4;
                    r += u32::from(sdata[i]);
                    g += u32::from(sdata[i + 1]);
                    b += u32::from(sdata[i + 2]);
                    a += u32::from(sdata[i + 3]);
                    n += 1;
                }
            }
            if n == 0 {
                continue;
            }
            let o = (y * w + x) as usize * 4;
            ddata[o] = (r / n) as u8;
            ddata[o + 1] = (g / n) as u8;
            ddata[o + 2] = (b / n) as u8;
            ddata[o + 3] = (a / n) as u8;
        }
    }
    dst
}

fn load_font(path: &str) -> anyhow::Result<Font> {
    let bytes =
        std::fs::read(path).map_err(|e| anyhow::anyhow!("read font {path}: {e}"))?;
    Font::from_bytes(bytes, FontSettings::default()).map_err(|e| anyhow::anyhow!("{e}"))
}
