//! Waze road styling: road type → color/width/dash.
//!
//! The official hexes are NOT published (they live in WME's WebGL renderer
//! chunk); the palette below is the documented Waze classification palette
//! (purple freeways / blue major / green minor / yellow primary / greys) with
//! approximate hex values — tune against screenshots. See SYSTEM-MAP.md §3.11.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoadStyle {
    pub name: &'static str,
    pub color: &'static str,
    pub width: f32,
    pub dashed: bool,
}

pub fn road_type_name(rt: u16) -> &'static str {
    match rt {
        1 => "Street",
        2 => "Primary Street",
        3 => "Freeway",
        4 => "Ramp",
        5 => "Walking Trail",
        6 => "Major Highway",
        7 => "Minor Highway",
        8 => "Off-road Trail",
        9 => "Walkway",
        10 => "Pedestrian Boardwalk",
        15 => "Ferry",
        16 => "Stairway",
        17 => "Private Road",
        18 => "Railroad",
        19 => "Runway/Taxiway",
        20 => "Parking Lot Road",
        22 => "Alley",
        _ => "Unknown",
    }
}

pub fn road_style(rt: u16) -> RoadStyle {
    let (name, color, width, dashed) = match rt {
        1 => ("Street", "#D9D5CF", 3.0, false),
        2 => ("Primary Street", "#E8B733", 5.0, false),
        3 => ("Freeway", "#6C4EA1", 8.0, false),
        4 => ("Ramp", "#9A968F", 3.0, false),
        5 => ("Walking Trail", "#8FA98F", 2.0, true),
        6 => ("Major Highway", "#3F6FB5", 7.0, false),
        7 => ("Minor Highway", "#3D9B6B", 6.0, false),
        8 => ("Off-road Trail", "#B49B78", 2.0, true),
        9 => ("Walkway", "#8FA98F", 2.0, true),
        10 => ("Pedestrian Boardwalk", "#8FA98F", 2.0, true),
        15 => ("Ferry", "#5B9BD5", 3.0, true),
        16 => ("Stairway", "#8FA98F", 2.0, true),
        17 => ("Private Road", "#EFEDE9", 2.0, false),
        18 => ("Railroad", "#6E6E6E", 2.0, true),
        19 => ("Runway/Taxiway", "#5E5E5E", 6.0, false),
        20 => ("Parking Lot Road", "#B5B1AA", 2.0, false),
        22 => ("Alley", "#C9C4BD", 2.0, false),
        _ => ("Unknown", "#CCCCCC", 2.0, false),
    };
    RoadStyle {
        name,
        color,
        width,
        dashed,
    }
}

/// OSM `highway=*` (and friends) → Waze road type, for styling OSM data the
/// Waze way.
pub fn osm_highway_to_road_type(tag: &str) -> Option<u16> {
    Some(match tag {
        "motorway" => 3,
        "motorway_link" | "trunk_link" => 4,
        "trunk" => 6,
        "primary" => 7,
        "secondary" | "tertiary" => 2,
        "residential" | "unclassified" | "living_street" | "road" => 1,
        "service" => 20,
        "track" => 17,
        "footway" | "path" | "cycleway" => 5,
        "steps" => 16,
        "pedestrian" => 9,
        "railway" => 18,
        "ferry" => 15,
        _ => return None,
    })
}

/// Waze traffic ladder (default driving view) — approximate hexes.
pub mod traffic {
    pub const FREE: &str = "#34B34B";
    pub const LIGHT: &str = "#F2C037";
    pub const MODERATE: &str = "#F2984A";
    pub const HEAVY: &str = "#E4443C";
    pub const STANDSTILL: &str = "#7E1E1E";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freeway_is_purple() {
        assert_eq!(road_style(3).color, "#6C4EA1");
        assert_eq!(road_type_name(3), "Freeway");
    }

    #[test]
    fn osm_motorway_maps_to_freeway() {
        assert_eq!(osm_highway_to_road_type("motorway"), Some(3));
        assert_eq!(osm_highway_to_road_type("steps"), Some(16));
    }
}
