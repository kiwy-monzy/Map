//! Location-tree models for the NAPA (National Address Postcode Authority)
//! hierarchy.
//!
//! NAPA models Tanzania as a fixed level chain:
//!
//! ```text
//! Country(1) → Zone(2) → Region(3) → District(4) → Council(5)
//!            → Ward(6) → Street/Mtaa(7) → Road/Barabara(8) → Address/Anwani(9)
//! ```
//!
//! The **5-digit POSTCODE** lives on the **Ward** (level 6). The
//! **ADDRESS CODE** lives on the **Address** (level 9) and is built from
//! `ward-postcode` + `area` + `street` + `number`, e.g. `12102-01-030-0001`.

use serde::Deserialize;
use serde_json::Value;

// ── levels ───────────────────────────────────────────────────────────────────

/// Numeric level ids used by the NAPA API (`level.id`).
pub const LEVEL_COUNTRY: i64 = 1;
pub const LEVEL_ZONE: i64 = 2;
pub const LEVEL_REGION: i64 = 3;
pub const LEVEL_DISTRICT: i64 = 4;
pub const LEVEL_COUNCIL: i64 = 5;
pub const LEVEL_WARD: i64 = 6;
pub const LEVEL_STREET: i64 = 7;
pub const LEVEL_ROAD: i64 = 8;
pub const LEVEL_ADDRESS: i64 = 9;

/// A level as returned by the API: `{"id": 6, "name": "Ward"}`.
#[derive(Debug, Clone, Deserialize)]
pub struct Level {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub name: Option<String>,
}

impl Level {
    /// Canonical level name for a numeric level id.
    pub fn name_for(id: i64) -> &'static str {
        match id {
            LEVEL_COUNTRY => "Country",
            LEVEL_ZONE => "Zone",
            LEVEL_REGION => "Region",
            LEVEL_DISTRICT => "District",
            LEVEL_COUNCIL => "Council",
            LEVEL_WARD => "Ward",
            LEVEL_STREET => "Street",
            LEVEL_ROAD => "Road",
            LEVEL_ADDRESS => "Address",
            _ => "Unknown",
        }
    }
}

// ── tree items (region → district → council → ward → mtaa) ──────────────────

/// A node of the administrative tree.
///
/// Every level (region/district/council/ward/mtaa) shares this shape:
/// `id`, `name`, `postcode`, `level`, `parent`.
#[derive(Debug, Clone, Deserialize)]
pub struct NapaItem {
    pub id: i64,
    pub name: String,
    /// Postcode — present on regions ("11"), districts ("121"), councils
    /// ("121") and wards ("12102"); absent on mtaa/streets.
    /// Kept raw because the API mixes strings and numbers.
    #[serde(default)]
    pub postcode: Option<Value>,
    #[serde(default)]
    pub level: Option<Level>,
    #[serde(default)]
    pub parent: Option<Value>,
}

impl NapaItem {
    /// Normalised postcode, or `None` when the node carries no postcode.
    ///
    /// The API sends `null` for streets and plain strings/numbers elsewhere.
    pub fn postcode_str(&self) -> Option<String> {
        match self.postcode.as_ref()? {
            Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        }
    }

    /// Level name, e.g. `"Ward"`. Falls back to the numeric-id mapping.
    pub fn level_name(&self) -> &str {
        if let Some(l) = &self.level {
            if let Some(n) = l.name.as_deref() {
                if !n.is_empty() {
                    return n;
                }
            }
            if let Some(id) = l.id {
                return Level::name_for(id);
            }
        }
        "Unknown"
    }

    /// Numeric level id, if known.
    pub fn level_id(&self) -> Option<i64> {
        self.level.as_ref().and_then(|l| l.id)
    }

    /// `"BUGURUNI (12102)"` — name plus postcode when there is one.
    pub fn display(&self) -> String {
        match self.postcode_str() {
            Some(pc) => format!("{}  ({pc})", self.name),
            None => self.name.clone(),
        }
    }

    /// Name of the parent node, if the API sent one.
    pub fn parent_name(&self) -> Option<&str> {
        self.parent
            .as_ref()
            .and_then(|p| p.get("name"))
            .and_then(Value::as_str)
    }
}

// ── roads (Barabara) ────────────────────────────────────────────────────────

/// A road (Barabara) — the level between a mtaa and the house numbers.
///
/// Returned by `POST /pub/drill_locations`.
#[derive(Debug, Clone, Deserialize)]
pub struct Road {
    pub id: i64,
    pub name: String,
    #[serde(default)]
    pub code: Option<String>,
    /// Number of registered addresses on this road (0 when not surveyed).
    #[serde(default)]
    pub addresses: Option<i64>,
    #[serde(default)]
    pub has_pillar: Option<i64>,
}

impl Road {
    pub fn display(&self) -> String {
        match &self.code {
            Some(c) if !c.is_empty() => format!("{}  ({c})", self.name),
            _ => self.name.clone(),
        }
    }
}

// ── addresses (Anwani) ──────────────────────────────────────────────────────

