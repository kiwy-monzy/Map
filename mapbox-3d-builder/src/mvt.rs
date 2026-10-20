use anyhow::Result;
use glam::Vec3;
use prost::Message;

include!(concat!(env!("OUT_DIR"), "/vector_tile.rs"));

use crate::buildings::{Building, TileBuildings};

pub fn parse_tile(data: &[u8], tile_x: i32, tile_y: i32, zoom: u32) -> Result<TileBuildings> {
    let tile = Tile::decode(data)?;
    let mut tile_buildings = TileBuildings::new(tile_x, tile_y, zoom);

    for layer in &tile.layers {
        if layer.name != "building" {
            continue;
        }

        let keys: Vec<&str> = layer.keys.iter().map(|s| s.as_str()).collect();

        for feature in &layer.features {
            let mut height = 3.0_f32;
            let id = feature.id.unwrap_or(0);

            for window in feature.tags.chunks(2) {
                if let (Some(&key_idx), Some(&val_idx)) = (window.first(), window.get(1)) {
                    if let (Some(key), Some(value)) = (keys.get(key_idx as usize), layer.values.get(val_idx as usize)) {
                        if *key == "height" || *key == "render_height" {
                            if let Some(v) = value.float_value {
                                height = v;
                            } else if let Some(v) = value.double_value {
                                height = v as f32;
                            } else if let Some(v) = value.int_value {
                                height = v as f32;
                            } else if let Some(v) = value.uint_value {
                                height = v as f32;
                            } else if let Some(s) = &value.string_value {
                                if let Ok(v) = s.parse::<f32>() {
                                    height = v;
                                }
                            }
                        }
                    }
                }
            }

            if feature.r#type == Some(tile::GeomType::Polygon as i32) {
                if let Some(footprint) = decode_polygon(&feature.geometry) {
                    if !footprint.is_empty() {
                        let building = Building::new(id, height, footprint);
                        tile_buildings.buildings.push(building);
                    }
                }
            }
        }
    }

    Ok(tile_buildings)
}

fn decode_polygon(geometry: &[u32]) -> Option<Vec<Vec3>> {
    let mut points = Vec::new();
    let mut cursor_x = 0_i32;
    let mut cursor_y = 0_i32;

    let mut iter = geometry.iter();
    let mut current_ring = Vec::new();

    while let Some(&command_id) = iter.next() {
        let command = command_id & 0x7;
        let count = (command_id >> 3) as usize;

        match command {
            1 => { // MoveTo
                for _ in 0..count {
                    let dx = decode_zigzag(*iter.next()?);
                    let dy = decode_zigzag(*iter.next()?);
                    cursor_x += dx;
                    cursor_y += dy;

                    if !current_ring.is_empty() {
                        points.push(std::mem::take(&mut current_ring));
                    }
                    current_ring = vec![cursor_to_point(cursor_x, cursor_y)];
                }
            }
            2 => { // LineTo
                for _ in 0..count {
                    let dx = decode_zigzag(*iter.next()?);
                    let dy = decode_zigzag(*iter.next()?);
                    cursor_x += dx;
                    cursor_y += dy;
                    current_ring.push(cursor_to_point(cursor_x, cursor_y));
                }
            }
            7 => { // ClosePath
                if !current_ring.is_empty() {
                    current_ring.push(current_ring[0]);
                    points.push(std::mem::take(&mut current_ring));
                }
            }
            _ => return None,
        }
    }

    if !current_ring.is_empty() {
        points.push(current_ring);
    }

    points.into_iter().max_by_key(|ring| {
        let area: f32 = ring.windows(2).map(|w| w[0].x * w[1].z - w[1].x * w[0].z).sum();
        (area.abs() * 1000.0) as i32
    })
}

fn decode_zigzag(value: u32) -> i32 {
    ((value >> 1) as i32) ^ (-((value & 1) as i32))
}

fn cursor_to_point(x: i32, y: i32) -> Vec3 {
    Vec3::new(x as f32 / 4096.0, 0.0, y as f32 / 4096.0)
}
