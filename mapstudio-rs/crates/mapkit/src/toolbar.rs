//! The area-drawing toolbar, described as data.
//!
//! Same idea as `mapmap-world::toolbar` (Egregoria's `new_toolbox` look): a
//! row of big tool buttons each shell renders with its own egui version. This
//! is the *shared* subset — the tools that draw road/bridge content in the
//! scene builder, the engine demo and WHYLIA's 3D map view.

/// The shared area tools, in toolbar order.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AreaTool {
    /// Pan/orbit + pick (the demo calls this "Hand", the scene "Select").
    #[default]
    Select,
    /// Place road points.
    ///
    /// **This is the [`crate::roadgen`] graph**, not a polyline: a click drops a
    /// [`crate::roadgen::RoadPoint`] and joins it to the last one under the road
    /// generator's rules, the way placing a `RoadPoint` under a `RoadContainer`
    /// does in the addon. Points go down freely; what makes them a road is the
    /// connections between them.
    ///
    /// A host that still draws the older polyline [`crate::model::Road`] (the
    /// scene builder, WHYLIA) keeps using this tool for that — the enum names
    /// the *intent*, and each shell decides which road model it owns.
    Road,
    /// Click two points along a road to raise a bridge over that span.
    Bridge,
    /// Measure a distance.
    Measure,
    /// Click two points to raise a wall on the active level.
    Wall,
    /// Shape the land itself — raise, lower, level, slope, smooth, restore.
    ///
    /// The kind is held by the shell rather than encoded as five separate
    /// tools: they share a brush, a radius and a strength, and splitting them
    /// into toolbar buttons would put five near-identical icons in a bar that
    /// is meant to answer "what am I making".
    Terraform,
    /// Lay track. Drawn like a road and stored as one — a railway *is* a way
    /// whose lanes are rails, which is how Egregoria models it
    /// (`LaneKind::Rail`, one flag on the lane pattern) rather than as a
    /// parallel object with its own list, its own junctions and its own bugs.
    Railway,
    /// Delete what you click: a road, a bridge, an item, a wall.
    ///
    /// Egregoria's bulldozer. Deleting used to mean finding the object in the
    /// side panel and pressing its ✕, which is a different skill from pointing
    /// at the thing you want gone.
    Bulldoze,
    /// Place a [`crate::roadgen::RoadIntersection`], or add the road point you
    /// click as one of its branches.
    Intersection,
    /// Place a **camera**: a fixed CCTV looking at a piece of ground.
    ///
    /// A point with a pose — where it stands, how high, which way it faces and
    /// how wide it sees — plus the video it carries. The host decides what to
    /// do with the footage; the toolbar only needs to know that clicking the
    /// map puts one down, because a camera is placed exactly the way a tree or
    /// a road point is.
    Camera,
    /// Draw an area of **ground cover** — water, vegetation, land.
    ///
    /// The land-cover polygons a viewer loads are read-only, so the ground
    /// itself was the one thing on the map the area tools could not touch: you
    /// could put a road across a field and not draw the field. Clicking lays
    /// out the outline; the cover it is filled with is a tool setting, so the
    /// same tool draws a lake, a wood and a car park. See [`crate::ground`].
    Ground,
}

/// Which part of the bar a tool belongs in.
///
/// The bar is grouped rather than one long row because the groups answer
/// different questions — *what am I making*, *what is the land like*, *what is
/// already there* — and a flat row of eight icons makes the user re-read all of
/// them every time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolGroup {
    /// Pointing at what exists.
    Select,
    /// Making something new.
    Build,
    /// Changing the ground.
    Land,
    /// Asking a question rather than changing anything.
    Inspect,
}

