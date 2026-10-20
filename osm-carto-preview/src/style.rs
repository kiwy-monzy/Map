//! Cartographic palette and rules driven by `Palette` (loaded from carto.toml).

use crate::palette::Palette;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoadClass {
    Motorway,
    Trunk,
    Primary,
    Secondary,
    Tertiary,
    Minor, // unclassified / residential / living_street
    Service,
    Pedestrian,
    Track,
    Path, // footway/path/steps/cycleway/bridleway
    Other,
}

impl RoadClass {
    pub fn from_tags<'a, F>(highway: &'a str, tags: F) -> Option<Self>
    where
        F: Fn(&str) -> Option<&'a str>,
    {
        let cls = match highway {
            "motorway" | "motorway_link" => RoadClass::Motorway,
            "trunk" | "trunk_link" => RoadClass::Trunk,
            "primary" | "primary_link" => RoadClass::Primary,
            "secondary" | "secondary_link" => RoadClass::Secondary,
            "tertiary" | "tertiary_link" => RoadClass::Tertiary,
            "unclassified" | "residential" | "living_street" => RoadClass::Minor,
            "service" => RoadClass::Service,
            "pedestrian" | "platform" => RoadClass::Pedestrian,
            "track" => RoadClass::Track,
            "footway" | "path" | "steps" | "cycleway" | "bridleway" | "corridor" => {
                RoadClass::Path
            }
            "road" => RoadClass::Other,
            _ => return None,
        };
        if let Some(state) = tags("construction") {
            if state != "no" {
                return None;
            }
        }
        Some(cls)
    }

    /// Fill / casing colors by zoom, from the loaded palette.
    pub fn colors(self, z: u8, p: &Palette) -> (u32, u32) {
        let low = z <= 11;
        match self {
            RoadClass::Motorway => {
                if low {
                    (p.motorway.low_zoom_fill, p.motorway.low_zoom_casing)
                } else {
                    (p.motorway.fill, p.motorway.casing)
                }
            }
            RoadClass::Trunk => {
                if low {
                    (p.trunk.low_zoom_fill, p.trunk.low_zoom_casing)
                } else {
                    (p.trunk.fill, p.trunk.casing)
                }
            }
            RoadClass::Primary => {
                if low {
                    (p.primary.low_zoom_fill, p.primary.low_zoom_casing)
                } else {
                    (p.primary.fill, p.primary.casing)
                }
            }
            RoadClass::Secondary => {
                if low {
                    (p.secondary.low_zoom_fill, p.secondary.low_zoom_casing)
                } else {
                    (p.secondary.fill, p.secondary.casing)
                }
            }
            RoadClass::Tertiary => (p.tertiary_fill, p.tertiary_casing),
            RoadClass::Minor => (p.residential_fill, p.residential_casing),
            RoadClass::Service => (p.residential_fill, p.residential_casing),
            RoadClass::Pedestrian => (p.pedestrian_fill, p.pedestrian_casing),
            RoadClass::Track => (p.track_fill, p.default_casing),
            RoadClass::Path => (p.footway_fill, p.default_casing),
            RoadClass::Other => (p.road_fill, p.residential_casing),
        }
    }

    /// Minimum zoom to draw (approximate carto visibility).
    pub fn min_zoom(self) -> u8 {
        match self {
            RoadClass::Motorway => 6,
            RoadClass::Trunk => 8,
            RoadClass::Primary => 10,
            RoadClass::Secondary => 11,
            RoadClass::Tertiary => 12,
            RoadClass::Minor => 13,
            RoadClass::Service => 14,
            RoadClass::Pedestrian => 14,
            RoadClass::Track => 14,
            RoadClass::Path => 15,
            RoadClass::Other => 12,
        }
    }

    /// Fill width in px at zoom z, from the palette width tables.
    pub fn width(self, z: u8, p: &Palette) -> f32 {
        match self {
            RoadClass::Motorway => p.motorway.width_at(z),
            RoadClass::Trunk => p.trunk.width_at(z),
            RoadClass::Primary => p.primary.width_at(z),
            RoadClass::Secondary => p.secondary.width_at(z),
            RoadClass::Tertiary => width_from_table(&p.tertiary_widths, z),
            RoadClass::Minor => width_from_table(&p.residential_widths, z),
            RoadClass::Service => width_from_table(&p.service_widths, z),
            RoadClass::Pedestrian => width_from_table(&p.pedestrian_widths, z),
            RoadClass::Track => width_from_table(&p.track_widths, z),
            RoadClass::Path => width_from_table(&p.path_widths, z),
            RoadClass::Other => width_from_table(&p.residential_widths, z),
        }
    }

    /// Casing width in px at zoom z (fill + casing delta from palette tables).
    pub fn casing_width(self, z: u8, p: &Palette) -> f32 {
        let fill = self.width(z, p);
        let delta = match self {
            RoadClass::Motorway | RoadClass::Trunk | RoadClass::Primary => {
                p.major_casing_width(z)
            }
            RoadClass::Secondary | RoadClass::Tertiary => p.secondary_casing_width(z),
            _ => p.default_casing_width(z),
        };
        fill + delta * 2.0
    }

    /// Tunnel fill color (lightened/darkened per carto).
    pub fn tunnel_fill(self, p: &Palette) -> u32 {
        match self {
            RoadClass::Motorway => p.motorway.tunnel_fill,
            RoadClass::Trunk => p.trunk.tunnel_fill,
            RoadClass::Primary => p.primary.tunnel_fill,
            RoadClass::Secondary => p.secondary.tunnel_fill,
            _ => self.colors(12, p).0,
        }
    }
}

