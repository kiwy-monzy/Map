//! Data-driven cartographic palette loaded from `assets/palette/carto.toml`.
//! Base colors come from TOML; derived colors (darken/lighten/saturate chains
//! matching openstreetmap-carto's `.mss` formulas) are computed at load time.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

// ---------------------------------------------------------------------------
// HSL color math (Mapbox/Carto semantics: amount = percentage points, 0.0–1.0)
// ---------------------------------------------------------------------------

/// Convert sRGB (0–255) to HSL with h,s,l in 0.0–1.0.
pub fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - rf).abs() < f32::EPSILON {
        (gf - bf) / d + if gf < bf { 6.0 } else { 0.0 }
    } else if (max - gf).abs() < f32::EPSILON {
        (bf - rf) / d + 2.0
    } else {
        (rf - gf) / d + 4.0
    } / 6.0;
    (h.rem_euclid(1.0), s, l)
}

/// Convert HSL (h,s,l in 0.0–1.0) to sRGB bytes.
pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    if s.abs() < f32::EPSILON {
        let v = (l * 255.0).round() as u8;
        return (v, v, v);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue2rgb = |p: f32, q: f32, mut t: f32| -> f32 {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    let r = hue2rgb(p, q, h + 1.0 / 3.0);
    let g = hue2rgb(p, q, h);
    let b = hue2rgb(p, q, h - 1.0 / 3.0);
    (
        (r * 255.0).round().clamp(0.0, 255.0) as u8,
        (g * 255.0).round().clamp(0.0, 255.0) as u8,
        (b * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn hex_to_rgb(hex: u32) -> (u8, u8, u8) {
    (((hex >> 16) & 0xff) as u8, ((hex >> 8) & 0xff) as u8, (hex & 0xff) as u8)
}

fn rgb_to_hex(r: u8, g: u8, b: u8) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// Reduce HSL lightness by `amount` (0.0–1.0 = percentage points).
pub fn darken(hex: u32, amount: f32) -> u32 {
    let (r, g, b) = hex_to_rgb(hex);
    let (h, s, l) = rgb_to_hsl(r, g, b);
    let (r, g, b) = hsl_to_rgb(h, s, (l - amount).clamp(0.0, 1.0));
    rgb_to_hex(r, g, b)
}

/// Increase HSL lightness by `amount` (0.0–1.0).
pub fn lighten(hex: u32, amount: f32) -> u32 {
    let (r, g, b) = hex_to_rgb(hex);
    let (h, s, l) = rgb_to_hsl(r, g, b);
    let (r, g, b) = hsl_to_rgb(h, s, (l + amount).clamp(0.0, 1.0));
    rgb_to_hex(r, g, b)
}

/// Increase HSL saturation by `amount` (0.0–1.0).
pub fn saturate(hex: u32, amount: f32) -> u32 {
    let (r, g, b) = hex_to_rgb(hex);
    let (h, s, l) = rgb_to_hsl(r, g, b);
    let (r, g, b) = hsl_to_rgb(h, (s + amount).clamp(0.0, 1.0), l);
    rgb_to_hex(r, g, b)
}

/// Decrease HSL saturation by `amount` (0.0–1.0).
pub fn desaturate(hex: u32, amount: f32) -> u32 {
    let (r, g, b) = hex_to_rgb(hex);
    let (h, s, l) = rgb_to_hsl(r, g, b);
    let (r, g, b) = hsl_to_rgb(h, (s - amount).clamp(0.0, 1.0), l);
    rgb_to_hex(r, g, b)
}

/// Linear RGB blend: t=0 → a, t=1 → b.
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let (ar, ag, ab) = hex_to_rgb(a);
    let (br, bg, bb) = hex_to_rgb(b);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    rgb_to_hex(lerp(ar, br), lerp(ag, bg), lerp(ab, bb))
}

// ---------------------------------------------------------------------------
// TOML schema
// ---------------------------------------------------------------------------

fn parse_hex(s: &str) -> Result<u32> {
    let s = s.trim().trim_start_matches('#');
    u32::from_str_radix(s, 16).with_context(|| format!("invalid hex color #{s}"))
}

#[derive(Debug, Deserialize)]
struct RawPalette {
    base: RawBase,
    landcover: RawLandcover,
    buildings: RawBuildings,
    water: RawWater,
    roads: RawRoads,
    rail: RawRail,
    admin: RawAdmin,
    text: RawText,
}

#[derive(Debug, Deserialize)]
struct RawBase {
    land: String,
    water: String,
    halo_radius: f32,
    halo_fill_rgba: [f32; 4],
}

#[derive(Debug, Deserialize)]
struct RawLandcover {
    grass: String,
    scrub: String,
    forest: String,
    park: String,
    allotments: String,
    orchard: String,
    residential: String,
    retail: String,
    commercial: String,
    industrial: String,
    farmland: String,
    farmyard: String,
    cemetery: String,
    construction: String,
    heath: String,
    sand: String,
    beach: String,
    bare_ground: String,
    mud: String,
    pitch: String,
    golf: String,
    campsite: String,
    quarry: String,
    military: String,
    place_of_worship: String,
    societal: String,
    power: String,
    built_up_z12: String,
    built_up_low: String,
    parking: String,
    rest_area: String,
    transportation_area: String,
    garages: String,
}

#[derive(Debug, Deserialize)]
struct RawBuildings {
    fill: String,
}

#[derive(Debug, Deserialize)]
struct RawWater {
    color: String,
    text: String,
    glacier: String,
    glacier_line: String,
    tunnel_fill: String,
}

#[derive(Debug, Deserialize)]
struct RawRoads {
    motorway: RawMajorRoad,
    trunk: RawMajorRoad,
    primary: RawMajorRoad,
    secondary: RawMajorRoad,
    minor: RawMinorRoad,
    widths: RawWidthTables,
    casing_widths: RawCasingWidths,
}

#[derive(Debug, Deserialize)]
struct RawMajorRoad {
    fill: String,
    casing: String,
    low_zoom_fill: String,
    low_zoom_casing: String,
    shield: String,
}

#[derive(Debug, Deserialize)]
struct RawMinorRoad {
    tertiary_fill: String,
    tertiary_casing: String,
    residential_fill: String,
    residential_casing: String,
    living_street_fill: String,
    pedestrian_fill: String,
    pedestrian_casing: String,
    track_fill: String,
    footway_fill: String,
    cycleway_fill: String,
    steps_fill: String,
    road_fill: String,
    default_casing: String,
    bridge_casing: String,
    tunnel_casing: String,
    aeroway_fill: String,
    platform_fill: String,
}

#[derive(Debug, Deserialize)]
struct RawWidthTables {
    #[serde(default)]
    motorway: HashMap<String, f32>,
    #[serde(default)]
    trunk: HashMap<String, f32>,
    #[serde(default)]
    primary: HashMap<String, f32>,
    #[serde(default)]
    secondary: HashMap<String, f32>,
    #[serde(default)]
    tertiary: HashMap<String, f32>,
    #[serde(default)]
    residential: HashMap<String, f32>,
    #[serde(default)]
    service: HashMap<String, f32>,
    #[serde(default)]
    pedestrian: HashMap<String, f32>,
    #[serde(default)]
    track: HashMap<String, f32>,
    #[serde(default)]
    path: HashMap<String, f32>,
}

#[derive(Debug, Deserialize)]
struct RawCasingWidths {
    major: HashMap<String, f32>,
    secondary: HashMap<String, f32>,
    default: HashMap<String, f32>,
}

#[derive(Debug, Deserialize)]
struct RawRail {
    color: String,
    low_zoom: String,
    casing: String,
    text: String,
}

#[derive(Debug, Deserialize)]
struct RawAdmin {
    boundaries: String,
    narrow: String,
    wide: String,
}

#[derive(Debug, Deserialize)]
struct RawText {
    placenames: String,
    placenames_light: String,
    road_text: String,
    rail_text: String,
    water_text: String,
    halo_opacity: f32,
    place_sizes: RawPlaceSizes,
    road_name_sizes: RawRoadNameSizes,
}

#[derive(Debug, Deserialize)]
struct RawPlaceSizes {
    country_low: f32,
    country_mid: f32,
    country_high: f32,
    city: f32,
    town: f32,
    suburb: f32,
    village: f32,
    neighbourhood: f32,
    hamlet: f32,
    locality: f32,
}

#[derive(Debug, Deserialize)]
struct RawRoadNameSizes {
    motorway: f32,
    trunk: f32,
    primary: f32,
    secondary: f32,
    tertiary: f32,
    minor: f32,
    waterway: f32,
}

// ---------------------------------------------------------------------------
// Runtime palette
// ---------------------------------------------------------------------------

/// Per-road-class fill/casing/tunnel colors + width table.
#[derive(Clone, Debug)]
pub struct RoadStyle {
    pub fill: u32,
    pub casing: u32,
    pub low_zoom_fill: u32,
    pub low_zoom_casing: u32,
    pub tunnel_fill: u32,
    pub shield: u32,
    /// Index = zoom; 0.0 means "not defined at this zoom".
    pub widths: [f32; 21],
}

impl RoadStyle {
    /// Fill width at zoom z; falls back to nearest lower defined zoom, else 0.0.
    pub fn width_at(&self, z: u8) -> f32 {
        let z = (z as usize).min(20);
        for i in (0..=z).rev() {
            if self.widths[i] > 0.0 {
                return self.widths[i];
            }
        }
        0.0
    }
}

/// Fully resolved cartographic palette.
#[derive(Clone, Debug)]
pub struct Palette {
    // base
    pub land: u32,
    pub water: u32,
    pub halo_radius: f32,
    pub halo_fill: [f32; 4],

    // landcover (base + derived)
    pub grass: u32,
    pub scrub: u32,
    pub forest: u32,
    pub park: u32,
    pub allotments: u32,
    pub orchard: u32,
    pub residential_area: u32,
    pub retail: u32,
    pub commercial: u32,
    pub industrial: u32,
    pub farmland: u32,
    pub farmyard: u32,
    pub cemetery: u32,
    pub construction: u32,
    pub heath: u32,
    pub sand: u32,
    pub beach: u32,
    pub bare_ground: u32,
    pub mud: u32,
    pub pitch: u32,
    pub golf: u32,
    pub campsite: u32,
    pub quarry: u32,
    pub military: u32,
    pub place_of_worship: u32,
    pub societal: u32,
    pub power: u32, // derived: darken(industrial, 5%)
    pub built_up_z12: u32,
    pub built_up_low: u32,
    pub parking: u32,
    pub rest_area: u32,
    pub transportation_area: u32,
    pub garages: u32,

    // buildings (derived)
    pub building_fill: u32,
    pub building_line: u32,       // darken(fill, 15%)
    pub building_major_fill: u32, // darken(fill, 10%)
    pub building_major_line: u32, // darken(major_fill, 15%)

    // water
    pub water_text: u32,
    pub glacier: u32,
    pub glacier_line: u32,
    pub water_tunnel_fill: u32,

    // roads
    pub motorway: RoadStyle,
    pub trunk: RoadStyle,
    pub primary: RoadStyle,
    pub secondary: RoadStyle,
    pub tertiary_fill: u32,
    pub tertiary_casing: u32,
    pub residential_fill: u32,
    pub residential_casing: u32,
    pub living_street_fill: u32,
    pub pedestrian_fill: u32,
    pub pedestrian_casing: u32,
    pub track_fill: u32,
    pub footway_fill: u32,
    pub cycleway_fill: u32,
    pub steps_fill: u32,
    pub road_fill: u32,
    pub default_casing: u32,
    pub bridge_casing: u32,
    pub tunnel_casing: u32,
    pub aeroway_fill: u32,
    pub platform_fill: u32,
    /// Minor-road width tables (tertiary/residential/service/pedestrian/track/path)
    pub tertiary_widths: [f32; 21],
    pub residential_widths: [f32; 21],
    pub service_widths: [f32; 21],
    pub pedestrian_widths: [f32; 21],
    pub track_widths: [f32; 21],
    pub path_widths: [f32; 21],
    pub major_casing_widths: [f32; 21],
    pub secondary_casing_widths: [f32; 21],
    pub default_casing_widths: [f32; 21],

    // rail
    pub rail_color: u32,
    pub rail_low_zoom: u32,
    pub rail_casing: u32,
    pub rail_text: u32,

    // admin
    pub admin_boundaries: u32,
    pub admin_narrow: u32,
    pub admin_wide: u32,
    pub country_label: u32, // darken(narrow, 10%)
    pub state_label: u32,   // desaturate(narrow, 5%)
    pub county_label: u32,  // darken(wide, 5%)

    // text
    pub place_text: u32,
    pub place_text_light: u32,
    pub road_text: u32,
    pub halo_opacity: f32,
    // place label sizes by rank bucket
    pub place_size_country_low: f32,
    pub place_size_country_mid: f32,
    pub place_size_country_high: f32,
    pub place_size_city: f32,
    pub place_size_town: f32,
    pub place_size_suburb: f32,
    pub place_size_village: f32,
    pub place_size_neighbourhood: f32,
    pub place_size_hamlet: f32,
    pub place_size_locality: f32,
    // road/waterway name sizes
    pub road_name_motorway: f32,
    pub road_name_trunk: f32,
    pub road_name_primary: f32,
    pub road_name_secondary: f32,
    pub road_name_tertiary: f32,
    pub road_name_minor: f32,
    pub road_name_waterway: f32,
}

fn widths_from_map(m: &HashMap<String, f32>) -> [f32; 21] {
    let mut arr = [0.0f32; 21];
    for (k, v) in m {
        if let Ok(z) = k.parse::<usize>() {
            if z < 21 {
                arr[z] = *v;
            }
        }
    }
    arr
}

impl Palette {
    /// Load palette from a TOML file, computing all derived colors.
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("read palette {}", path.display()))?;
        let raw: RawPalette = toml::from_str(&text).context("parse palette toml")?;
        Ok(Self::from_raw(raw))
    }

    fn from_raw(raw: RawPalette) -> Self {
        let hx = |s: &str| parse_hex(s).expect("valid hex in carto.toml");

        let land = hx(&raw.base.land);
        let water = hx(&raw.base.water);

        // landcover bases
        let grass = hx(&raw.landcover.grass);
        let scrub = hx(&raw.landcover.scrub);
        let forest = hx(&raw.landcover.forest);
        let park = hx(&raw.landcover.park);
        let industrial = hx(&raw.landcover.industrial);
        let power = darken(industrial, 0.05);

        // buildings derived chain
        let building_fill = hx(&raw.buildings.fill);
        let building_line = darken(building_fill, 0.15);
        let building_major_fill = darken(building_fill, 0.10);
        let building_major_line = darken(building_major_fill, 0.15);

        // major road styles with tunnel fills
        let mk_major = |m: &RawMajorRoad, tunnel_lighten: f32| -> RoadStyle {
            let fill = hx(&m.fill);
            RoadStyle {
                fill,
                casing: hx(&m.casing),
                low_zoom_fill: hx(&m.low_zoom_fill),
                low_zoom_casing: hx(&m.low_zoom_casing),
                tunnel_fill: lighten(fill, tunnel_lighten),
                shield: hx(&m.shield),
                widths: [0.0; 21], // filled below
            }
        };
        let mut motorway = mk_major(&raw.roads.motorway, 0.10);
        let mut trunk = mk_major(&raw.roads.trunk, 0.10);
        let mut primary = mk_major(&raw.roads.primary, 0.10);
        let mut secondary = mk_major(&raw.roads.secondary, 0.05);
        motorway.widths = widths_from_map(&raw.roads.widths.motorway);
        trunk.widths = widths_from_map(&raw.roads.widths.trunk);
        primary.widths = widths_from_map(&raw.roads.widths.primary);
        secondary.widths = widths_from_map(&raw.roads.widths.secondary);

        let minor = &raw.roads.minor;
        let residential_fill = hx(&minor.residential_fill);
        let tertiary_fill = hx(&minor.tertiary_fill);

        Self {
            land,
            water,
            halo_radius: raw.base.halo_radius,
            halo_fill: raw.base.halo_fill_rgba,

            grass,
            scrub,
            forest,
            park,
            allotments: hx(&raw.landcover.allotments),
            orchard: hx(&raw.landcover.orchard),
            residential_area: hx(&raw.landcover.residential),
            retail: hx(&raw.landcover.retail),
            commercial: hx(&raw.landcover.commercial),
            industrial,
            farmland: hx(&raw.landcover.farmland),
            farmyard: hx(&raw.landcover.farmyard),
            cemetery: hx(&raw.landcover.cemetery),
            construction: hx(&raw.landcover.construction),
            heath: hx(&raw.landcover.heath),
            sand: hx(&raw.landcover.sand),
            beach: hx(&raw.landcover.beach),
            bare_ground: hx(&raw.landcover.bare_ground),
            mud: hx(&raw.landcover.mud),
            pitch: hx(&raw.landcover.pitch),
            golf: hx(&raw.landcover.golf),
            campsite: hx(&raw.landcover.campsite),
            quarry: hx(&raw.landcover.quarry),
            military: hx(&raw.landcover.military),
            place_of_worship: hx(&raw.landcover.place_of_worship),
            societal: hx(&raw.landcover.societal),
            power,
            built_up_z12: hx(&raw.landcover.built_up_z12),
            built_up_low: hx(&raw.landcover.built_up_low),
            parking: hx(&raw.landcover.parking),
            rest_area: hx(&raw.landcover.rest_area),
            transportation_area: hx(&raw.landcover.transportation_area),
            garages: hx(&raw.landcover.garages),

            building_fill,
            building_line,
            building_major_fill,
            building_major_line,

            water_text: hx(&raw.water.text),
            glacier: hx(&raw.water.glacier),
            glacier_line: hx(&raw.water.glacier_line),
            water_tunnel_fill: hx(&raw.water.tunnel_fill),

            motorway,
            trunk,
            primary,
            secondary,
            tertiary_fill,
            tertiary_casing: hx(&minor.tertiary_casing),
            residential_fill,
            residential_casing: hx(&minor.residential_casing),
            living_street_fill: hx(&minor.living_street_fill),
            pedestrian_fill: hx(&minor.pedestrian_fill),
            pedestrian_casing: hx(&minor.pedestrian_casing),
            track_fill: hx(&minor.track_fill),
            footway_fill: hx(&minor.footway_fill),
            cycleway_fill: hx(&minor.cycleway_fill),
            steps_fill: hx(&minor.steps_fill),
            road_fill: hx(&minor.road_fill),
            default_casing: hx(&minor.default_casing),
            bridge_casing: hx(&minor.bridge_casing),
            tunnel_casing: hx(&minor.tunnel_casing),
            aeroway_fill: hx(&minor.aeroway_fill),
            platform_fill: hx(&minor.platform_fill),
            tertiary_widths: widths_from_map(&raw.roads.widths.tertiary),
            residential_widths: widths_from_map(&raw.roads.widths.residential),
            service_widths: widths_from_map(&raw.roads.widths.service),
            pedestrian_widths: widths_from_map(&raw.roads.widths.pedestrian),
            track_widths: widths_from_map(&raw.roads.widths.track),
            path_widths: widths_from_map(&raw.roads.widths.path),
            major_casing_widths: widths_from_map(&raw.roads.casing_widths.major),
            secondary_casing_widths: widths_from_map(&raw.roads.casing_widths.secondary),
            default_casing_widths: widths_from_map(&raw.roads.casing_widths.default),

            rail_color: hx(&raw.rail.color),
            rail_low_zoom: hx(&raw.rail.low_zoom),
            rail_casing: hx(&raw.rail.casing),
            rail_text: hx(&raw.rail.text),

            admin_boundaries: hx(&raw.admin.boundaries),
            admin_narrow: hx(&raw.admin.narrow),
            admin_wide: hx(&raw.admin.wide),
            country_label: darken(hx(&raw.admin.narrow), 0.10),
            state_label: desaturate(hx(&raw.admin.narrow), 0.05),
            county_label: darken(hx(&raw.admin.wide), 0.05),

            place_text: hx(&raw.text.placenames),
            place_text_light: hx(&raw.text.placenames_light),
            road_text: hx(&raw.text.road_text),
            halo_opacity: raw.text.halo_opacity,
            place_size_country_low: raw.text.place_sizes.country_low,
            place_size_country_mid: raw.text.place_sizes.country_mid,
            place_size_country_high: raw.text.place_sizes.country_high,
            place_size_city: raw.text.place_sizes.city,
            place_size_town: raw.text.place_sizes.town,
            place_size_suburb: raw.text.place_sizes.suburb,
            place_size_village: raw.text.place_sizes.village,
            place_size_neighbourhood: raw.text.place_sizes.neighbourhood,
            place_size_hamlet: raw.text.place_sizes.hamlet,
            place_size_locality: raw.text.place_sizes.locality,
            road_name_motorway: raw.text.road_name_sizes.motorway,
            road_name_trunk: raw.text.road_name_sizes.trunk,
            road_name_primary: raw.text.road_name_sizes.primary,
            road_name_secondary: raw.text.road_name_sizes.secondary,
            road_name_tertiary: raw.text.road_name_sizes.tertiary,
            road_name_minor: raw.text.road_name_sizes.minor,
            road_name_waterway: raw.text.road_name_sizes.waterway,
        }
    }

    /// Convenience: casing width for a major road at zoom z.
    pub fn major_casing_width(&self, z: u8) -> f32 {
        let z = (z as usize).min(20);
        for i in (0..=z).rev() {
            if self.major_casing_widths[i] > 0.0 {
                return self.major_casing_widths[i];
            }
        }
        0.0
    }

    /// Convenience: casing width for secondary/tertiary at zoom z.
    pub fn secondary_casing_width(&self, z: u8) -> f32 {
        let z = (z as usize).min(20);
        for i in (0..=z).rev() {
            if self.secondary_casing_widths[i] > 0.0 {
                return self.secondary_casing_widths[i];
            }
        }
        0.0
    }

    /// Convenience: default (minor/path) casing width at zoom z.
    pub fn default_casing_width(&self, z: u8) -> f32 {
        let z = (z as usize).min(20);
        for i in (0..=z).rev() {
            if self.default_casing_widths[i] > 0.0 {
                return self.default_casing_widths[i];
            }
        }
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_roundtrip_gray() {
        let (h, s, l) = rgb_to_hsl(128, 128, 128);
        assert!((s).abs() < 1e-5);
        let (r, g, b) = hsl_to_rgb(h, s, l);
        assert_eq!((r, g, b), (128, 128, 128));
    }

    #[test]
    fn darken_reduces_lightness() {
        let base = 0xd9d0c9u32;
        let d = darken(base, 0.15);
        let (r0, g0, b0) = hex_to_rgb(base);
        let (_, _, l0) = rgb_to_hsl(r0, g0, b0);
        let (r1, g1, b1) = hex_to_rgb(d);
        let (_, _, l1) = rgb_to_hsl(r1, g1, b1);
        assert!(l1 < l0);
    }

    #[test]
    fn lighten_increases_lightness() {
        let base = 0xe892a2u32;
        let d = lighten(base, 0.10);
        let (r0, g0, b0) = hex_to_rgb(base);
        let (_, _, l0) = rgb_to_hsl(r0, g0, b0);
        let (r1, g1, b1) = hex_to_rgb(d);
        let (_, _, l1) = rgb_to_hsl(r1, g1, b1);
        assert!(l1 > l0);
    }
}
