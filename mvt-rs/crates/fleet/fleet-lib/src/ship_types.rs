/// Ship category from a MarineTraffic SHIPTYPE.
///
/// MarineTraffic's tile API returns a SINGLE-DIGIT shiptype (the first digit of
/// the AIS code). We classify those first (1,3,4,5,6,7,8,9), then fall back to
/// the full 2-digit AIS ranges for completeness.
/// Reference: ITU-R M.1371-5, Table 53 + MarineTraffic SHIPTYPE.
pub fn ais_category(shiptype: u32) -> &'static str {
    // Single-digit MarineTraffic SHIPTYPE (the common case from the tile API).
    match shiptype {
        1 => return "navaid",
        3 => return "tug", // special craft
        4 => return "highspeed",
        5 => return "tug",
        6 => return "passenger",
        7 => return "cargo",
        8 => return "tanker",
        9 => return "other",
        _ => {}
    }
    match shiptype {
        20..=29 => "wig", // Wing In Ground effect
        30 => "fishing",
        31..=32 => "tug", // Towing
        33 => "dredger",
        34 => "diving",
        35 => "military",
        36 => "sailing",
        37 => "pleasure",
        38..=39 => "reserved",
        40..=49 => "highspeed", // High-Speed Craft
        50 => "pilot",
        51 => "sar", // Search and Rescue
        52 => "tug",
        53 => "port_tender",
        54 => "anti_pollution",
        55 => "law_enforcement",
        56..=57 => "local",
        58 => "medical",
        59 => "noncombatant",
        60..=69 => "passenger",
        70..=79 => "cargo",
        80..=89 => "tanker",
        90..=99 => "other",
        _ => "unknown",
    }
}

/// Sub-category for cargo vessels (AIS 70-79) based on second digit.
/// Second digit = hazardous cargo category per IMO.
pub fn ais_sub_category(shiptype: u32, gt_shiptype: Option<u32>) -> &'static str {
    // GT sub-type gives more specific vessel classification
    if let Some(gt) = gt_shiptype {
        return match gt {
            // Cargo sub-types
            11 => "container",
            12 => "bulk_carrier",
            13 => "general_cargo",
            14 => "reefer",
            15 => "ro_ro_cargo",
            16 => "vehicle_carrier",
            17 => "livestock_carrier",
            18 => "heavy_lift",
            19 => "other_cargo",
            // Tanker sub-types
            21 => "oil_tanker",
            22 => "chemical_tanker",
            23 => "lng_carrier",
            24 => "lpg_carrier",
            25 => "product_tanker",
            26 => "asphalt_tanker",
            27 => "water_tanker",
            28 => "ore_oil_carrier",
            29 => "other_tanker",
            // Passenger sub-types
            31 => "cruise",
            32 => "ferry",
            33 => "yacht",
            34 => "ro_ro_passenger",
            35 => "accommodation",
            // Other
            40 => "offshore_supply",
            41 => "anchor_handler",
            42 => "platform",
            43 => "fpso",
            44 => "drill_ship",
            50 => "tug",
            51 => "pusher",
            52 => "barge",
            60 => "fishing_vessel",
            61 => "fish_carrier",
            70 => "naval",
            71 => "patrol",
            80 => "research",
            81 => "survey",
            82 => "icebreaker",
            83 => "cable_layer",
            84 => "pipe_layer",
            85 => "crane_vessel",
            86 => "dredger",
            87 => "buoy_tender",
            88 | 89 => "unknown",
            _ => "other",
        };
    }

    // Fall back to AIS second digit for cargo/tanker
    match shiptype {
        70 => "general_cargo",
        71 => "cargo_hazA",
        72 => "cargo_hazB",
        73 => "cargo_hazC",
        74 => "cargo_hazD",
        75..=79 => "cargo_reserved",
        80 => "tanker",
        81 => "tanker_hazA",
        82 => "tanker_hazB",
        83 => "tanker_hazC",
        84 => "tanker_hazD",
        85..=89 => "tanker_reserved",
        60 => "passenger",
        61 => "passenger_hazA",
        62 => "passenger_hazB",
        63 => "passenger_hazC",
        64 => "passenger_hazD",
        65..=69 => "passenger_reserved",
        _ => "general",
    }
}

/// Map AIS category to a display color (hex string).
pub fn ais_color(shiptype: u32) -> &'static str {
    match ais_category(shiptype) {
        "cargo" => "#2ecc71",           // green
        "tanker" => "#e74c3c",          // red
        "passenger" => "#3498db",       // blue
        "highspeed" => "#f1c40f",       // yellow
        "tug" => "#5dade2",             // light blue
        "fishing" => "#e67e22",         // orange
        "pleasure" => "#8e44ad",        // purple
        "sailing" => "#9b59b6",         // violet
        "military" => "#1a3c6e",        // dark navy
        "sar" => "#e74c3c",             // red
        "pilot" => "#16a085",           // teal
        "law_enforcement" => "#2c3e50", // dark
        "dredger" => "#95a5a6",         // gray
        "wig" => "#f39c12",             // amber
        "other" => "#7f8c8d",           // slate
        _ => "#bdc3c7",                 // light gray
    }
}

/// Classify ship size from length for rendering scale.
/// Returns (size_class, arrow_scale_factor)
pub fn ship_size_class(length_m: Option<f64>) -> (&'static str, f64) {
    match length_m {
        Some(l) if l >= 300.0 => ("mega", 1.8),   // ULCV, supertanker
        Some(l) if l >= 200.0 => ("large", 1.4),  // Panamax+
        Some(l) if l >= 100.0 => ("medium", 1.1), // Handymax
        Some(l) if l >= 50.0 => ("small", 0.85),  // Coasters
        Some(l) if l > 0.0 => ("tiny", 0.6),      // Yachts, fishing
        _ => ("unknown", 0.7),
    }
}
