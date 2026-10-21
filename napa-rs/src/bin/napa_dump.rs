//! napa-dump — crawl the **whole** Tanzanian address tree from NAPA and write
//! it out as JSONL (+ optional CSV).
//!
//! ```sh
//! cargo run --release --bin napa-dump -- --out data/napa
//! cargo run --release --bin napa-dump -- --out data/napa --levels region,district,ward,street,road,address
//! ```
//!
//! Output is **streamed** level by level, so the address level (~13 M records)
//! never has to fit in memory.
//!
//! Levels (cumulative):
//!
//! | level | source | count in TZ |
//! |---|---|---|
//! | `region`   | `GET /pub/regions`                     | 31 |
//! | `district` | `GET /pub/districts/{region}`          | 156 |
//! | `ward`     | `GET /pub/skip_councils/{district}`    | 4,081 |
//! | `street`   | `GET /pub/wards/{ward}`                | 18,628 |
//! | `road`     | `POST /pub/drill_locations`            | 441,522 |
//! | `address`  | `GET /pub/skip_addresses/{road}`       | ~13,000,000 |

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use napa_rs::model::{Address, NapaItem};
use napa_rs::{NapaClient, Result};
use serde::{Deserialize, Serialize};

// ── CLI ──────────────────────────────────────────────────────────────────────

struct Args {
    out: PathBuf,
    levels: Vec<Level>,
    workers: usize,
    delay: Duration,
    only_regions: Vec<String>,
    csv: bool,
    /// Level that has already been dumped — only its child is crawled.
    resume: Option<Level>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Level {
    Region,
    District,
    Ward,
    Street,
    Road,
    Address,
}

impl Level {
    fn parse(s: &str) -> Option<Level> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "region" | "regions" => Level::Region,
            "district" | "districts" => Level::District,
            "ward" | "wards" => Level::Ward,
            "street" | "streets" | "mtaa" => Level::Street,
            "road" | "roads" | "barabara" => Level::Road,
            "address" | "addresses" | "anwani" => Level::Address,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Level::Region => "region",
            Level::District => "district",
            Level::Ward => "ward",
            Level::Street => "street",
            Level::Road => "road",
            Level::Address => "address",
        }
    }

    /// The level that this one feeds.
    fn child(self) -> Option<Level> {
        Some(match self {
            Level::Region => Level::District,
            Level::District => Level::Ward,
            Level::Ward => Level::Street,
            Level::Street => Level::Road,
            Level::Road => Level::Address,
            Level::Address => return None,
        })
    }
}

fn usage() -> ! {
    eprintln!(
        "napa-dump — crawl the whole Tanzanian NAPA address tree

USAGE:
    napa-dump [OPTIONS]

OPTIONS:
    --out <DIR>        output directory (default: napa-dump)
    --levels <LIST>    comma separated: region,district,ward,street,road,address
                       (default: region,district,ward,street)
    --resume <LEVEL>   continue from an already dumped level, e.g. `--resume road`
                       reads <out>/roads.jsonl and only fetches the next level
    --workers <N>      parallel workers (default: 4)
    --delay <MS>       per-worker delay between requests (default: 200)
    --region <NAME>    restrict to a region (repeatable, case-insensitive); applied
                       at the region step, so it needs the region level in --levels
    --csv              also write a flat CSV per level
    -h, --help         show this help

ENV:
    NAPA_API_KEY       override the public frontend key
    NAPA_SESSION       browser cookie (only needed for the editor API)
"
    );
    std::process::exit(2);
}

