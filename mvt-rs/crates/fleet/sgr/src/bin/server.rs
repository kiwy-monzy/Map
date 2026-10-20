//! SGR Coach API server.
//!
//! Serves the schedules + coach seat layouts over HTTP, plus a nice single-page
//! HTML viewer at `/`. Data comes from the bundled sample train; swap in a live
//! TRC response by replacing `assets/train_sample.json`.
//!
//! Run: `cargo run` then open http://127.0.0.1:8080

use std::collections::HashMap;
use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
    Json, Router,
};
use sgr_coach::{
    api::SearchTripRequest, layout::CoachLayout, load_sample_train, name_seats, render_coach_svg,
    sample_schedules, sample_stations, Envelope, SgrClient, Train,
};
use tower_http::cors::CorsLayer;

struct AppState {
    train: Train,
    /// Real TRC API client (bearer from $SGR_BEARER, only needed for stations).
    client: Option<SgrClient>,
}

#[tokio::main]
async fn main() {
    let train = load_sample_train().expect("bundled sample train must parse");
    let client = SgrClient::new(std::env::var("SGR_BEARER").ok()).ok();
    let state = Arc::new(AppState { train, client });

    let app = Router::new()
        .route("/", get(index))
        .route("/api/health", get(|| async { Json(serde_json::json!({ "ok": true })) }))
        .route("/api/stations", get(stations))
        .route("/api/search", get(search))
        .route("/api/schedules", get(schedules))
        .route("/api/train", get(train_summary))
        .route("/api/coaches/:id/layout", get(coach_layout))
        .route("/api/coaches/:id/svg", get(coach_svg))
        .route("/api/coaches/:id/ascii", get(coach_ascii))
        // ── Live TRC API ────────────────────────────────────────────────────
        .route("/api/live/stations", get(live_stations))
        .route("/api/live/train/:trip_id", get(live_train))
        .route("/api/live/train/:trip_id/coaches/:coach_id/svg", get(live_coach_svg))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = "127.0.0.1:8080";
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind");
    println!("SGR Coach API → http://{addr}");
    axum::serve(listener, app).await.expect("serve");
}

/// Stations the API supports — live from `GetTripAssignedStations`, falling back
/// to the bundled Dar–Dodoma list when the upstream is unreachable.
async fn stations(State(st): State<Arc<AppState>>) -> impl IntoResponse {
    if let Some(client) = &st.client {
        if let Ok(live) = client.stations().await {
            if !live.is_empty() {
                return Json(Envelope::ok(live));
            }
        }
    }
    Json(Envelope::ok(sample_stations()))
}

/// `GET /api/search?from=&to=&date=YYYY-MM-DD&passengers=&fromName=&toName=`
/// — real `SearchTrip` for any station pair on any day; each trip carries its
/// coaches (with empty-seat counts) so the UI can list them.
async fn search(
    State(st): State<Arc<AppState>>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let client = match client_or_err(&st) {
        Ok(c) => c,
        Err(r) => return r,
    };
    let from: i64 = q.get("from").and_then(|v| v.parse().ok()).unwrap_or(1);
    let to: i64 = q.get("to").and_then(|v| v.parse().ok()).unwrap_or(12);
    let passengers: i64 = q.get("passengers").and_then(|v| v.parse().ok()).unwrap_or(1);
    let date = q.get("date").cloned().unwrap_or_default();
    let date_iso = if date.is_empty() {
        String::new()
    } else {
        format!("{date}T00:00:00.000Z")
    };
    let from_name = q.get("fromName").cloned().unwrap_or_default();
    let to_name = q.get("toName").cloned().unwrap_or_default();
    let req = SearchTripRequest::oneway(from, from_name, to, to_name, date_iso, passengers);
    match client.search_trips(&req).await {
        Ok(trips) => Json(Envelope::ok(trips)).into_response(),
        Err(e) => upstream_err(e),
    }
}

