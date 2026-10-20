//! egui texture cache for raster map tiles, keyed by tile index, each with
//! its world-metre bounds so the plan painter can place them.

use std::collections::HashMap;

use egui::{ColorImage, TextureHandle, TextureOptions};

use mapkit::tiles::TileImage;

/// One cached tile: GPU texture + where it sits on the ground plane.
pub struct CachedTile {
    pub texture: TextureHandle,
    /// world-metre north-west corner (x_min, y_max)
    pub w0: [f64; 2],
    /// world-metre south-east corner (x_max, y_min)
    pub w1: [f64; 2],
}

#[derive(Default)]
pub struct TileTextures {
    map: HashMap<(u32, i32, i32), CachedTile>,
}

impl TileTextures {
    pub fn contains(&self, key: (u32, i32, i32)) -> bool {
        self.map.contains_key(&key)
    }

    pub fn insert(
        &mut self,
        ctx: &egui::Context,
        key: (u32, i32, i32),
        img: TileImage,
        w0: [f64; 2],
        w1: [f64; 2],
    ) {
        let name = format!("tile_{}_{}_{}", key.0, key.1, key.2);
        let size = [img.width as usize, img.height as usize];
        let color = ColorImage::from_rgba_unmultiplied(size, &img.pixels);
        let texture = ctx.load_texture(&name, color, TextureOptions::NEAREST);
        self.map.insert(key, CachedTile { texture, w0, w1 });
    }

    pub fn retain(&mut self, wanted: &HashMap<(u32, i32, i32), ()>) {
        self.map.retain(|k, _| wanted.contains_key(k));
    }

    pub fn iter(&self) -> impl Iterator<Item = (&(u32, i32, i32), &CachedTile)> {
        self.map.iter()
    }
}