fn parse_args() -> Args {
    let mut out = PathBuf::from("napa-dump");
    let mut levels = vec![Level::Region, Level::District, Level::Ward, Level::Street];
    let mut workers = 4usize;
    let mut delay = 200u64;
    let mut only_regions: Vec<String> = Vec::new();
    let mut csv = false;
    let mut resume: Option<Level> = None;

    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => out = PathBuf::from(it.next().unwrap_or_else(|| usage())),
            "--levels" => {
                let raw = it.next().unwrap_or_else(|| usage());
                levels = raw.split(',').filter_map(Level::parse).collect();
                if levels.is_empty() {
                    usage()
                }
                levels.sort();
                levels.dedup();
            }
            "--resume" => {
                let raw = it.next().unwrap_or_else(|| usage());
                resume = Some(Level::parse(&raw).unwrap_or_else(|| usage()));
            }
            "--workers" => workers = it.next().unwrap_or_else(|| usage()).parse().unwrap_or(4),
            "--delay" => delay = it.next().unwrap_or_else(|| usage()).parse().unwrap_or(200),
            "--region" => only_regions.push(it.next().unwrap_or_else(|| usage())),
            "--csv" => csv = true,
            "-h" | "--help" => usage(),
            _ => usage(),
        }
    }

    Args {
        out,
        levels,
        workers: workers.max(1),
        delay: Duration::from_millis(delay),
        only_regions,
        csv,
        resume,
    }
}

// ── output records ──────────────────────────────────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Node {
    id: i64,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    postcode: Option<String>,
}

impl Node {
    fn of(item: &NapaItem) -> Node {
        Node {
            id: item.id,
            name: item.name.clone(),
            postcode: item.postcode_str(),
        }
    }

    /// Read a node out of a raw `parent` object of the API.
    fn from_value(v: &serde_json::Value) -> Option<Node> {
        let id = v.get("id").and_then(|x| x.as_i64())?;
        let name = v.get("name").and_then(|x| x.as_str())?.to_string();
        Some(Node {
            id,
            name,
            postcode: v
                .get("postcode")
                .and_then(|x| x.as_str())
                .map(str::to_string),
        })
    }
}

/// The ancestry of a node — carried down the crawl.
#[derive(Clone, Debug)]
struct Ctx {
    region: Node,
    district: Option<Node>,
    council: Option<Node>,
    ward: Option<Node>,
    street: Option<Node>,
    road: Option<Node>,
}

