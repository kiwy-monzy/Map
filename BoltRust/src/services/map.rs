//! Map helpers: Google/Bolt encoded-polyline decoding, route assembly and geometry maths.
//!
//! All data here comes from the Quantumult X capture of
//! `POST /rides/search/getRideOptions`, which returns
//! `data.routes.taxi["0"] = [{ "type": "walking"|"driving", "points": "<encoded>" }, …]`.

use serde::{Deserialize, Serialize};

/// A WGS84 coordinate. Bolt sends `lng` before `lat`, so fields follow that order.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GeoPoint {
    pub lng: f64,
    pub lat: f64,
}

impl GeoPoint {
    pub const fn new(lng: f64, lat: f64) -> Self {
        Self { lng, lat }
    }

    /// Great-circle distance in metres to `other`.
    pub fn distance_m(&self, other: &GeoPoint) -> f64 {
        const R: f64 = 6_371_008.8;
        let lat1 = self.lat.to_radians();
        let lat2 = other.lat.to_radians();
        let dlat = (other.lat - self.lat).to_radians();
        let dlng = (other.lng - self.lng).to_radians();
        let a = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlng / 2.0).sin().powi(2);
        2.0 * R * a.sqrt().asin()
    }
}

/// Axis-aligned bounding box.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BBox {
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

impl BBox {
    pub fn from_points(points: &[GeoPoint]) -> Option<Self> {
        let mut iter = points.iter();
        let first = iter.next()?;
        let mut b = BBox {
            west: first.lng,
            east: first.lng,
            south: first.lat,
            north: first.lat,
        };
        for p in iter {
            b.west = b.west.min(p.lng);
            b.east = b.east.max(p.lng);
            b.south = b.south.min(p.lat);
            b.north = b.north.max(p.lat);
        }
        Some(b)
    }

    pub fn center(&self) -> GeoPoint {
        GeoPoint::new(
            (self.west + self.east) / 2.0,
            (self.south + self.north) / 2.0,
        )
    }
}

/// How a leg of a route is travelled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TravelMode {
    Walking,
    Driving,
    Other(String),
}

impl TravelMode {
    fn parse(raw: &str) -> Self {
        match raw {
            "walking" => TravelMode::Walking,
            "driving" => TravelMode::Driving,
            other => TravelMode::Other(other.to_string()),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            TravelMode::Walking => "walking",
            TravelMode::Driving => "driving",
            TravelMode::Other(s) => s.as_str(),
        }
    }
}

/// Raw JSON shape returned inside `data.routes.taxi[id]`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteSegmentRaw {
    #[serde(rename = "type")]
    pub kind: String,
    pub points: String,
}

/// A decoded leg of a route.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteSegment {
    pub mode: TravelMode,
    pub points: Vec<GeoPoint>,
}

impl RouteSegment {
    pub fn length_m(&self) -> f64 {
        path_length_m(&self.points)
    }
}

/// Raw JSON shape of `data.routes`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoutesMap {
    #[serde(default)]
    pub taxi: std::collections::HashMap<String, Vec<RouteSegmentRaw>>,
    #[serde(default)]
    pub rent: std::collections::HashMap<String, Vec<RouteSegmentRaw>>,
    #[serde(default)]
    pub carsharing: std::collections::HashMap<String, Vec<RouteSegmentRaw>>,
    #[serde(default)]
    pub public_transport: std::collections::HashMap<String, Vec<RouteSegmentRaw>>,
}

impl RoutesMap {
    /// Route id used by the quote (`"0"` in the capture).
    pub const DEFAULT_ROUTE_ID: &'static str = "0";

    /// Decoded taxi route for `route_id` (defaults to [`RoutesMap::DEFAULT_ROUTE_ID`]).
    pub fn taxi_route(&self, route_id: &str) -> Option<Route> {
        let raw = self.taxi.get(route_id)?;
        Some(Route::from_raw(raw))
    }

    pub fn default_taxi_route(&self) -> Option<Route> {
        self.taxi_route(Self::DEFAULT_ROUTE_ID)
    }
}

/// A full route made of ordered legs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Route {
    pub segments: Vec<RouteSegment>,
}

