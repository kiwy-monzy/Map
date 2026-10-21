//! Permissive models for the WME Features payload.
//!
//! The API returns ~16 top-level groups; we type the ones that matter
//! (segments, streets, users, venues) and keep the rest as raw JSON.

use serde::{Deserialize, Deserializer};
use serde_json::Value;

#[derive(Debug, Clone, Deserialize)]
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
        Group { objects: Vec::new() }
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
                let arr = o.get("objects").cloned().unwrap_or(Value::Array(Vec::new()));
                let objects = serde_json::from_value::<Vec<T>>(arr).map_err(D::Error::custom)?;
                Ok(Group { objects })
            }
            _ => Ok(Group::default()),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Segment {
    pub id: i64,
    #[serde(rename = "roadType")]
    pub road_type: Option<i64>,
    #[serde(default)]
    pub geometry: Vec<Point>,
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

#[derive(Debug, Clone, Deserialize)]
pub struct Point {
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Street {
    pub id: i64,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WazeUser {
    pub id: i64,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Venue {
    /// Venue ids look like "25691844.257049515.1184210" — keep raw.
    pub id: Value,
    #[serde(default)]
    pub name: Option<String>,
}

impl FeaturesResponse {
    pub fn segments(&self) -> &[Segment] {
        self.segments.as_ref().map(|g| g.objects.as_slice()).unwrap_or(&[])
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