impl Ctx {
    /// Rebuild the ancestry from a previously dumped record.
    fn from_record(r: &Record) -> Option<Ctx> {
        Some(Ctx {
            region: r.region.clone()?,
            district: r.district.clone(),
            council: r.council.clone(),
            ward: r.ward.clone(),
            street: r.street.clone(),
            road: r.road.clone(),
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct AddressRec {
    id: i64,
    number: Option<String>,
    code: Option<String>,
    trimmed_code: Option<String>,
    name: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    postcode: Option<String>,
}

impl From<&Address> for AddressRec {
    fn from(a: &Address) -> Self {
        AddressRec {
            id: a.id,
            number: a.number.clone(),
            code: a.code.clone(),
            trimmed_code: a.trimmed_code.clone(),
            name: a.name.clone(),
            latitude: a.latitude,
            longitude: a.longitude,
            postcode: a.postcode_str(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Record {
    level: String,
    id: i64,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    postcode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    region: Option<Node>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    district: Option<Node>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    council: Option<Node>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ward: Option<Node>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    street: Option<Node>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    road: Option<Node>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    address: Option<AddressRec>,
}

impl Record {
    fn new(level: Level, id: i64, name: String, postcode: Option<String>) -> Record {
        Record {
            level: level.name().to_string(),
            id,
            name,
            postcode,
            region: None,
            district: None,
            council: None,
            ward: None,
            street: None,
            road: None,
            address: None,
        }
    }

    fn with_ctx(mut self, ctx: &Ctx) -> Record {
        self.region = Some(ctx.region.clone());
        self.district = ctx.district.clone();
        self.council = ctx.council.clone();
        self.ward = ctx.ward.clone();
        self.street = ctx.street.clone();
        self.road = ctx.road.clone();
        self
    }
}

// ── streaming sinks ─────────────────────────────────────────────────────────

struct Sink {
    w: Mutex<Box<dyn Write + Send>>,
    count: AtomicUsize,
}

impl Sink {
    fn create(path: &Path, header: Option<&str>) -> Result<Arc<Sink>> {
        let f = File::create(path)?;
        let mut w = BufWriter::with_capacity(1 << 20, f);
        if let Some(h) = header {
            w.write_all(h.as_bytes())?;
            w.write_all(b"\n")?;
        }
        Ok(Arc::new(Sink {
            w: Mutex::new(Box::new(w)),
            count: AtomicUsize::new(0),
        }))
    }

    fn line(&self, s: &str) -> Result<()> {
        let mut w = self.w.lock().unwrap();
        w.write_all(s.as_bytes())?;
        w.write_all(b"\n")?;
        self.count.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn json(&self, r: &Record) -> Result<()> {
        self.line(&serde_json::to_string(r)?)
    }

    fn csv(&self, r: &Record) -> Result<()> {
        self.line(&csv_row(r))
    }

    fn finish(&self) {
        let mut w = self.w.lock().unwrap();
        let _ = w.flush();
    }
}

const CSV_HEADER: &str = "level,id,name,postcode,region_id,region,region_postcode,district_id,district,district_postcode,council_id,council,ward_id,ward,ward_postcode,street_id,street,road_id,road,address_id,address_no,address_code,trimed_code,latitude,longitude";

fn csv_row(r: &Record) -> String {
    let a = r.address.as_ref();
    let cols: Vec<String> = vec![
        r.level.clone(),
        r.id.to_string(),
        csv_cell(&r.name),
        r.postcode.clone().unwrap_or_default(),
        opt_id(&r.region),
        csv_cell(&r.region.as_ref().map(|n| n.name.clone()).unwrap_or_default()),
        r.region
            .as_ref()
            .and_then(|n| n.postcode.clone())
            .unwrap_or_default(),
        opt_id(&r.district),
        csv_cell(&r.district.as_ref().map(|n| n.name.clone()).unwrap_or_default()),
        r.district
            .as_ref()
            .and_then(|n| n.postcode.clone())
            .unwrap_or_default(),
        opt_id(&r.council),
        csv_cell(&r.council.as_ref().map(|n| n.name.clone()).unwrap_or_default()),
        opt_id(&r.ward),
        csv_cell(&r.ward.as_ref().map(|n| n.name.clone()).unwrap_or_default()),
        r.ward
            .as_ref()
            .and_then(|n| n.postcode.clone())
            .unwrap_or_default(),
        opt_id(&r.street),
        csv_cell(&r.street.as_ref().map(|n| n.name.clone()).unwrap_or_default()),
        opt_id(&r.road),
        csv_cell(&r.road.as_ref().map(|n| n.name.clone()).unwrap_or_default()),
        a.map(|x| x.id.to_string()).unwrap_or_default(),
        csv_cell(&a.and_then(|x| x.number.clone()).unwrap_or_default()),
        csv_cell(&a.and_then(|x| x.code.clone()).unwrap_or_default()),
        csv_cell(&a.and_then(|x| x.trimmed_code.clone()).unwrap_or_default()),
        a.and_then(|x| x.latitude)
            .map(|v| v.to_string())
            .unwrap_or_default(),
        a.and_then(|x| x.longitude)
            .map(|v| v.to_string())
            .unwrap_or_default(),
    ];
    cols.join(",")
}

fn opt_id(n: &Option<Node>) -> String {
    n.as_ref().map(|x| x.id.to_string()).unwrap_or_default()
}

fn csv_cell(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

// ── main ─────────────────────────────────────────────────────────────────────

fn main() {
    let args = parse_args();
    if let Err(e) = run(&args) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run(args: &Args) -> Result<()> {
    fs::create_dir_all(&args.out)?;

    let clients: Vec<NapaClient> = (0..args.workers)
        .map(|_| {
            let mut c = NapaClient::new();
            c.set_min_interval(args.delay);
            c
        })
        .collect();

    let started = Instant::now();
    let errors: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let mut counts: Vec<(Level, usize)> = Vec::new();

    // Which levels to crawl. With `--resume <LEVEL>` that level has already
    // been dumped, so only its child is crawled, reading the parent's file.
    let steps: Vec<Level> = match args.resume {
        Some(r) => r.child().into_iter().collect(),
        None => args.levels.clone(),
    };
    // The level whose dump file is available as input for the next step.
    let mut current: Option<Level> = args.resume;
    // Per-level timer for the progress output.
    #[allow(unused_assignments)]
    let mut level_started = Instant::now();

    // ── regions ──────────────────────────────────────────────────────────────
    if steps.contains(&Level::Region) {
        eprintln!("[regions] fetching …");
        level_started = Instant::now();
        let jsonl = Sink::create(&args.out.join("regions.jsonl"), None)?;
        let csv = if args.csv {
            Some(Sink::create(&args.out.join("regions.csv"), Some(CSV_HEADER))?)
        } else {
            None
        };
        let regions = clients[0].regions()?;
        let mut kept = 0usize;
        for r in &regions {
            if !args.only_regions.is_empty() {
                let wanted: Vec<String> = args
                    .only_regions
                    .iter()
                    .map(|s| s.to_ascii_uppercase())
                    .collect();
                if !wanted.contains(&r.name.to_ascii_uppercase()) {
                    continue;
                }
            }
            let rec = Record::new(Level::Region, r.id, r.name.clone(), r.postcode_str());
            jsonl.json(&rec)?;
            if let Some(c) = &csv {
                c.csv(&rec)?;
            }
            kept += 1;
        }
        jsonl.finish();
        if let Some(c) = &csv {
            c.finish();
        }
        counts.push((Level::Region, kept));
        eprintln!("[regions] {kept} in {:.1}s", level_started.elapsed().as_secs_f64());
        current = Some(Level::Region);
    }

    // ── districts ────────────────────────────────────────────────────────────
    if steps.contains(&Level::District) {
        let regions = match current {
            Some(Level::Region) => read_level(&args.out.join("regions.jsonl"))?,
            _ => Vec::new(),
        };
        eprintln!("[districts] fetching …");
        level_started = Instant::now();
        let jsonl = Sink::create(&args.out.join("districts.jsonl"), None)?;
        let csv = if args.csv {
            Some(Sink::create(&args.out.join("districts.csv"), Some(CSV_HEADER))?)
        } else {
            None
        };
        let errors = &errors;
        let n: usize = parallel_map(&clients, &regions, |c, r| {
            // a region record *is* its own region node
            let region_node = Node {
                id: r.id,
                name: r.name.clone(),
                postcode: r.postcode.clone(),
            };
            match c.districts(r.id) {
                Ok(ds) => {
                    let mut count = 0;
                    for d in ds {
                        let council = d
                            .parent
                            .as_ref()
                            .and_then(|p| p.get("parent"))
                            .and_then(Node::from_value);
                        let ctx = Ctx {
                            region: region_node.clone(),
                            district: Some(Node::of(&d)),
                            council,
                            ward: None,
                            street: None,
                            road: None,
                        };
                        let rec = Record::new(
                            Level::District,
                            d.id,
                            d.name.clone(),
                            d.postcode_str(),
                        )
                        .with_ctx(&ctx);
                        jsonl.json(&rec)?;
                        if let Some(c) = &csv {
                            c.csv(&rec)?;
                        }
                        count += 1;
                    }
                    Ok(count)
                }
                Err(e) => {
                    errors
                        .lock()
                        .unwrap()
                        .push(format!("districts of region {} ({}): {e}", r.name, r.id));
                    Ok(0)
                }
            }
        })?
        .into_iter()
        .sum();
        jsonl.finish();
        if let Some(c) = &csv {
            c.finish();
        }
        counts.push((Level::District, n));
        eprintln!("[districts] {n} in {:.1}s", level_started.elapsed().as_secs_f64());
        current = Some(Level::District);
    }

    // ── wards ────────────────────────────────────────────────────────────────
    if steps.contains(&Level::Ward) {
        let districts = match current {
            Some(Level::District) => read_level(&args.out.join("districts.jsonl"))?,
            _ => Vec::new(),
        };
        eprintln!("[wards] fetching …");
        level_started = Instant::now();
        let jsonl = Sink::create(&args.out.join("wards.jsonl"), None)?;
        let csv = if args.csv {
            Some(Sink::create(&args.out.join("wards.csv"), Some(CSV_HEADER))?)
        } else {
            None
        };
        let errors = &errors;
        let n: usize = parallel_map(&clients, &districts, |c, r| {
            let ctx = match Ctx::from_record(r) {
                Some(c) => c,
                None => return Ok(0),
            };
            let district_id = ctx.district.as_ref().map(|n| n.id).unwrap_or_default();
            match c.wards(district_id) {
                Ok(ws) => {
                    let mut count = 0;
                    for w in ws {
                        let council = w
                            .parent
                            .as_ref()
                            .and_then(Node::from_value)
                            .or_else(|| ctx.council.clone());
                        let wctx = Ctx {
                            region: ctx.region.clone(),
                            district: ctx.district.clone(),
                            council,
                            ward: Some(Node::of(&w)),
                            street: None,
                            road: None,
                        };
                        let rec =
                            Record::new(Level::Ward, w.id, w.name.clone(), w.postcode_str())
                                .with_ctx(&wctx);
                        jsonl.json(&rec)?;
                        if let Some(c) = &csv {
                            c.csv(&rec)?;
                        }
                        count += 1;
                    }
                    Ok(count)
                }
                Err(e) => {
                    errors.lock().unwrap().push(format!(
                        "wards of district {} ({}): {e}",
                        ctx.district.as_ref().map(|n| n.name.clone()).unwrap_or_default(),
                        district_id
                    ));
                    Ok(0)
                }
            }
        })?
        .into_iter()
        .sum();
        jsonl.finish();
        if let Some(c) = &csv {
            c.finish();
        }
        counts.push((Level::Ward, n));
        eprintln!("[wards] {n} in {:.1}s", level_started.elapsed().as_secs_f64());
        current = Some(Level::Ward);
    }

    // ── streets (mtaa) ───────────────────────────────────────────────────────
    if steps.contains(&Level::Street) {
        let wards = match current {
            Some(Level::Ward) => read_level(&args.out.join("wards.jsonl"))?,
            _ => Vec::new(),
        };
        eprintln!("[streets] fetching …");
        level_started = Instant::now();
        let jsonl = Sink::create(&args.out.join("streets.jsonl"), None)?;
        let csv = if args.csv {
            Some(Sink::create(&args.out.join("streets.csv"), Some(CSV_HEADER))?)
        } else {
            None
        };
        let errors = &errors;
        let n: usize = parallel_map(&clients, &wards, |c, r| {
            let ctx = match Ctx::from_record(r) {
                Some(c) => c,
                None => return Ok(0),
            };
            let ward_id = ctx.ward.as_ref().map(|n| n.id).unwrap_or_default();
            match c.streets(ward_id) {
                Ok(ss) => {
                    let mut count = 0;
                    for s in ss {
                        let sctx = Ctx {
                            region: ctx.region.clone(),
                            district: ctx.district.clone(),
                            council: ctx.council.clone(),
                            ward: ctx.ward.clone(),
                            street: Some(Node::of(&s)),
                            road: None,
                        };
                        let rec =
                            Record::new(Level::Street, s.id, s.name.clone(), s.postcode_str())
                                .with_ctx(&sctx);
                        jsonl.json(&rec)?;
                        if let Some(c) = &csv {
                            c.csv(&rec)?;
                        }
                        count += 1;
                    }
                    Ok(count)
                }
                Err(e) => {
                    errors.lock().unwrap().push(format!(
                        "mtaa of ward {} ({}): {e}",
                        ctx.ward.as_ref().map(|n| n.name.clone()).unwrap_or_default(),
                        ward_id
                    ));
                    Ok(0)
                }
            }
        })?
        .into_iter()
        .sum();
        jsonl.finish();
        if let Some(c) = &csv {
            c.finish();
        }
        counts.push((Level::Street, n));
        eprintln!("[streets] {n} in {:.1}s", level_started.elapsed().as_secs_f64());
        current = Some(Level::Street);
    }

    // ── roads (barabara) ─────────────────────────────────────────────────────
    if steps.contains(&Level::Road) {
        let streets = match current {
            Some(Level::Street) => read_level(&args.out.join("streets.jsonl"))?,
            _ => Vec::new(),
        };
        eprintln!("[roads] fetching …");
        level_started = Instant::now();
        let jsonl = Sink::create(&args.out.join("roads.jsonl"), None)?;
        let csv = if args.csv {
            Some(Sink::create(&args.out.join("roads.csv"), Some(CSV_HEADER))?)
        } else {
            None
        };
        let errors = &errors;
        let n: usize = parallel_map(&clients, &streets, |c, r| {
            let ctx = match Ctx::from_record(r) {
                Some(c) => c,
                None => return Ok(0),
            };
            let street_id = ctx.street.as_ref().map(|n| n.id).unwrap_or_default();
            match c.roads(street_id) {
                Ok(rs) => {
                    let mut count = 0;
                    for road in rs {
                        let rctx = Ctx {
                            region: ctx.region.clone(),
                            district: ctx.district.clone(),
                            council: ctx.council.clone(),
                            ward: ctx.ward.clone(),
                            street: ctx.street.clone(),
                            road: Some(Node {
                                id: road.id,
                                name: road.name.clone(),
                                postcode: None,
                            }),
                        };
                        let rec = Record::new(Level::Road, road.id, road.name.clone(), None)
                            .with_ctx(&rctx);
                        jsonl.json(&rec)?;
                        if let Some(c) = &csv {
                            c.csv(&rec)?;
                        }
                        count += 1;
                    }
                    Ok(count)
                }
                Err(e) => {
                    errors.lock().unwrap().push(format!(
                        "roads of mtaa {} ({}): {e}",
                        ctx.street.as_ref().map(|n| n.name.clone()).unwrap_or_default(),
                        street_id
                    ));
                    Ok(0)
                }
            }
        })?
        .into_iter()
        .sum();
        jsonl.finish();
        if let Some(c) = &csv {
            c.finish();
        }
        counts.push((Level::Road, n));
        eprintln!("[roads] {n} in {:.1}s", level_started.elapsed().as_secs_f64());
        current = Some(Level::Road);
    }

    // ── addresses (anwani) ───────────────────────────────────────────────────
    if steps.contains(&Level::Address) {
        let roads = match current {
            Some(Level::Road) => read_level(&args.out.join("roads.jsonl"))?,
            _ => Vec::new(),
        };
        eprintln!(
            "[addresses] fetching … ({} roads, this takes a while)",
            roads.len()
        );
        level_started = Instant::now();
        let jsonl = Sink::create(&args.out.join("addresses.jsonl"), None)?;
        let csv = if args.csv {
            Some(Sink::create(&args.out.join("addresses.csv"), Some(CSV_HEADER))?)
        } else {
            None
        };
        let errors = &errors;
        let n: usize = parallel_map(&clients, &roads, |c, r| {
            let ctx = match Ctx::from_record(r) {
                Some(c) => c,
                None => return Ok(0),
            };
            let road_id = ctx.road.as_ref().map(|n| n.id).unwrap_or_default();
            match c.addresses(road_id) {
                Ok(as_) => {
                    let mut count = 0;
                    for a in as_ {
                        let mut rec = Record::new(
                            Level::Address,
                            a.id,
                            a.number.clone().unwrap_or_default(),
                            a.postcode_str(),
                        )
                        .with_ctx(&ctx);
                        rec.address = Some(AddressRec::from(&a));
                        jsonl.json(&rec)?;
                        if let Some(c) = &csv {
                            c.csv(&rec)?;
                        }
                        count += 1;
                    }
                    Ok(count)
                }
                Err(e) => {
                    errors.lock().unwrap().push(format!(
                        "addresses of road {} ({}): {e}",
                        ctx.road.as_ref().map(|n| n.name.clone()).unwrap_or_default(),
                        road_id
                    ));
                    Ok(0)
                }
            }
        })?
        .into_iter()
        .sum();
        jsonl.finish();
        if let Some(c) = &csv {
            c.finish();
        }
        counts.push((Level::Address, n));
        eprintln!("[addresses] {n} in {:.1}s", level_started.elapsed().as_secs_f64());
    }

    // ── summary ──────────────────────────────────────────────────────────────
    let summary_path = args.out.join("summary.txt");
    let mut s = String::new();
    s.push_str("NAPA Tanzania crawl summary\n");
    s.push_str(&format!("finished in {:.1}s\n", started.elapsed().as_secs_f64()));
    for (level, n) in &counts {
        s.push_str(&format!("{:<10} {}\n", level.name(), n));
    }
    let errs = errors.lock().unwrap();
    if !errs.is_empty() {
        s.push_str(&format!("\nerrors: {}\n", errs.len()));
        let err_path = args.out.join("errors.txt");
        fs::write(&err_path, errs.join("\n"))?;
        eprintln!("wrote {} ({} errors)", err_path.display(), errs.len());
    }
    fs::write(&summary_path, &s)?;
    eprintln!("{s}");
    Ok(())
}

// ── helpers ─────────────────────────────────────────────────────────────────

/// Read a previously dumped level back into memory (used to chain levels and
/// by `--resume`).
fn read_level(path: &Path) -> Result<Vec<Record>> {
    let text = fs::read_to_string(path)?;
    let mut out = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        match serde_json::from_str::<Record>(line) {
            Ok(r) => out.push(r),
            Err(e) => eprintln!("warning: bad line in {}: {e}", path.display()),
        }
    }
    Ok(out)
}

/// Run `f` over `items`, split across the worker clients. Each chunk is
/// handled by one client, so every worker has its own rate limiter.
fn parallel_map<T, R, F>(clients: &[NapaClient], items: &[T], f: F) -> Result<Vec<R>>
where
    T: Sync,
    R: Send,
    F: Fn(&NapaClient, &T) -> Result<R> + Send + Sync,
{
    let n = items.len();
    if n == 0 {
        return Ok(Vec::new());
    }
    let workers = clients.len().max(1).min(n);
    let chunk = n.div_ceil(workers);
    let f = &f;
    let mut parts: Vec<Result<Vec<R>>> = Vec::with_capacity(workers);
    std::thread::scope(|s| {
        let handles: Vec<_> = items
            .chunks(chunk)
            .zip(clients.iter())
            .map(|(part, client)| {
                let f = &f;
                s.spawn(move || {
                    let mut local = Vec::with_capacity(part.len());
                    for x in part {
                        local.push(f(client, x)?);
                    }
                    Ok::<Vec<R>, napa_rs::Error>(local)
                })
            })
            .collect();
        for h in handles {
            match h.join() {
                Ok(part) => parts.push(part),
                Err(e) => std::panic::resume_unwind(e),
            }
        }
    });
    let mut out = Vec::with_capacity(n);
    for p in parts {
        out.extend(p?);
    }
    Ok(out)
}
