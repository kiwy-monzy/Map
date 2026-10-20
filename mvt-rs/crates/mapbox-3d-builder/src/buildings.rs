use glam::Vec3;

#[derive(Debug, Clone)]
pub struct Building {
    pub id: u64,
    pub height: f32,
    pub footprint: Vec<Vec3>,
}

impl Building {
    pub fn new(id: u64, height: f32, footprint: Vec<Vec3>) -> Self {
        Self {
            id,
            height,
            footprint,
        }
    }

    pub fn centroid(&self) -> Vec3 {
        if self.footprint.is_empty() {
            return Vec3::ZERO;
        }
        let sum: Vec3 = self.footprint.iter().copied().sum();
        sum / self.footprint.len() as f32
    }
}

#[derive(Debug, Clone)]
pub struct TileBuildings {
    pub tile_x: i32,
    pub tile_y: i32,
    pub zoom: u32,
    pub buildings: Vec<Building>,
}

impl TileBuildings {
    pub fn new(tile_x: i32, tile_y: i32, zoom: u32) -> Self {
        Self {
            tile_x,
            tile_y,
            zoom,
            buildings: Vec::new(),
        }
    }
}