impl Route {
    pub fn from_raw(raw: &[RouteSegmentRaw]) -> Self {
        Self {
            segments: raw
                .iter()
                .map(|s| RouteSegment {
                    mode: TravelMode::parse(&s.kind),
                    points: decode_polyline(&s.points),
                })
                .collect(),
        }
    }

    /// Every point, legs concatenated (including the join points).
    pub fn all_points(&self) -> Vec<GeoPoint> {
        let mut out = Vec::new();
        for seg in &self.segments {
            out.extend_from_slice(&seg.points);
        }
        out
    }

    pub fn bbox(&self) -> Option<BBox> {
        BBox::from_points(&self.all_points())
    }

    pub fn length_m(&self) -> f64 {
        self.segments.iter().map(|s| s.length_m()).sum()
    }

    pub fn start(&self) -> Option<GeoPoint> {
        self.segments.first().and_then(|s| s.points.first()).copied()
    }

    pub fn end(&self) -> Option<GeoPoint> {
        self.segments.last().and_then(|s| s.points.last()).copied()
    }

    pub fn point_count(&self) -> usize {
        self.segments.iter().map(|s| s.points.len()).sum()
    }

    /// Re-encodes the whole route as one polyline string.
    pub fn encode(&self) -> String {
        encode_polyline(&self.all_points())
    }
}

/// Decodes a single short driver-to-rider leg from `polling/v1/rider`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PollRouteSegment {
    pub polyline: String,
    pub color: String,
}

impl PollRouteSegment {
    pub fn decode(&self) -> Vec<GeoPoint> {
        decode_polyline(&self.polyline)
    }
}

/// Decode a precision-5 encoded polyline into [`GeoPoint`]s.
///
/// ```
/// use bolt_rust::services::map::decode_polyline;
/// let pts = decode_polyline("_p~iF~ps|U_ulLnnqC_mqNvxq`@");
/// assert_eq!(pts.len(), 3);
/// assert!((pts[0].lng - -120.2).abs() < 1e-9);
/// assert!((pts[2].lat - 43.252).abs() < 1e-9);
/// ```
pub fn decode_polyline(encoded: &str) -> Vec<GeoPoint> {
    const FACTOR: f64 = 100_000.0;
    let mut out = Vec::new();
    let bytes: Vec<char> = encoded.chars().collect();
    let mut index = 0usize;
    let mut lat: i64 = 0;
    let mut lng: i64 = 0;

    while index < bytes.len() {
        // latitude
        let mut result: i64 = 0;
        let mut shift = 0;
        loop {
            let b = bytes[index] as i64 - 63;
            index += 1;
            result |= (b & 0x1f) << shift;
            shift += 5;
            if b < 0x20 {
                break;
            }
        }
        lat += if result & 1 != 0 {
            !(result >> 1)
        } else {
            result >> 1
        };

        // longitude
        if index >= bytes.len() {
            break;
        }
        let mut result: i64 = 0;
        let mut shift = 0;
        loop {
            let b = bytes[index] as i64 - 63;
            index += 1;
            result |= (b & 0x1f) << shift;
            shift += 5;
            if b < 0x20 {
                break;
            }
        }
        lng += if result & 1 != 0 {
            !(result >> 1)
        } else {
            result >> 1
        };

        out.push(GeoPoint::new(lng as f64 / FACTOR, lat as f64 / FACTOR));
    }
    out
}

/// Encode points back into the precision-5 polyline format (round-trip of [`decode_polyline`]).
pub fn encode_polyline(points: &[GeoPoint]) -> String {
    let mut out = String::new();
    let mut prev_lat: i64 = 0;
    let mut prev_lng: i64 = 0;
    for p in points {
        let lat = (p.lat * 100_000.0).round() as i64;
        let lng = (p.lng * 100_000.0).round() as i64;
        encode_value(lat - prev_lat, &mut out);
        encode_value(lng - prev_lng, &mut out);
        prev_lat = lat;
        prev_lng = lng;
    }
    out
}

