//! Minimal little-endian WKB encoder for LINESTRING and POLYGON.
//! SRID is assumed 4326 (WGS84) — stored as plain WKB (no EWKB), since downstream
//! we only re-decode in our own code paths.

const WKB_LE: u8 = 1;
const T_LINESTRING: u32 = 2;
const T_POLYGON: u32 = 3;
const T_MULTIPOLYGON: u32 = 6;

fn push_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn push_f64(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn push_ring(out: &mut Vec<u8>, ring: &[(f64, f64)]) {
    push_u32(out, ring.len() as u32);
    for &(lon, lat) in ring {
        push_f64(out, lon);
        push_f64(out, lat);
    }
}

pub fn linestring(coords: &[(f64, f64)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(9 + coords.len() * 16);
    out.push(WKB_LE);
    push_u32(&mut out, T_LINESTRING);
    push_u32(&mut out, coords.len() as u32);
    for &(lon, lat) in coords {
        push_f64(&mut out, lon);
        push_f64(&mut out, lat);
    }
    out
}

pub fn polygon(rings: &[Vec<(f64, f64)>]) -> Vec<u8> {
    let total: usize = rings.iter().map(|r| r.len()).sum();
    let mut out = Vec::with_capacity(9 + 4 + rings.len() * 4 + total * 16);
    out.push(WKB_LE);
    push_u32(&mut out, T_POLYGON);
    push_u32(&mut out, rings.len() as u32);
    for r in rings {
        push_ring(&mut out, r);
    }
    out
}

pub fn multipolygon(polys: &[Vec<Vec<(f64, f64)>>]) -> Vec<u8> {
    let mut out = Vec::with_capacity(9 + 4);
    out.push(WKB_LE);
    push_u32(&mut out, T_MULTIPOLYGON);
    push_u32(&mut out, polys.len() as u32);
    for rings in polys {
        // each member is itself a full WKB polygon
        let p = polygon(rings);
        out.extend_from_slice(&p);
    }
    out
}
