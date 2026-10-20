/// Decode saved MVT tiles and print all available keys
use std::env;
use std::fs;
use std::io::Read;
use std::path::Path;
use prost::Message;
use std::collections::BTreeMap;

include!(concat!(env!("OUT_DIR"), "/vector_tile.rs"));

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = env::args().collect();
    for f in args[1..].iter() {
        decode_file(Path::new(f))?;
    }
    Ok(())
}

fn decode_file(path: &Path) -> anyhow::Result<()> {
    let mut data = Vec::new();
    fs::File::open(path)?.read_to_end(&mut data)?;

    let decoded = if data.len() >= 2 && data[0] == 0x1f && data[1] == 0x8b {
        let mut dec = flate2::read::GzDecoder::new(data.as_slice());
        let mut out = Vec::new();
        dec.read_to_end(&mut out)?;
        out
    } else {
        data
    };

    let tile = Tile::decode(decoded.as_slice())?;
    let name = path.file_name().unwrap().to_string_lossy();
    println!("=== {} === ({} bytes)", name, decoded.len());

    for layer in &tile.layers {
        println!("  Layer '{}': {} features", layer.name, layer.features.len());

        if layer.name != "building" { continue; }

        // Collect all unique keys used across features
        let keys: Vec<&str> = layer.keys.iter().map(|s| s.as_str()).collect();
        let mut used_keys: BTreeMap<&str, usize> = BTreeMap::new();

        for feat in &layer.features {
            for w in feat.tags.chunks(2) {
                if let (Some(&ki), Some(&vi)) = (w.first(), w.get(1)) {
                    if let Some(k) = keys.get(ki as usize) {
                        *used_keys.entry(k).or_insert(0) += 1;
                    }
                }
            }
        }

        println!("    Used keys:");
        for (k, count) in &used_keys {
            println!("      {} ({} features)", k, count);
        }

        // Check first feature's values
        if let Some(feat) = layer.features.first() {
            println!("    Sample feature keys/values:");
            for w in feat.tags.chunks(2) {
                if let (Some(&ki), Some(&vi)) = (w.first(), w.get(1)) {
                    let k = keys.get(ki as usize).unwrap_or(&"?");
                    let v = layer.values.get(vi as usize);
                    match v {
                        Some(val) => {
                            let vs = if let Some(s) = &val.string_value { s.clone() }
                                else if let Some(f) = val.float_value { format!("{}", f) }
                                else if let Some(d) = val.double_value { format!("{}", d) }
                                else if let Some(i) = val.int_value { format!("{}", i) }
                                else if let Some(u) = val.uint_value { format!("{}", u) }
                                else { "?".to_string() };
                            println!("      {} = {}", k, vs);
                        }
                        None => println!("      {} = ?", k),
                    }
                }
            }
        }
    }
    Ok(())
}
