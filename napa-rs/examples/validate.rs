//! Validate a NAPA dump.
//!
//! Checks two different things:
//!
//! * **integrity** — does the dump hang together? (unknown parent ids,
//!   malformed postcodes, unreadable files) → a problem here is a bug in
//!   `napa-dump`.
//! * **NAPA data gaps** — things NAPA itself is missing or inconsistent
//!   about (wards without a postcode, address codes whose prefix belongs to
//!   an older ward). These are reported as notes, not failures.
//!
//! ```sh
//! cargo run --release --example validate -- --dir data/napa
//! ```
//!
//! Streams the files, so the multi-GB address level is fine.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use serde_json::Value;

struct Report {
    /// A bug in the dump / client.
    integrity: Vec<String>,
    /// A gap or inconsistency in NAPA's own data.
    gaps: Vec<String>,
}

impl Report {
    fn bad(&mut self, msg: String) {
        self.integrity.push(msg);
    }
    fn gap(&mut self, msg: String) {
        self.gaps.push(msg);
    }
}

fn main() {
    let mut dir = PathBuf::from("data/napa");
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--dir" => dir = PathBuf::from(it.next().expect("--dir <path>")),
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }

    let mut r = Report {
        integrity: Vec::new(),
        gaps: Vec::new(),
    };

    // ── ids per level ────────────────────────────────────────────────────────
    let region_ids = ids(&dir.join("regions.jsonl"), &mut r);
    let district_ids = ids(&dir.join("districts.jsonl"), &mut r);
    let ward_ids = ids(&dir.join("wards.jsonl"), &mut r);
    let street_ids = ids(&dir.join("streets.jsonl"), &mut r);
    let road_ids = ids(&dir.join("roads.jsonl"), &mut r);

    println!("regions   : {}", region_ids.len());
    println!("districts : {}", district_ids.len());
    println!("wards     : {}", ward_ids.len());
    println!("streets   : {}", street_ids.len());
    println!("roads     : {}", road_ids.len());

    // ── regions: postcode present and unique ────────────────────────────────
    let mut seen_region_pc = HashSet::new();
    for_each(&dir.join("regions.jsonl"), &mut r, |v, rep| {
        let name = str(v, "name");
        match v.get("postcode").and_then(Value::as_str) {
            Some(pc) => {
                if !pc.chars().all(|c| c.is_ascii_digit()) {
                    rep.bad(format!("region {name}: postcode {pc} is not numeric"));
                }
                if !seen_region_pc.insert(pc.to_string()) {
                    rep.bad(format!("region {name}: duplicate postcode {pc}"));
                }
            }
            None => rep.gap(format!("region {name}: no postcode")),
        }
    });

    // ── districts: parent region must exist ─────────────────────────────────
    for_each(&dir.join("districts.jsonl"), &mut r, |v, rep| {
        let name = str(v, "name");
        if v.get("postcode").and_then(Value::as_str).is_none() {
            rep.gap(format!("district {name}: no postcode"));
        }
        match v.get("region").and_then(|x| x.get("id")).and_then(Value::as_i64) {
            Some(id) if region_ids.contains(&id) => {}
            Some(id) => rep.bad(format!("district {name}: unknown region id {id}")),
            None => rep.bad(format!("district {name}: no region")),
        }
    });

    // ── wards: 5-digit postcode, parent district must exist ─────────────────
    let mut ward_pc: HashMap<i64, String> = HashMap::new();
    for_each(&dir.join("wards.jsonl"), &mut r, |v, rep| {
        let name = str(v, "name");
        let id = v.get("id").and_then(Value::as_i64).unwrap_or_default();
        match v.get("postcode").and_then(Value::as_str) {
            Some(pc) => {
                if pc.len() != 5 || !pc.chars().all(|c| c.is_ascii_digit()) {
                    rep.bad(format!("ward {name}: postcode {pc} is not 5 digits"));
                }
                ward_pc.insert(id, pc.to_string());
            }
            None => rep.gap(format!("ward {name} (id {id}): no postcode")),
        }
        match v.get("district").and_then(|x| x.get("id")).and_then(Value::as_i64) {
            Some(id) if district_ids.contains(&id) => {}
            Some(id) => rep.bad(format!("ward {name}: unknown district id {id}")),
            None => rep.bad(format!("ward {name}: no district")),
        }
    });

    // ── streets: parent ward must exist ─────────────────────────────────────
    let mut street_owner: HashMap<i64, i64> = HashMap::new();
    for_each(&dir.join("streets.jsonl"), &mut r, |v, rep| {
        let name = str(v, "name");
        let id = v.get("id").and_then(Value::as_i64).unwrap_or_default();
        match v.get("ward").and_then(|x| x.get("id")).and_then(Value::as_i64) {
            Some(w) if ward_ids.contains(&w) => {
                street_owner.insert(id, w);
            }
            Some(w) => rep.bad(format!("street {name}: unknown ward id {w}")),
            None => rep.bad(format!("street {name}: no ward")),
        }
    });

    // ── roads: parent street must exist ─────────────────────────────────────
    let mut road_owner: HashMap<i64, i64> = HashMap::new();
    for_each(&dir.join("roads.jsonl"), &mut r, |v, rep| {
        let name = str(v, "name");
        let id = v.get("id").and_then(Value::as_i64).unwrap_or_default();
        match v.get("street").and_then(|x| x.get("id")).and_then(Value::as_i64) {
            Some(s) if street_ids.contains(&s) => {
                road_owner.insert(id, s);
            }
            Some(s) => rep.bad(format!("road {name}: unknown street id {s}")),
            None => rep.bad(format!("road {name}: no street")),
        }
    });

    // ── addresses: road must exist, code must match the ward postcode ──────
    let addr_path = dir.join("addresses.jsonl");
    if addr_path.exists() {
        let mut n = 0u64;
        let mut with_code = 0u64;
        let mut code_matches_ward = 0u64;
        let mut mismatched_roads: HashSet<i64> = HashSet::new();
        for_each(&addr_path, &mut r, |v, rep| {
            n += 1;
            let rid = v
                .get("road")
                .and_then(|x| x.get("id"))
                .and_then(Value::as_i64)
                .unwrap_or_default();
            if !road_ids.contains(&rid) {
                if rep.integrity.len() < 200 {
                    rep.bad(format!("address {}: unknown road id {rid}", str(v, "id")));
                }
                return;
            }
            let Some(code) = v
                .get("address")
                .and_then(|a| a.get("code"))
                .and_then(Value::as_str)
            else {
                return;
            };
            with_code += 1;
            // road → street → ward → postcode
            let Some(wid) = road_owner.get(&rid).and_then(|s| street_owner.get(s)).copied()
            else {
                return;
            };
            let Some(pc) = ward_pc.get(&wid) else { return };
            if code.starts_with(pc.as_str()) {
                code_matches_ward += 1;
            } else if mismatched_roads.insert(rid) {
                rep.gap(format!(
                    "address code {code} does not start with ward postcode {pc} (ward {wid}, road {rid})"
                ));
            }
        });
        println!("addresses : {n}");
        println!("  with an address code                      : {with_code}");
        println!("  code starts with its ward's postcode      : {code_matches_ward}");
        println!(
            "  roads whose codes use an older ward prefix : {}",
            mismatched_roads.len()
        );
    } else {
        println!("addresses : (addresses.jsonl not found — skipping)");
    }

    // ── report ───────────────────────────────────────────────────────────────
    println!();
    if !r.gaps.is_empty() {
        println!("NAPA data gaps ({}):", r.gaps.len());
        for g in r.gaps.iter().take(20) {
            println!("  ~ {g}");
        }
        if r.gaps.len() > 20 {
            println!("  ~ … and {} more", r.gaps.len() - 20);
        }
        println!();
    }
    if r.integrity.is_empty() {
        println!("OK — dump integrity verified, no problems found");
    } else {
        println!("{} integrity problem(s):", r.integrity.len());
        for p in r.integrity.iter().take(50) {
            println!("  - {p}");
        }
        if r.integrity.len() > 50 {
            println!("  - … and {} more", r.integrity.len() - 50);
        }
        std::process::exit(1);
    }
}

// ── helpers ─────────────────────────────────────────────────────────────────

fn str(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or("?")
        .to_string()
}

fn for_each(path: &PathBuf, rep: &mut Report, mut f: impl FnMut(&Value, &mut Report)) {
    let Ok(file) = File::open(path) else { return };
    let reader = BufReader::new(file);
    for line in reader.lines() {
        let Ok(line) = line else {
            rep.bad(format!("{}: unreadable line", path.display()));
            continue;
        };
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(&line) {
            Ok(v) => f(&v, rep),
            Err(e) => rep.bad(format!("{}: bad json: {e}", path.display())),
        }
    }
}

fn ids(path: &PathBuf, rep: &mut Report) -> HashSet<i64> {
    let mut set = HashSet::new();
    for_each(path, rep, |v, _| {
        if let Some(id) = v.get("id").and_then(Value::as_i64) {
            set.insert(id);
        }
    });
    set
}

/// Keep `Path` in scope for the helper signatures above.
#[allow(dead_code)]
fn _unused(_p: &Path) {}