impl AreaTool {
    pub fn group(&self) -> ToolGroup {
        match self {
            AreaTool::Select => ToolGroup::Select,
            AreaTool::Bulldoze => ToolGroup::Select,
            AreaTool::Road
            | AreaTool::Railway
            | AreaTool::Bridge
            | AreaTool::Wall
            | AreaTool::Intersection => ToolGroup::Build,
            AreaTool::Terraform | AreaTool::Ground => ToolGroup::Land,
            AreaTool::Camera => ToolGroup::Build,
            AreaTool::Measure => ToolGroup::Inspect,
        }
    }

    /// Whether this tool draws a way (road or railway) by clicking points.
    pub fn draws_way(&self) -> bool {
        matches!(self, AreaTool::Road | AreaTool::Railway)
    }

    /// Whether this tool edits the [`crate::roadgen`] node graph.
    pub fn edits_network(&self) -> bool {
        matches!(self, AreaTool::Road | AreaTool::Intersection)
    }
}

/// One toolbar entry: a glyph icon, a short label and a hover tip.
#[derive(Clone, Copy, Debug)]
pub struct ToolButton {
    pub tool: AreaTool,
    pub icon: &'static str,
    pub label: &'static str,
    pub tip: &'static str,
}

/// The ordered shared toolbar layout.
pub const LAYOUT: &[ToolButton] = &[
    ToolButton {
        tool: AreaTool::Select,
        icon: "⮫",
        label: "Select",
        tip: "Select and inspect objects",
    },
    ToolButton {
        tool: AreaTool::Road,
        icon: "🛣",
        label: "Road",
        tip: "Place road points and join them. Each point takes two connections \
              and no more — click an open node to connect, and the reason is \
              shown when a connection is refused.",
    },
    ToolButton {
        tool: AreaTool::Bridge,
        icon: "🌉",
        label: "Bridge",
        tip: "Click two points on a road to raise a bridge",
    },
    ToolButton {
        tool: AreaTool::Wall,
        icon: "🧱",
        label: "Wall",
        tip: "Click two points to raise a wall on the active level",
    },
    ToolButton {
        tool: AreaTool::Intersection,
        icon: "✳",
        label: "Junction",
        tip: "Place an intersection, or click a road point to make it a branch. \
              An intersection never connects to another intersection.",
    },
    ToolButton {
        tool: AreaTool::Railway,
        icon: "🚆",
        label: "Rail",
        tip: "Lay track — ballast, sleepers and rails, drawn like a road",
    },
    ToolButton {
        tool: AreaTool::Terraform,
        icon: "⛰",
        label: "Land",
        tip: "Shape the ground: raise, lower, level, slope, smooth, or restore the survey",
    },
    ToolButton {
        tool: AreaTool::Camera,
        icon: "📷",
        label: "Camera",
        tip: "Place a CCTV camera: click where it stands, and it looks along the               direction you are facing. Its video and any lanes or tracking points               it produces are shown for whichever camera is selected.",
    },
    ToolButton {
        tool: AreaTool::Ground,
        icon: "🌊",
        label: "Ground",
        tip: "Draw an area of ground cover — water, vegetation, grass, sand, rock or               paving. Click the outline; click the first point again to close it.               Water is laid flat, everything else follows the terrain.",
    },
    ToolButton {
        tool: AreaTool::Bulldoze,
        icon: "🚜",
        label: "Bulldoze",
        tip: "Click a road, bridge, wall or item to delete it",
    },
    ToolButton {
        tool: AreaTool::Measure,
        icon: "📏",
        label: "Measure",
        tip: "Measure a distance",
    },
];

/// A placeable catalog item — a tree, a building, anything dropped on the map.
///
/// Lived in the engine demo's `worldmap.rs` as a private `ITEM_CATALOG`, which
/// is why WHYLIA could show none of them and could not even *read* a saved
/// `editor_scene.json`: it had no type for a placed item. Data only — the
/// meshes that draw these belong in `mapmap_engine::worldmesh`.
#[derive(Clone, Copy, Debug)]
pub struct ItemKind {
    /// Stable name, and the key persisted in the editor scene.
    pub name: &'static str,
    pub icon: &'static str,
}