async fn schedules(State(st): State<Arc<AppState>>) -> impl IntoResponse {
    let t = &st.train;
    Json(Envelope::ok(sample_schedules(t.id, t.no, &t.name)))
}

/// Train + per-coach summary (no full seat lists — light for the list view).
async fn train_summary(State(st): State<Arc<AppState>>) -> impl IntoResponse {
    let coaches: Vec<_> = st
        .train
        .coaches_in_order()
        .iter()
        .map(|c| {
            serde_json::json!({
                "id": c.id,
                "name": c.name,
                "class": c.railway_car_type,
                "orderNo": c.order_no,
                "capacity": c.capacity,
                "available": c.available_count(),
                "rowCount": c.row_count,
                "columnCount": c.column_count,
            })
        })
        .collect();
    Json(Envelope::ok(serde_json::json!({
        "id": st.train.id,
        "no": st.train.no,
        "name": st.train.name,
        "trainType": st.train.train_type,
        "coaches": coaches,
    })))
}

fn layout_for(st: &AppState, id: i64) -> Option<CoachLayout> {
    st.train.coach(id).map(CoachLayout::from_car)
}

async fn coach_layout(State(st): State<Arc<AppState>>, Path(id): Path<i64>) -> Response {
    match layout_for(&st, id) {
        Some(layout) => Json(Envelope::ok(layout)).into_response(),
        None => not_found(id),
    }
}

/// Seat layout rendered exactly like the JS sample (rotated seats, numbering,
/// legend, embedded PNGs).
async fn coach_svg(State(st): State<Arc<AppState>>, Path(id): Path<i64>) -> Response {
    match st.train.coach(id) {
        Some(car) => {
            let mut car = car.clone();
            name_seats(&mut car);
            ([(header::CONTENT_TYPE, "image/svg+xml")], render_coach_svg(&car)).into_response()
        }
        None => not_found(id),
    }
}

// ── Live TRC API handlers ───────────────────────────────────────────────────

fn client_or_err(st: &AppState) -> Result<&SgrClient, Response> {
    st.client.as_ref().ok_or_else(|| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({ "ok": false, "message": "TRC client unavailable" })),
        )
            .into_response()
    })
}

fn upstream_err(e: reqwest::Error) -> Response {
    (
        StatusCode::BAD_GATEWAY,
        Json(serde_json::json!({ "ok": false, "message": e.to_string() })),
    )
        .into_response()
}

async fn live_stations(State(st): State<Arc<AppState>>) -> Response {
    let client = match client_or_err(&st) {
        Ok(c) => c,
        Err(r) => return r,
    };
    match client.stations().await {
        Ok(stations) => Json(Envelope::ok(stations)).into_response(),
        Err(e) => upstream_err(e),
    }
}

/// `GET /api/live/train/:trip_id?from=<id>&to=<id>` — fetch a real train +
/// coaches from `Public/TrainSetBy`.
async fn live_train(
    State(st): State<Arc<AppState>>,
    Path(trip_id): Path<i64>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let client = match client_or_err(&st) {
        Ok(c) => c,
        Err(r) => return r,
    };
    let from = q.get("from").and_then(|v| v.parse().ok()).unwrap_or(1);
    let to = q.get("to").and_then(|v| v.parse().ok()).unwrap_or(12);
    match client.train_set_by(from, to, trip_id).await {
        Ok(train) => Json(Envelope::ok(train)).into_response(),
        Err(e) => upstream_err(e),
    }
}