/// A single house number (Anwani) with its **ADDRESS CODE**.
///
/// Returned by `GET /pub/skip_addresses/{road_id}`.
#[derive(Debug, Clone, Deserialize)]
pub struct Address {
    pub id: i64,
    /// House number, e.g. `"12A"`.
    #[serde(default)]
    pub number: Option<String>,
    /// Full address code, e.g. `"12102-01-030-0001"`.
    #[serde(default)]
    pub code: Option<String>,
    /// The same code without separators, e.g. `"12102010300001"`.
    #[serde(default, rename = "trimedCode")]
    pub trimmed_code: Option<String>,
    /// Optional occupant / business name.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default, deserialize_with = "de_f64")]
    pub latitude: Option<f64>,
    #[serde(default, deserialize_with = "de_f64")]
    pub longitude: Option<f64>,
    /// Ward postcode this address belongs to (number on the wire).
    #[serde(default)]
    pub postcode: Option<Value>,
}

impl Address {
    /// Normalised postcode of the address.
    pub fn postcode_str(&self) -> Option<String> {
        match self.postcode.as_ref()? {
            Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        }
    }

    /// The address code, falling back to the trimmed variant.
    pub fn address_code(&self) -> Option<&str> {
        self.code
            .as_deref()
            .filter(|c| !c.is_empty())
            .or(self.trimmed_code.as_deref())
            .filter(|c| !c.is_empty())
    }

    pub fn display(&self) -> String {
        let num = self.number.clone().unwrap_or_default();
        match self.address_code() {
            Some(code) => {
                if num.is_empty() {
                    code.to_string()
                } else {
                    format!("{num}  ({code})")
                }
            }
            None => num,
        }
    }
}

/// Accepts a JSON number **or** a numeric string (the API sends lat/lon as
/// strings) and yields `None` for `null`/empty.
fn de_f64<'de, D>(d: D) -> Result<Option<f64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let v = Value::deserialize(d)?;
    Ok(match v {
        Value::Null => None,
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn item_postcode_accepts_string_and_number() {
        let s: NapaItem = serde_json::from_value(json!({"id": 1, "name": "X", "postcode": "12102"})).unwrap();
        assert_eq!(s.postcode_str().as_deref(), Some("12102"));

        let n: NapaItem = serde_json::from_value(json!({"id": 1, "name": "X", "postcode": 12102})).unwrap();
        assert_eq!(s.postcode_str().as_deref(), Some("12102"));
        assert_eq!(n.postcode_str().as_deref(), Some("12102"));
    }

    #[test]
    fn item_postcode_none_for_null_and_missing() {
        let nul: NapaItem = serde_json::from_value(json!({"id": 1, "name": "X", "postcode": null})).unwrap();
        assert_eq!(nul.postcode_str(), None);

        let missing: NapaItem = serde_json::from_value(json!({"id": 1, "name": "X"})).unwrap();
        assert_eq!(missing.postcode_str(), None);

        let empty: NapaItem = serde_json::from_value(json!({"id": 1, "name": "X", "postcode": ""})).unwrap();
        assert_eq!(empty.postcode_str(), None);
    }

    #[test]
    fn level_name_falls_back_to_id() {
        let w: NapaItem =
            serde_json::from_value(json!({"id": 1, "name": "BUGURUNI", "level": {"id": 6}})).unwrap();
        assert_eq!(w.level_name(), "Ward");
        assert_eq!(w.level_id(), Some(LEVEL_WARD));

        let named: NapaItem = serde_json::from_value(
            json!({"id": 1, "name": "X", "level": {"id": 6, "name": "Ward"}}),
        )
        .unwrap();
        assert_eq!(named.level_name(), "Ward");

        let unknown: NapaItem = serde_json::from_value(json!({"id": 1, "name": "X"})).unwrap();
        assert_eq!(unknown.level_name(), "Unknown");
    }

    #[test]
    fn level_id_names() {
        assert_eq!(Level::name_for(LEVEL_COUNTRY), "Country");
        assert_eq!(Level::name_for(LEVEL_REGION), "Region");
        assert_eq!(Level::name_for(LEVEL_WARD), "Ward");
        assert_eq!(Level::name_for(LEVEL_STREET), "Street");
        assert_eq!(Level::name_for(99), "Unknown");
    }

    #[test]
    fn road_parses() {
        let r: Road = serde_json::from_value(json!({
            "id": 510263, "name": "ALLYEN ST.", "hasPillar": 0, "code": null,
            "addresses": 0, "todayAddresses": 0
        }))
        .unwrap();
        assert_eq!(r.id, 510263);
        assert_eq!(r.name, "ALLYEN ST.");
        assert_eq!(r.code, None);
        assert_eq!(r.display(), "ALLYEN ST.");
    }

    #[test]
    fn address_parses_string_and_numeric_coords() {
        let a: Address = serde_json::from_value(json!({
            "id": 12542299, "number": "1", "code": "12102-01-030-0001",
            "trimedCode": "12102010300001", "name": null,
            "latitude": "-6.8336071", "longitude": "39.2462448", "postcode": 12102
        }))
        .unwrap();
        assert_eq!(a.address_code(), Some("12102-01-030-0001"));
        assert_eq!(a.trimmed_code.as_deref(), Some("12102010300001"));
        assert_eq!(a.postcode_str().as_deref(), Some("12102"));
        assert!((a.latitude.unwrap() - -6.8336071).abs() < 1e-9);
        assert!((a.longitude.unwrap() - 39.2462448).abs() < 1e-9);

        let b: Address = serde_json::from_value(json!({
            "id": 1, "number": "2", "code": null, "trimedCode": "12102010300002",
            "latitude": -6.83, "longitude": 39.24, "postcode": "12102"
        }))
        .unwrap();
        // falls back to the trimmed code when `code` is null
        assert_eq!(b.address_code(), Some("12102010300002"));
        assert!((b.latitude.unwrap() - -6.83).abs() < 1e-9);
    }
}