fn encode_value(value: i64, out: &mut String) {
    let v = if value < 0 {
        !(value << 1)
    } else {
        value << 1
    };
    let mut v = v;
    loop {
        if v >= 0x20 {
            out.push((((0x20 | (v & 0x1f)) + 63) as u8) as char);
            v >>= 5;
        } else {
            out.push(((v + 63) as u8) as char);
            break;
        }
    }
}

/// Total length of a point path in metres.
pub fn path_length_m(points: &[GeoPoint]) -> f64 {
    points.windows(2).map(|w| w[0].distance_m(&w[1])).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_reference_polyline() {
        let pts = decode_polyline("_p~iF~ps|U_ulLnnqC_mqNvxq`@");
        assert_eq!(pts.len(), 3);
        assert!((pts[0].lng - -120.2).abs() < 1e-9, "lng={}", pts[0].lng);
        assert!((pts[0].lat - 38.5).abs() < 1e-9, "lat={}", pts[0].lat);
        assert!((pts[1].lng - -120.95).abs() < 1e-9, "lng={}", pts[1].lng);
        assert!((pts[1].lat - 40.7).abs() < 1e-9, "lat={}", pts[1].lat);
        assert!((pts[2].lng - -126.453).abs() < 1e-9, "lng={}", pts[2].lng);
        assert!((pts[2].lat - 43.252).abs() < 1e-9, "lat={}", pts[2].lat);
    }

    #[test]
    fn round_trips() {
        let pts = vec![
            GeoPoint::new(39.22381, -6.77798),
            GeoPoint::new(39.22382, -6.77815),
            GeoPoint::new(39.14771, -6.84067),
        ];
        let enc = encode_polyline(&pts);
        let back = decode_polyline(&enc);
        assert_eq!(back.len(), pts.len());
        for (a, b) in pts.iter().zip(back.iter()) {
            assert!((a.lng - b.lng).abs() < 1e-5);
            assert!((a.lat - b.lat).abs() < 1e-5);
        }
    }

    #[test]
    fn bbox_and_length() {
        let route = Route::from_raw(&[
            RouteSegmentRaw {
                kind: "walking".into(),
                points: "jyjh@y{knFPAN?".into(),
            },
            RouteSegmentRaw {
                kind: "driving".into(),
                points: "lzjh@{{knFVnCErE~JdAE|C[hBuGlK]r@Fx@t^bWlBjBnRbUtB`B`DnAhCd@zObAbh@rJpCJvDSzCw@bCkA`DyCxRi_@f@`@`bAAbD_BzFqDpAGjEfBn@`@t@`A~AhPzHnC~HhL\\Pb@CbEsAl@B`C~BpMtFvA`Ad@|BiAhEu@rMrBnEZxAwBdG`@pIxB|BnE|C|K~@xEFjSpj@bQ~OUlIfAvD|DF`AVxCgAt@G~AXnBv@nBq@rE^h@sDTObRnHxMbBxH^c@pOTfFvCd_@j@bDnAtCIVgA`@Aj@nBlJtGpSLjAA|COtAiEvQGrA`@vGmGda@o@bA{ErDqAlBu@`C?xG]xIFfD".into(),
            },
        ]);
        assert_eq!(route.segments.len(), 2);
        assert_eq!(route.segments[0].mode, TravelMode::Walking);
        assert_eq!(route.segments[1].mode, TravelMode::Driving);
        let bbox = route.bbox().unwrap();
        assert!(bbox.west < bbox.east && bbox.south < bbox.north);
        assert!(route.length_m() > 14_000.0, "captured route is ~15.8 km");
    }

    /// The walking leg of the captured route must start at the pickup the
    /// request body sent (`{-6.7779764354949235, 39.223812180374054}` –
    /// Maisha Executive Motel, Sinza). This pins the decoder to real data.
    #[test]
    fn captured_polyline_starts_at_pickup() {
        let leg = decode_polyline("jyjh@y{knFPAN?");
        assert_eq!(leg.len(), 3);
        let start = leg[0];
        assert!(
            (start.lng - 39.223_812_180_374_054).abs() < 1e-5,
            "lng={}",
            start.lng
        );
        assert!(
            (start.lat - -6.777_976_435_494_923_5).abs() < 1e-5,
            "lat={}",
            start.lat
        );
    }
}