/// Live coach seat layout SVG, rendered with the same JS-faithful renderer.
async fn live_coach_svg(
    State(st): State<Arc<AppState>>,
    Path((trip_id, coach_id)): Path<(i64, i64)>,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let client = match client_or_err(&st) {
        Ok(c) => c,
        Err(r) => return r,
    };
    let from = q.get("from").and_then(|v| v.parse().ok()).unwrap_or(1);
    let to = q.get("to").and_then(|v| v.parse().ok()).unwrap_or(12);
    match client.train_set_by(from, to, trip_id).await {
        Ok(train) => match train.coach(coach_id) {
            Some(car) => {
                let mut car = car.clone();
                name_seats(&mut car);
                ([(header::CONTENT_TYPE, "image/svg+xml")], render_coach_svg(&car)).into_response()
            }
            None => not_found(coach_id),
        },
        Err(e) => upstream_err(e),
    }
}

async fn coach_ascii(State(st): State<Arc<AppState>>, Path(id): Path<i64>) -> Response {
    match layout_for(&st, id) {
        Some(layout) => (
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            layout.render_ascii(),
        )
            .into_response(),
        None => not_found(id),
    }
}

fn not_found(id: i64) -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(serde_json::json!({ "ok": false, "message": format!("coach {id} not found") })),
    )
        .into_response()
}

async fn index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