fn width_from_table(table: &[f32; 21], z: u8) -> f32 {
    let z = (z as usize).min(20);
    for i in (0..=z).rev() {
        if table[i] > 0.0 {
            return table[i];
        }
    }
    0.0
}

/// Landuse / landcover fill color from tags. None if not a filled area.
pub fn landcover_color<'a, F>(tags: F, p: &Palette) -> Option<u32>
where
    F: Fn(&str) -> Option<&'a str>,
{
    if let Some(v) = tags("natural") {
        return match v {
            "water" => None, // drawn as water layer
            "wood" | "scrub" | "heath" | "grassland" | "sand" | "bare_rock" | "scree"
            | "shingle" | "mud" | "wetland" => Some(match v {
                "wood" => p.forest,
                "scrub" => p.scrub,
                "heath" => p.heath,
                "grassland" => p.grass,
                "sand" => p.sand,
                "bare_rock" | "scree" | "shingle" => p.bare_ground,
                "mud" => p.mud,
                "wetland" => p.grass,
                _ => unreachable!(),
            }),
            _ => None,
        };
    }
    if let Some(v) = tags("leisure") {
        return match v {
            "park" | "garden" | "playground" => Some(p.park),
            "pitch" | "track" => Some(p.pitch),
            "golf_course" => Some(p.golf),
            "stadium" => Some(p.park),
            "nature_reserve" => Some(p.forest),
            _ => None,
        };
    }
    if let Some(v) = tags("amenity") {
        if v == "grave_yard" || v == "place_of_worship" || v == "hospital" {
            return Some(match v {
                "grave_yard" => p.cemetery,
                "place_of_worship" => p.place_of_worship,
                _ => p.societal,
            });
        }
        if v == "parking" {
            return Some(p.parking);
        }
        if v == "restaurant" || v == "cafe" {
            return None;
        }
    }
    if let Some(v) = tags("tourism") {
        if matches!(v, "camp_site" | "caravan_site" | "picnic_site") {
            return Some(p.campsite);
        }
        if v == "attraction" || v == "museum" {
            return Some(p.societal);
        }
    }
    if let Some(v) = tags("landuse") {
        return Some(match v {
            "residential" => p.residential_area,
            "retail" => p.retail,
            "commercial" => p.commercial,
            "industrial" | "railway" => p.industrial,
            "quarry" => p.quarry,
            "farmland" | "farm" => p.farmland,
            "farmyard" => p.farmyard,
            "forest" | "wood" => p.forest,
            "grass" | "meadow" | "village_green" | "recreation_ground" => p.grass,
            "cemetery" => p.cemetery,
            "military" => p.military,
            "construction" | "brownfield" => p.construction,
            "orchard" | "vineyard" | "plant_nursery" => p.orchard,
            "allotments" => p.allotments,
            "churchyard" => p.cemetery,
            "recreation" => p.park,
            _ => p.built_up_z12,
        });
    }
    None
}

/// Water area color (None if not water).
pub fn water_area<'a, F>(tags: F, p: &Palette) -> Option<u32>
where
    F: Fn(&str) -> Option<&'a str>,
{
    let n = tags("natural");
    let w = tags("waterway");
    let l = tags("landuse");
    if n == Some("water")
        || w == Some("riverbank")
        || w == Some("dock")
        || l == Some("reservoir")
        || l == Some("basin")
    {
        Some(p.water)
    } else {
        None
    }
}

pub fn is_water_area<'a, F>(tags: F, p: &Palette) -> bool
where
    F: Fn(&str) -> Option<&'a str>,
{
    water_area(tags, p).is_some()
}

pub fn is_waterway_line<'a, F>(tags: F) -> Option<&'static str>
where
    F: Fn(&str) -> Option<&'a str>,
{
    match tags("waterway") {
        Some("river") => Some("river"),
        Some("stream") | Some("canal") => Some("stream"),
        Some("drain") | Some("ditch") => Some("ditch"),
        _ => None,
    }
}

pub fn waterway_width(kind: &str, z: u8) -> f32 {
    match kind {
        "river" => match z {
            0..=6 => 0.8,
            7 => 0.9,
            8 => 1.0,
            9 => 1.2,
            10 => 1.5,
            11 => 1.8,
            12 => 2.3,
            13 => 3.0,
            14 => 4.5,
            15 => 6.0,
            16 => 8.0,
            17 => 10.0,
            _ => 12.0,
        },
        "stream" => match z {
            0..=11 => 0.5,
            12 => 0.8,
            13 => 1.4,
            14 => 2.0,
            15 => 2.5,
            16 => 3.0,
            17 => 3.5,
            _ => 4.0,
        },
        _ => match z {
            0..=16 => 0.5,
            17 => 1.5,
            _ => 2.0,
        },
    }
}

pub fn min_zoom_waterway(kind: &str) -> u8 {
    match kind {
        "river" => 6,
        "stream" => 11,
        _ => 13,
    }
}

/// Railway rendering class.
pub fn railway_class<'a, F>(tags: F) -> Option<&'static str>
where
    F: Fn(&str) -> Option<&'a str>,
{
    let t = tags("railway")?;
    match t {
        "rail" | "subway" | "light_rail" | "tram" | "narrow_gauge" | "monorail" => {
            if tags("disused") == Some("yes") || tags("abandoned") == Some("yes") {
                None
            } else {
                Some(match t {
                    "rail" => "rail",
                    "subway" => "subway",
                    "light_rail" => "light_rail",
                    "tram" => "tram",
                    "narrow_gauge" => "narrow_gauge",
                    "monorail" => "monorail",
                    _ => unreachable!(),
                })
            }
        }
        _ => None,
    }
}