/// The shared placeable catalog, in toolbar order.
pub const ITEMS: &[ItemKind] = &[
    ItemKind {
        name: "Palm tree",
        icon: "🌴",
    },
    ItemKind {
        name: "Acacia",
        icon: "🌳",
    },
    ItemKind {
        name: "Baobab",
        icon: "🪵",
    },
    ItemKind {
        name: "House",
        icon: "🏠",
    },
];

/// One setting a tool exposes — the **registry** behind its properties strip.
///
/// Egregoria's toolbox gives each tool its own `tool_properties` function and
/// shows only that one above the bar (`hud/toolbox/roadbuild.rs`,
/// `roadedit.rs`, `building.rs`, `terraforming.rs`). The effect is that the
/// strip always answers "what will this tool make", never "here is everything
/// the editor can do".
///
/// Described as data here for the same reason the buttons are: three shells,
/// three egui versions. A host walks [`properties_for`] and renders each entry
/// with whatever widget it uses for that kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolProp {
    /// Way presets — the row of road types.
    WayPresets,
    /// Lanes, lane width, shoulder.
    Section,
    /// Median and footways.
    Verges,
    /// Deck height, span, per-block piers.
    Structure,
    /// Wall height, thickness, storey.
    Walls,
    /// Brush kind, radius, strength.
    Land,
    /// The placeable catalog.
    Catalog,
    /// Which ground cover an area is filled with.
    Cover,
    /// Camera pose and its video source.
    CameraView,
    /// Node markers, AI lanes, legacy roads.
    Display,
}

impl ToolProp {
    pub fn label(self) -> &'static str {
        match self {
            ToolProp::WayPresets => "Road type",
            ToolProp::Section => "Cross-section",
            ToolProp::Verges => "Median & footway",
            ToolProp::Structure => "Bridge & tunnel",
            ToolProp::Walls => "Walls",
            ToolProp::Land => "Land",
            ToolProp::Catalog => "Catalog",
            ToolProp::Cover => "Ground cover",
            ToolProp::CameraView => "Camera",
            ToolProp::Display => "Display",
        }
    }
}

/// **The per-tool properties registry.**
///
/// What each tool puts in the strip above the bar, in order. A tool that shows
/// everything shows nothing: the point is that picking Road tells you about
/// roads and picking Land tells you about the brush.
pub fn properties_for(tool: AreaTool) -> &'static [ToolProp] {
    match tool {
        AreaTool::Road => &[
            ToolProp::WayPresets,
            ToolProp::Section,
            ToolProp::Verges,
            ToolProp::Display,
        ],
        AreaTool::Railway => &[ToolProp::WayPresets, ToolProp::Section, ToolProp::Display],
        AreaTool::Bridge => &[ToolProp::Structure],
        AreaTool::Intersection => &[ToolProp::Section, ToolProp::Display],
        AreaTool::Wall => &[ToolProp::Walls],
        AreaTool::Terraform => &[ToolProp::Land],
        AreaTool::Ground => &[ToolProp::Cover],
        AreaTool::Camera => &[ToolProp::CameraView],
        AreaTool::Select => &[ToolProp::Catalog, ToolProp::Display],
        AreaTool::Bulldoze => &[ToolProp::Display],
        AreaTool::Measure => &[],
    }
}

/// A road type for the **network** model, with the cross-section it builds.
///
/// The older [`WAYS`] presets set a polyline road's width and lane count; these
/// set a [`crate::roadgen::RoadPoint`]'s, which is a different set of numbers —
/// lanes are counted per direction and the width falls out of them rather than
/// the other way round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadType {
    pub name: &'static str,
    /// Glyph shown on the button — the thumbnail.
    pub icon: &'static str,
    /// One line saying what it is for, on hover.
    pub tip: &'static str,
    pub lanes: u32,
    pub lane_width: f64,
    pub shoulder: f64,
    /// Central reservation, metres.
    pub median: f64,
    /// Footway each side, metres.
    pub sidewalk: f64,
    /// Carries rails rather than traffic.
    pub rail: bool,
}