const INDEX_HTML: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width, initial-scale=1"/>
<title>SGR Tickets</title>
<style>
  * { box-sizing: border-box; }
  body { margin:0; font-family: Arial, system-ui, sans-serif; background:#eceff1; color:#2b2b2b; }
  .topbar { background:#fff; border-top:3px solid #e8821e; box-shadow:0 1px 3px rgba(0,0,0,.08);
    display:flex; align-items:center; padding:12px 26px; gap:26px; }
  .logo { font-weight:800; font-size:22px; letter-spacing:1px; }
  .logo .t{color:#3a2a22}.logo .e{color:#e8821e}.logo .c{color:#3a2a22}
  .nav { display:flex; gap:22px; margin-left:30px; font-size:14px; color:#444; }
  .nav a { color:#444; text-decoration:none; }
  .nav a.active { color:#e8821e; font-weight:700; }
  .topbar .right { margin-left:auto; display:flex; align-items:center; gap:16px; color:#444; font-size:14px; }
  .avatar { width:30px;height:30px;border-radius:50%;border:1px solid #ccc;display:flex;align-items:center;justify-content:center; }
  .wrap { max-width:820px; margin:46px auto; padding:0 16px; }
  .card { background:#fff; border-radius:10px; box-shadow:0 6px 24px rgba(0,0,0,.08); padding:34px 40px; }
  .seg { display:flex; align-items:center; justify-content:space-between; }
  .radio { display:inline-flex; align-items:center; gap:7px; cursor:pointer; font-size:14px; }
  .dot { width:15px;height:15px;border-radius:50%;border:2px solid #e8821e; display:inline-block; position:relative; }
  .radio.on .dot::after { content:""; position:absolute; inset:3px; border-radius:50%; background:#e8821e; }
  hr { border:none; border-top:1px solid #ececec; margin:20px 0; }
  .grid2 { display:grid; grid-template-columns:1fr 1fr; gap:26px; }
  label.fld { display:block; font-size:14px; color:#333; margin-bottom:7px; }
  .input { width:100%; height:46px; border:1px solid #d9dde1; border-radius:6px; padding:0 12px;
    font-size:14px; background:#fff; color:#333; }
  .input:disabled { background:#f3f4f6; color:#9aa0a6; }
  .row-bottom { display:flex; align-items:center; justify-content:space-between; margin-top:26px; }
  .pax { display:flex; align-items:center; gap:14px; font-size:14px; }
  .step { width:30px;height:30px;border-radius:50%;border:1px solid #c7ccd1;background:#fff;cursor:pointer;
    font-size:16px;color:#555;display:inline-flex;align-items:center;justify-content:center; }
  .btn { background:#e8821e; color:#fff; border:none; border-radius:6px; padding:13px 34px; font-size:15px;
    font-weight:600; cursor:pointer; }
  .btn:disabled { opacity:.6; cursor:default; }
  /* results */
  .results { max-width:860px; margin:24px auto; padding:0 16px; }
  .route { background:#fff; border-radius:8px 8px 0 0; padding:18px 26px; display:flex; align-items:center;
    justify-content:space-between; font-weight:700; font-size:17px; box-shadow:0 1px 2px rgba(0,0,0,.06); }
  .route .ic { color:#555; font-size:20px; }
  .daystrip { background:#fff; display:flex; align-items:center; justify-content:center; gap:34px;
    padding:14px; border-top:1px solid #f0f0f0; box-shadow:0 1px 2px rgba(0,0,0,.06); }
  .daystrip .arrow { color:#e8821e; cursor:pointer; font-size:22px; user-select:none; }
  .day { cursor:pointer; color:#555; font-size:15px; padding-bottom:3px; }
  .day.sel { color:#e8821e; border-bottom:2px solid #e8821e; font-weight:700; }
  .trip { background:#fff; display:grid; grid-template-columns: 1fr 1fr 1fr; align-items:center;
    margin-top:12px; border-radius:6px; box-shadow:0 1px 3px rgba(0,0,0,.07); overflow:hidden; }
  .trip > div { padding:18px 20px; }
  .trip .mid { border-left:1px solid #f0f0f0; border-right:1px solid #f0f0f0; text-align:center;
    color:#c0641a; font-weight:600; }
  .trip.full { background:#f3f4f6; color:#9aa0a6; }
  .trip.full .mid { color:#9aa0a6; }
  .times { display:flex; align-items:center; gap:10px; }
  .times .t { font-size:24px; font-weight:700; }
  .times .arr { color:#888; }
  .times .st { font-size:11px; color:#888; }
  .right-cell { display:flex; align-items:center; gap:10px; justify-content:flex-end; }
  .noseat { color:#e23b3b; font-weight:700; text-align:right; }
  .coachsel { height:40px; border:1px solid #d9dde1; border-radius:6px; padding:0 8px; font-size:13px; background:#fff; }
  .cnt { display:flex; align-items:center; gap:4px; font-size:13px; color:#555; }
  .pager { display:flex; justify-content:space-between; margin:18px 0 40px; }
  .pager button { background:#f1f2f4; border:1px solid #dcdfe3; border-radius:6px; padding:9px 16px; cursor:pointer; }
  .hidden { display:none; }
  .muted { color:#888; font-size:14px; }
  /* seat-map modal */
  .modal { position:fixed; inset:0; background:rgba(0,0,0,.5); display:none; align-items:center; justify-content:center; z-index:50; }
  .modal.open { display:flex; }
  .sheet { background:#fff; border-radius:10px; max-height:90vh; overflow:auto; padding:18px; max-width:92vw; }
  .sheet .head { display:flex; justify-content:space-between; align-items:center; margin-bottom:8px; }
  .sheet .x { cursor:pointer; border:none; background:#eee; border-radius:6px; padding:6px 12px; }
  .sheet svg { max-width:100%; height:auto; }
</style>
</head>
<body>
<div class="topbar">
  <span class="logo"><span class="t">T</span><span class="e">E</span><span class="c">C</span></span>
  <nav class="nav"><a class="active" href="#">Home</a><a href="#">Tickets</a><a href="#">Reservations</a></nav>
  <div class="right"><span>🌐 English</span><span class="avatar">👤</span></div>
</div>

<!-- Search view -->
<div class="wrap" id="searchView">
  <div class="card">
    <div class="seg">
      <span class="radio on"><span class="dot"></span> Sales</span>
      <span style="display:flex; gap:26px;">
        <span class="radio on" id="oneWay"><span class="dot"></span> One Way</span>
        <span class="radio" id="roundTrip"><span class="dot"></span> Round Trip</span>
      </span>
    </div>
    <hr/>
    <div class="grid2">
      <div><label class="fld">From</label><select class="input" id="from"></select></div>
      <div><label class="fld">To</label><select class="input" id="to"></select></div>
    </div>
    <div class="grid2" style="margin-top:18px;">
      <div><label class="fld">Departure Date</label><input class="input" type="date" id="date"/></div>
      <div><label class="fld" id="retLbl" style="color:#9aa0a6">Return Date</label>
        <input class="input" type="date" id="retDate" disabled/></div>
    </div>
    <div class="row-bottom">
      <div class="pax">Passengers
        <button class="step" id="paxMinus">−</button><span id="paxN">1</span><button class="step" id="paxPlus">+</button>
      </div>
      <button class="btn" id="searchBtn">Search</button>
    </div>
  </div>
</div>

<!-- Results view -->
<div class="results hidden" id="resultsView">
  <div class="route">
    <span id="rFrom">From</span><span class="ic">🚄</span><span id="rTo">To</span>
  </div>
  <div class="daystrip">
    <span class="arrow" id="dayPrev">‹</span>
    <span class="day" id="day0"></span>
    <span class="day sel" id="day1"></span>
    <span class="day" id="day2"></span>
    <span class="arrow" id="dayNext">›</span>
  </div>
  <div id="trips"></div>
  <div class="pager">
    <button id="backBtn">« New search</button>
    <span id="status" class="muted"></span>
  </div>
</div>

<!-- Seat map modal -->
<div class="modal" id="modal">
  <div class="sheet">
    <div class="head"><strong id="seatTitle">Seat layout</strong><button class="x" id="closeModal">Close ✕</button></div>
    <div id="stage"><div class="muted">Loading…</div></div>
  </div>
</div>

<script>
const $ = id => document.getElementById(id);
async function j(u){ const r = await fetch(u); return r.json(); }
let stations = [], pax = 1, selDate = new Date(), roundTrip = false, lastTrips = [];

const iso = d => d.toISOString().slice(0,10);
const addDays = (d,n) => { const x=new Date(d); x.setDate(x.getDate()+n); return x; };
const fmtDay = d => d.toLocaleDateString('en-GB',{day:'numeric',month:'short'});
function opt(sel, list, selId){ sel.innerHTML = list.map(s =>
  `<option value="${s.id}" ${s.id===selId?'selected':''}>${s.title}</option>`).join(''); }
function nameOf(id){ const s = stations.find(s => s.id===id); return s ? s.title : ''; }

async function init(){
  selDate = addDays(new Date(),1);
  $('date').value = iso(selDate);
  stations = (await j('/api/stations')).data || [];
  opt($('from'), stations, stations[0]?.id);
  opt($('to'), stations, stations[stations.length-1]?.id);
  $('searchBtn').onclick = () => { selDate = new Date($('date').value); doSearch(); };
  $('backBtn').onclick = () => { $('resultsView').classList.add('hidden'); $('searchView').classList.remove('hidden'); };
  $('paxMinus').onclick = () => { pax=Math.max(1,pax-1); $('paxN').textContent=pax; };
  $('paxPlus').onclick = () => { pax=pax+1; $('paxN').textContent=pax; };
  $('oneWay').onclick = () => { roundTrip=false; sync(); };
  $('roundTrip').onclick = () => { roundTrip=true; sync(); };
  $('dayPrev').onclick = () => { selDate = addDays(selDate,-1); doSearch(); };
  $('dayNext').onclick = () => { selDate = addDays(selDate, 1); doSearch(); };
  $('closeModal').onclick = () => $('modal').classList.remove('open');
}
function sync(){
  $('oneWay').classList.toggle('on', !roundTrip);
  $('roundTrip').classList.toggle('on', roundTrip);
  $('retDate').disabled = !roundTrip;
  $('retLbl').style.color = roundTrip ? '#333' : '#9aa0a6';
}

async function doSearch(){
  const from = +$('from').value, to = +$('to').value;
  $('searchView').classList.add('hidden'); $('resultsView').classList.remove('hidden');
  $('rFrom').textContent = nameOf(from); $('rTo').textContent = nameOf(to);
  // Day strip: yesterday-of-sel, sel, tomorrow-of-sel.
  $('day0').textContent = fmtDay(addDays(selDate,-1));
  $('day1').textContent = fmtDay(selDate);
  $('day2').textContent = fmtDay(addDays(selDate,1));
  $('day0').onclick = () => { selDate = addDays(selDate,-1); doSearch(); };
  $('day2').onclick = () => { selDate = addDays(selDate, 1); doSearch(); };
  $('status').textContent = 'Searching…';
  $('trips').innerHTML = '';
  const qs = new URLSearchParams({ from, to, date: iso(selDate), passengers: pax,
    fromName: nameOf(from), toName: nameOf(to) });
  let res; try { res = await fetch('/api/search?' + qs); } catch(e){ res = null; }
  if (!res || !res.ok){ $('status').textContent=''; $('trips').innerHTML =
    '<div class="trip"><div class="muted" style="grid-column:1/4">The TRC API was unreachable.</div></div>'; return; }
  lastTrips = (await res.json()).data || [];
  $('status').textContent = lastTrips.length + ' trip(s)';
  renderTrips(from, to);
}

function renderTrips(from, to){
  if (!lastTrips.length){ $('trips').innerHTML =
    '<div class="trip"><div class="muted" style="grid-column:1/4">No trains for that day.</div></div>'; return; }
  $('trips').innerHTML = lastTrips.map((t,i) => {
    const cars = (t.railwayCars||[]).filter(c => c.emptySeats>0);
    const total = cars.reduce((a,c)=>a+(c.emptySeats||0),0);
    const left = `<div class="times"><span class="t">${(t.startTime||'').slice(0,5)}</span>
        <span class="arr">→</span><span class="t">${(t.endTime||'').slice(0,5)}</span></div>
        <div class="st">${$('rFrom').textContent} &nbsp;&nbsp;&nbsp; ${$('rTo').textContent}</div>`;
    const mid = `<div class="mid">${t.tripName||''}</div>`;
    let right;
    if (!total){ right = `<div class="right-cell"><span class="noseat">No Seats Available</span></div>`; }
    else {
      const opts = cars.map(c => `<option value="${c.id}">${c.orderNo||''}.Coach (${c.typeName||''}) — ${c.emptySeats} free</option>`).join('');
      right = `<div class="right-cell">
        <select class="coachsel" data-trip="${t.tripTimeTableTrainSetId}">${opts}</select>
        <span class="cnt" title="View seats" style="cursor:pointer">🪑 ${total}</span></div>`;
    }
    return `<div class="trip ${total?'':'full'}"><div>${left}</div>${mid}<div>${right}</div></div>`;
  }).join('');
  // A coach opens its seat map when picked from the dropdown, or via the seat
  // count next to it.
  document.querySelectorAll('.coachsel').forEach(sel => {
    sel.addEventListener('change', () => openSeat(sel, from, to));
    const cnt = sel.parentElement.querySelector('.cnt');
    if (cnt) cnt.addEventListener('click', () => openSeat(sel, from, to));
  });
}

async function openSeat(sel, from, to){
  const trip = sel.dataset.trip, coach = sel.value;
  $('modal').classList.add('open');
  $('seatTitle').textContent = sel.options[sel.selectedIndex].text;
  $('stage').innerHTML = '<div class="muted">Loading seat map…</div>';
  try {
    const r = await fetch(`/api/live/train/${trip}/coaches/${coach}/svg?from=${from}&to=${to}`);
    if (!r.ok) throw new Error();
    $('stage').innerHTML = await r.text();
  } catch(e){ $('stage').innerHTML = '<div class="muted">Could not load this coach\'s seat layout.</div>'; }
}
init();
</script>
</body>
</html>"##;
