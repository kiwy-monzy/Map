use bytes::{Bytes, BytesMut, BufMut};

fn put_varint(buf: &mut BytesMut, mut value: u64) {
    loop {
        if value < 128 {
            buf.put_u8(value as u8);
            break;
        }
        buf.put_u8(((value & 0x7F) | 0x80) as u8);
        value >>= 7;
    }
}

fn put_zigzag(buf: &mut BytesMut, value: i64) {
    let zv = ((value << 1) ^ (value >> 63)) as u64;
    put_varint(buf, zv);
}

fn put_tag(buf: &mut BytesMut, field: u32, wire_type: u32) {
    put_varint(buf, ((field << 3) | wire_type) as u64);
}

fn put_field_string(buf: &mut BytesMut, s: &str) {
    put_tag(buf, 1, 2);
    put_varint(buf, s.len() as u64);
    buf.extend_from_slice(s.as_bytes());
}

fn put_field_double(buf: &mut BytesMut, val: f64) {
    put_tag(buf, 3, 1);
    buf.extend_from_slice(&val.to_le_bytes());
}

fn put_field_bool(buf: &mut BytesMut, val: bool) {
    put_tag(buf, 7, 0);
    put_varint(buf, if val { 1 } else { 0 });
}

pub struct MvtEncoder {
    layers: Vec<Vec<u8>>,
}

impl MvtEncoder {
    pub fn new() -> Self {
        MvtEncoder { layers: Vec::new() }
    }

    pub fn add_layer(&mut self, name: &str, extent: u32) -> MvtLayerEncoder {
        MvtLayerEncoder::new(name, extent)
    }

    pub fn commit_layer(&mut self, layer: MvtLayerEncoder) {
        self.layers.push(layer.encode());
    }

    pub fn encode(&self) -> Bytes {
        let mut buf = BytesMut::new();
        for ld in &self.layers {
            put_tag(&mut buf, 3, 2);
            put_varint(&mut buf, ld.len() as u64);
            buf.extend_from_slice(ld);
        }
        buf.freeze()
    }
}

pub struct MvtLayerEncoder {
    name: String,
    extent: u32,
    features: Vec<Vec<u8>>,
    keys: Vec<String>,
    values: Vec<Vec<u8>>,
}

impl MvtLayerEncoder {
    pub fn new(name: &str, extent: u32) -> Self {
        MvtLayerEncoder {
            name: name.to_string(),
            extent,
            features: Vec::new(),
            keys: Vec::new(),
            values: Vec::new(),
        }
    }

    /// MVT spec allows tile-buffer values somewhat outside [0, extent], but
    /// MapLibre enforces a stricter cap (around 4×extent). Clamping every emitted
    /// coordinate to ±extent prevents the "Geometry exceeds allowed extent"
    /// warning while still rendering features that slightly cross tile bounds.
    #[inline]
    fn clamp_tile(&self, v: i64) -> i64 {
        let e = self.extent as i64;
        v.clamp(-e, 2 * e)
    }

    pub fn add_point_feature(&mut self, x: f64, y: f64, props: Vec<(String, serde_json::Value)>) {
        let tx = self.clamp_tile((x * self.extent as f64) as i64);
        let ty = self.clamp_tile((y * self.extent as f64) as i64);
        let mut g = BytesMut::new();
        put_varint(&mut g, 9);
        put_zigzag(&mut g, tx);
        put_zigzag(&mut g, ty);
        self.push_feature(1, g, props);
    }

    pub fn add_multipoint_feature(&mut self, points: &[(f64, f64)], props: Vec<(String, serde_json::Value)>) {
        let mut g = BytesMut::new();
        let count = points.len() as u32;
        let cmd: u32 = (1 & 0x7) | (count << 3);
        put_varint(&mut g, cmd as u64);
        let mut cx = 0i64;
        let mut cy = 0i64;
        for &(x, y) in points {
            let tx = self.clamp_tile((x * self.extent as f64) as i64);
            let ty = self.clamp_tile((y * self.extent as f64) as i64);
            put_zigzag(&mut g, tx - cx);
            put_zigzag(&mut g, ty - cy);
            cx = tx;
            cy = ty;
        }
        self.push_feature(1, g, props);
    }

    pub fn add_linestring_feature(&mut self, coords: &[(f64, f64)], props: Vec<(String, serde_json::Value)>) {
        if coords.len() < 2 {
            return;
        }
        let mut g = BytesMut::new();
        let mut cx = 0i64;
        let mut cy = 0i64;

        let (sx, sy) = coords[0];
        let stx = self.clamp_tile((sx * self.extent as f64) as i64);
        let sty = self.clamp_tile((sy * self.extent as f64) as i64);
        put_varint(&mut g, 9);
        put_zigzag(&mut g, stx - cx);
        put_zigzag(&mut g, sty - cy);
        cx = stx;
        cy = sty;

        let remaining = (coords.len() - 1) as u32;
        let cmd: u32 = (2 & 0x7) | (remaining << 3);
        put_varint(&mut g, cmd as u64);
        for &(x, y) in &coords[1..] {
            let tx = self.clamp_tile((x * self.extent as f64) as i64);
            let ty = self.clamp_tile((y * self.extent as f64) as i64);
            put_zigzag(&mut g, tx - cx);
            put_zigzag(&mut g, ty - cy);
            cx = tx;
            cy = ty;
        }

        self.push_feature(2, g, props);
    }