impl RoadType {
    /// Total formation width — what this type occupies on the ground.
    pub fn width(&self) -> f64 {
        self.lanes.max(1) as f64 * self.lane_width
            + self.shoulder * 2.0
            + self.median
            + self.sidewalk * 2.0
    }
}

/// The road types, coarse to fine. Widths are real: a 3.5 m lane is the
/// international standard, and the junction interface is derived from width, so
/// a road drawn at twice its real width eats twice the junction.
pub const ROAD_TYPES: &[RoadType] = &[
    RoadType {
        name: "Track",
        icon: "🛤",
        tip: "One lane, unsurfaced — a farm or access track",
        lanes: 1,
        lane_width: 3.5,
        shoulder: 0.5,
        median: 0.0,
        sidewalk: 0.0,
        rail: false,
    },
    RoadType {
        name: "Street",
        icon: "🛣",
        tip: "Two lanes with footways — the ordinary town street",
        lanes: 2,
        lane_width: 3.25,
        shoulder: 0.5,
        median: 0.0,
        sidewalk: 2.0,
        rail: false,
    },
    RoadType {
        name: "Avenue",
        icon: "🏙",
        tip: "Four lanes and footways",
        lanes: 4,
        lane_width: 3.5,
        shoulder: 1.0,
        median: 0.0,
        sidewalk: 2.5,
        rail: false,
    },
    RoadType {
        name: "Dual",
        icon: "🛤",
        tip: "Four lanes split by a planted median — no centre line, the \
              separation is ground",
        lanes: 4,
        lane_width: 3.5,
        shoulder: 1.0,
        median: 4.0,
        sidewalk: 2.0,
        rail: false,
    },
    RoadType {
        name: "Highway",
        icon: "🛣",
        tip: "Six lanes, wide median and hard shoulders, no footway",
        lanes: 6,
        lane_width: 3.65,
        shoulder: 2.5,
        median: 6.0,
        sidewalk: 0.0,
        rail: false,
    },
    RoadType {
        name: "Single rail",
        icon: "🚆",
        tip: "One track on ballast",
        lanes: 1,
        lane_width: 5.3,
        shoulder: 1.5,
        median: 0.0,
        sidewalk: 0.0,
        rail: true,
    },
    RoadType {
        name: "Double rail",
        icon: "🚈",
        tip: "Two tracks on one formation",
        lanes: 2,
        lane_width: 5.3,
        shoulder: 1.5,
        median: 0.0,
        sidewalk: 0.0,
        rail: true,
    },
];

/// The road types a tool offers: rail for the Rail tool, the rest for Road.
pub fn road_types_for(tool: AreaTool) -> impl Iterator<Item = &'static RoadType> {
    let want_rail = tool == AreaTool::Railway;
    ROAD_TYPES.iter().filter(move |t| t.rail == want_rail)
}

/// A ready-made way: the settings a new road or railway starts from.
///
/// Egregoria's bar is a row of lane-pattern buttons — one-way, two lanes, four
/// with a divider, rail — because "what kind of road" is the question you
/// answer *before* drawing, not afterwards in a property panel. Same idea, as
/// data, so both shells offer the same set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WayPreset {
    pub name: &'static str,
    pub icon: &'static str,
    /// Which tool this preset belongs to.
    pub tool: AreaTool,
    /// Total width including any median, metres.
    pub width: f64,
    pub lanes: u32,
    /// Central reservation, metres — land between the carriageways.
    pub median: f64,
    pub surface: crate::model::RoadSurface,
    /// One-way: every lane runs the drawn direction.
    pub one_way: bool,
}

