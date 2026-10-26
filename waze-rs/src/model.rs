//! Permissive models for the WME Features payload.
//!
//! The API returns ~16 top-level groups; we type the ones that matter
//! (segments, streets, users, venues) and keep the rest as raw JSON.

use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FeaturesResponse {
    #[serde(default)]
    pub segments: Option<Group<Segment>>,
    #[serde(default)]
    pub streets: Option<Group<Street>>,
    #[serde(default)]
    pub users: Option<Group<WazeUser>>,
    #[serde(default)]
    pub venues: Option<Group<Venue>>,
    #[serde(default)]
    pub nodes: Option<Group<Value>>,
    #[serde(default)]
    pub cities: Option<Group<Value>>,
    #[serde(default, rename = "mapComments")]
    pub map_comments: Option<Group<Value>>,
    #[serde(default)]
    pub junctions: Option<Group<Value>>,
}

/// A group is either a bare array or `{"objects": [...]}` depending on level.
#[derive(Debug, Clone)]
pub struct Group<T> {
    pub objects: Vec<T>,
}

impl<T> Default for Group<T> {
    fn default() -> Self {
        Group {
            objects: Vec::new(),
        }
    }
}

impl<'de, T: serde::de::DeserializeOwned> Deserialize<'de> for Group<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        use serde::de::Error as _;
        let v = Value::deserialize(d)?;
        match v {
            Value::Array(a) => {
                let objects = a
                    .into_iter()
                    .map(|x| serde_json::from_value(x).map_err(D::Error::custom))
                    .collect::<std::result::Result<Vec<T>, _>>()?;
                Ok(Group { objects })
            }
            Value::Object(o) => {
                let arr = o
                    .get("objects")
                    .cloned()
                    .unwrap_or(Value::Array(Vec::new()));
                let objects = serde_json::from_value::<Vec<T>>(arr).map_err(D::Error::custom)?;
                Ok(Group { objects })
            }
            _ => Ok(Group::default()),
        }
    }
}

/// Written back as `{"objects": […]}` — the shape the API uses for the
/// groups, so a cached answer can be read back with the same deserializer.
impl<T: Serialize> Serialize for Group<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("objects", &self.objects)?;
        map.end()
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Segment {
    pub id: i64,
    #[serde(rename = "roadType")]
    pub road_type: Option<i64>,
    #[serde(default)]
    pub geometry: Geometry,
    #[serde(default)]
    pub length: Option<f64>,
    #[serde(rename = "primaryStreetID")]
    pub primary_street_id: Option<i64>,
    #[serde(rename = "streetIDs", default)]
    pub street_ids: Vec<i64>,
    #[serde(rename = "fwdMaxSpeed")]
    pub fwd_max_speed: Option<Value>,
    #[serde(rename = "revMaxSpeed")]
    pub rev_max_speed: Option<Value>,
    #[serde(rename = "hasClosures", default)]
    pub has_closures: bool,
    #[serde(rename = "lockRank", default)]
    pub lock_rank: Option<i64>,
}

/// A GeoJSON geometry — WME sends `{"type":"LineString","coordinates":[…]}`
/// for the segment shape, **not** a bare array of points.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Geometry {
    /// `"LineString"` for road segments.
    #[serde(rename = "type", default)]
    pub kind: String,
    /// The vertices, in GeoJSON order: `[lon, lat]`.
    #[serde(default)]
    pub coordinates: Vec<[f64; 2]>,
}

impl Geometry {
    /// The vertices as `{lat, lon}` points.
    pub fn points(&self) -> Vec<Point> {
        self.coordinates
            .iter()
            .map(|c| Point {
                lat: c[1],
                lon: c[0],
            })
            .collect()
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Point {
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Street {
    pub id: i64,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WazeUser {
    pub id: i64,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Venue {
    /// Venue ids look like "25691844.257049515.1184210" — keep raw.
    pub id: Value,
    #[serde(default)]
    pub name: Option<String>,
}

impl FeaturesResponse {
    pub fn segments(&self) -> &[Segment] {
        self.segments
            .as_ref()
            .map(|g| g.objects.as_slice())
            .unwrap_or(&[])
    }

    pub fn street_name(&self, id: i64) -> Option<&str> {
        self.streets
            .as_ref()?
            .objects
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| s.name.as_deref())
    }
}