    pub fn add_polygon_feature(&mut self, rings: &[Vec<(f64, f64)>], props: Vec<(String, serde_json::Value)>) {
        let mut g = BytesMut::new();
        let mut cx = 0i64;
        let mut cy = 0i64;

        for ring in rings {
            if ring.len() < 3 {
                continue;
            }

            let (sx, sy) = ring[0];
            let stx = self.clamp_tile((sx * self.extent as f64) as i64);
            let sty = self.clamp_tile((sy * self.extent as f64) as i64);
            put_varint(&mut g, 9);
            put_zigzag(&mut g, stx - cx);
            put_zigzag(&mut g, sty - cy);
            cx = stx;
            cy = sty;

            let remaining = (ring.len() - 1) as u32;
            let cmd: u32 = (2 & 0x7) | (remaining << 3);
            put_varint(&mut g, cmd as u64);
            for &(x, y) in &ring[1..] {
                let tx = self.clamp_tile((x * self.extent as f64) as i64);
                let ty = self.clamp_tile((y * self.extent as f64) as i64);
                put_zigzag(&mut g, tx - cx);
                put_zigzag(&mut g, ty - cy);
                cx = tx;
                cy = ty;
            }

            put_varint(&mut g, 15);
        }

        self.push_feature(3, g, props);
    }

    fn push_feature(&mut self, geom_type: u32, geom: BytesMut, props: Vec<(String, serde_json::Value)>) {
        let mut tag_pairs = Vec::new();
        for (key, value) in &props {
            let ki = self.keys.iter().position(|k| k == key).unwrap_or_else(|| {
                self.keys.push(key.clone());
                self.keys.len() - 1
            });
            let ev = encode_value(value);
            let vi = self.values.iter().position(|v| *v == ev).unwrap_or_else(|| {
                self.values.push(ev);
                self.values.len() - 1
            });
            tag_pairs.push((ki as u32, vi as u32));
        }

        let mut fb = BytesMut::new();
        if !tag_pairs.is_empty() {
            put_tag(&mut fb, 2, 2);
            let mut td = BytesMut::new();
            for &(k, v) in &tag_pairs {
                put_varint(&mut td, k as u64);
                put_varint(&mut td, v as u64);
            }
            put_varint(&mut fb, td.len() as u64);
            fb.extend_from_slice(&td);
        }

        put_tag(&mut fb, 3, 0);
        put_varint(&mut fb, geom_type as u64);

        put_tag(&mut fb, 4, 2);
        put_varint(&mut fb, geom.len() as u64);
        fb.extend_from_slice(&geom);

        self.features.push(fb.freeze().to_vec());
    }

    fn encode(&self) -> Vec<u8> {
        // MVT Layer field numbers (vector_tile.proto v2.1):
        //   name=1, features=2, keys=3, values=4, extent=5, version=15.
        let mut buf = BytesMut::new();
        put_field_string(&mut buf, &self.name);

        for fd in &self.features {
            put_tag(&mut buf, 2, 2);
            put_varint(&mut buf, fd.len() as u64);
            buf.extend_from_slice(fd);
        }
        for key in &self.keys {
            put_tag(&mut buf, 3, 2);
            put_varint(&mut buf, key.len() as u64);
            buf.extend_from_slice(key.as_bytes());
        }
        for vd in &self.values {
            put_tag(&mut buf, 4, 2);
            put_varint(&mut buf, vd.len() as u64);
            buf.extend_from_slice(vd);
        }
        put_tag(&mut buf, 5, 0);
        put_varint(&mut buf, self.extent as u64);
        put_tag(&mut buf, 15, 0);
        put_varint(&mut buf, 2);
        buf.freeze().to_vec()
    }
}

fn encode_value(value: &serde_json::Value) -> Vec<u8> {
    let mut buf = BytesMut::new();
    match value {
        serde_json::Value::String(s) => put_field_string(&mut buf, s),
        serde_json::Value::Number(n) => {
            if let Some(v) = n.as_i64() {
                put_tag(&mut buf, 4, 0);
                put_varint(&mut buf, v as u64);
            } else if let Some(v) = n.as_f64() {
                put_field_double(&mut buf, v);
            } else {
                let s = n.to_string();
                put_field_string(&mut buf, &s);
            }
        }
        serde_json::Value::Bool(b) => put_field_bool(&mut buf, *b),
        _ => {
            let s = value.to_string();
            put_field_string(&mut buf, &s);
        }
    }
    buf.freeze().to_vec()
}