/// The shared presets, in bar order.
///
/// Widths are real: a 3.5 m lane is the international standard, so a two-lane
/// road is 7 m and a dual carriageway with two lanes each side plus a 4 m
/// median is 18 m. Getting these wrong is not cosmetic — the junction interface
/// distance is derived from width, so a road drawn at twice its real width eats
/// twice the junction.
pub const WAYS: &[WayPreset] = &[
    WayPreset {
        name: "Track",
        icon: "🛤",
        tool: AreaTool::Road,
        width: 4.0,
        lanes: 1,
        median: 0.0,
        surface: crate::model::RoadSurface::Dirt,
        one_way: true,
    },
    WayPreset {
        name: "Street",
        icon: "🛣",
        tool: AreaTool::Road,
        width: 7.0,
        lanes: 2,
        median: 0.0,
        surface: crate::model::RoadSurface::Asphalt,
        one_way: false,
    },
    WayPreset {
        name: "Avenue",
        icon: "🛣",
        tool: AreaTool::Road,
        width: 14.0,
        lanes: 4,
        median: 0.0,
        surface: crate::model::RoadSurface::Asphalt,
        one_way: false,
    },
    WayPreset {
        name: "Dual carriageway",
        icon: "🛤",
        tool: AreaTool::Road,
        width: 18.0,
        lanes: 4,
        median: 4.0,
        surface: crate::model::RoadSurface::Asphalt,
        one_way: false,
    },
    WayPreset {
        name: "Highway",
        icon: "🛣",
        tool: AreaTool::Road,
        width: 26.0,
        lanes: 6,
        median: 6.0,
        surface: crate::model::RoadSurface::Concrete,
        one_way: false,
    },
    WayPreset {
        name: "Single rail",
        icon: "🚆",
        tool: AreaTool::Railway,
        // Egregoria's `LaneKind::Rail.width()` is 5.3 m, which is the figure
        // that keeps track and road looking like they belong to one network.
        width: 5.3,
        lanes: 1,
        median: 0.0,
        surface: crate::model::RoadSurface::Gravel,
        one_way: false,
    },
    WayPreset {
        name: "Double rail",
        icon: "🚈",
        tool: AreaTool::Railway,
        width: 10.6,
        lanes: 2,
        median: 0.0,
        surface: crate::model::RoadSurface::Gravel,
        one_way: false,
    },
];

/// The presets for one tool.
pub fn ways_for(tool: AreaTool) -> impl Iterator<Item = &'static WayPreset> {
    WAYS.iter().filter(move |w| w.tool == tool)
}

/// Look a catalog item up by its persisted name.
pub fn item_by_name(name: &str) -> Option<(usize, &'static ItemKind)> {
    ITEMS.iter().enumerate().find(|(_, it)| it.name == name)
}

/// One placed item: which kind, and where it sits in local metres.
///
/// `pos` is `[x_east, y_north, ground_height]` — the third component is the
/// terrain height at placement, so a reload does not have to re-sample the DEM
/// (and items do not sink or float if the DEM changes resolution).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct PlacedItem {
    pub kind: String,
    pub pos: [f32; 3],
}

/// Egregoria's Material-ish palette (approximate), as `[r, g, b]` bytes, so
/// every shell's bar matches the same colours.
pub mod palette {
    /// Accent used for the active tool and the select triangle.
    pub const PRIMARY: [u8; 3] = [64, 150, 190];
    /// Translucent bar behind the tools row.
    pub const SECONDARY_CONTAINER: [u8; 3] = [26, 30, 36];
    /// Tool-properties strip above the tools row.
    pub const PRIMARY_CONTAINER: [u8; 3] = [34, 44, 52];
    /// Thin outline separating the properties strip from the tools row.
    pub const OUTLINE: [u8; 3] = [70, 84, 96];
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Every tool has its own properties strip.** Egregoria's toolbox shows
    /// one tool's settings at a time, which is what makes the strip answer
    /// "what will this make" instead of "here is everything the editor can do".
    #[test]
    fn each_tool_registers_only_its_own_properties() {
        // The drawing tools offer a road type; the land brush does not.
        assert!(properties_for(AreaTool::Road).contains(&ToolProp::WayPresets));
        assert!(properties_for(AreaTool::Railway).contains(&ToolProp::WayPresets));
        assert!(!properties_for(AreaTool::Terraform).contains(&ToolProp::WayPresets));
        assert_eq!(properties_for(AreaTool::Terraform), &[ToolProp::Land]);
        // Bridge is about the structure and nothing else.
        assert_eq!(properties_for(AreaTool::Bridge), &[ToolProp::Structure]);
        // Measure changes nothing, so it has nothing to set.
        assert!(properties_for(AreaTool::Measure).is_empty());
    }

    /// The road types are separated by what they carry, so the Rail tool never
    /// offers a motorway and the Road tool never offers track.
    #[test]
    fn rail_and_road_offer_different_types() {
        let road: Vec<&str> = road_types_for(AreaTool::Road).map(|t| t.name).collect();
        let rail: Vec<&str> = road_types_for(AreaTool::Railway).map(|t| t.name).collect();
        assert!(road.contains(&"Highway"));
        assert!(!road.iter().any(|n| n.contains("rail")));
        assert!(rail.iter().all(|n| n.contains("rail")));
        assert_eq!(road.len() + rail.len(), ROAD_TYPES.len());
    }

    /// Real widths: the junction interface is derived from width, so a road
    /// drawn at twice its real width eats twice the junction.
    #[test]
    fn road_type_widths_are_realistic_and_ordered() {
        let types: Vec<&RoadType> = road_types_for(AreaTool::Road).collect();
        for w in types.windows(2) {
            assert!(
                w[1].width() > w[0].width(),
                "{} ({} m) is not wider than {} ({} m)",
                w[1].name,
                w[1].width(),
                w[0].name,
                w[0].width()
            );
        }
        // A street is about 12 m kerb to kerb; a six-lane highway about 40.
        assert!((10.0..16.0).contains(&types[1].width()), "{}", types[1].width());
        // 6 x 3.65 m lanes, 2.5 m shoulders and a 6 m median is 32.9 m, which
        // is what a real six-lane dual carriageway measures.
        assert!((30.0..40.0).contains(&types[4].width()), "{}", types[4].width());
    }

    /// Every entry is presentable: a glyph to show and a line saying what it is
    /// for. A button with no thumbnail and no tip is a button you have to press
    /// to understand.
    #[test]
    fn every_road_type_has_a_thumbnail_and_a_tip() {
        for t in ROAD_TYPES {
            assert!(!t.icon.is_empty(), "{} has no icon", t.name);
            assert!(t.tip.len() > 10, "{} has no useful tip", t.name);
            assert!(t.lanes >= 1);
        }
    }

    /// Tools are grouped, and the groups are what the bar is divided by.
    #[test]
    fn every_tool_belongs_to_a_group_the_bar_can_show() {
        for b in LAYOUT {
            let g = b.tool.group();
            assert!(matches!(
                g,
                ToolGroup::Select | ToolGroup::Build | ToolGroup::Land | ToolGroup::Inspect
            ));
            assert!(!b.icon.is_empty(), "{} has no icon", b.label);
            assert!(b.tip.len() > 10, "{} has no useful tip", b.label);
        }
        // Every tool in the enum is reachable from the bar.
        for t in [
            AreaTool::Select,
            AreaTool::Road,
            AreaTool::Bridge,
            AreaTool::Wall,
            AreaTool::Intersection,
            AreaTool::Railway,
            AreaTool::Terraform,
            AreaTool::Bulldoze,
            AreaTool::Measure,
        ] {
            assert!(
                LAYOUT.iter().any(|b| b.tool == t),
                "{t:?} is not in the bar"
            );
        }
    }
}
