//! `faras` — command line client for the Faras API.
//!
//! ```text
//! faras <command> [options]
//!
//! Commands:
//!   login           send an OTP, verify it and store the session
//!   services        service types and price rules of a city
//!   fares           quote a trip for every service type
//!   nearby          drivers around a point
//!   payment         payment options and wallet balance
//!   history         trip history
//!   trip-status     status of the running trip
//!   promotions      promotions, miles and referral bonus
//!   settings        server-side feature flags
//!   gifs            the GIF ads of the home screen
//!   delivery-types  delivery types of a city
//!   image           print the absolute URL of an image path
//!   raw             POST any endpoint with a JSON body
//! ```
//!
//! The session is read from the environment (`FARAS_TOKEN`, `FARAS_USER_ID`,
//! …) or from the session file that `faras login` writes.

use std::io::Write;
use std::path::PathBuf;

use faras_rs::model::*;
use faras_rs::{session::default_session_path, Error, FarasClient, GeoPoint, Session};

/// The city id of Dar es Salaam — the only city with a full service list in
/// the captured traffic.
const DEFAULT_CITY_ID: &str = "62d3c16fd39b259429b67607";

fn usage() -> ! {
    eprintln!(
        "faras — Faras (faras.com) ride-hailing API client

USAGE:
    faras <command> [options]

COMMANDS:
    login           send an OTP, verify it and store the session
    services        service types and price rules of a city
    fares           quote a trip for every service type
    nearby          drivers around a point
    payment         payment options and wallet balance
    history         trip history
    trip-status     status of the running trip
    promotions      promotions, miles and referral bonus
    settings        server-side feature flags
    gifs            the GIF ads of the home screen
    delivery-types  delivery types of a city
    image           print the absolute URL of an image path
    raw             POST any endpoint with a JSON body

GLOBAL OPTIONS:
    --token <TOKEN>       session token (default: $FARAS_TOKEN / session file)
    --user-id <ID>        user id      (default: $FARAS_USER_ID / session file)
    --session-file <PATH> session file (default: ~/.faras-rs/session.json)
    --base <URL>          API root     (default: https://tma.faras.com)
    --json                print the raw JSON answer

ENV:
    FARAS_TOKEN, FARAS_USER_ID, FARAS_PHONE, FARAS_COUNTRY_PHONE_CODE,
    FARAS_DEVICE_ID, FARAS_DEVICE_TOKEN, FARAS_APP_VERSION
"
    );
    std::process::exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
    }
    match run(&args) {
        Ok(()) => {}
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

// ── argument handling ────────────────────────────────────────────────────────

#[derive(Default)]
struct Options {
    token: Option<String>,
    user_id: Option<String>,
    session_file: Option<PathBuf>,
    base: Option<String>,
    json: bool,
    phone: Option<String>,
    country_phone_code: Option<String>,
    otp: Option<String>,
    city_id: Option<String>,
    city: Option<String>,
    country: Option<String>,
    from: Option<GeoPoint>,
    to: Option<GeoPoint>,
    path: Option<String>,
    body: Option<String>,
    extra: Vec<String>,
}

fn parse_args(args: &[String]) -> Options {
    let mut o = Options::default();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let take = |i: &mut usize| -> Option<String> {
            *i += 1;
            args.get(*i).cloned()
        };
        match a {
            "--token" => o.token = take(&mut i),
            "--user-id" => o.user_id = take(&mut i),
            "--session-file" => o.session_file = take(&mut i).map(PathBuf::from),
            "--base" => o.base = take(&mut i),
            "--phone" => o.phone = take(&mut i),
            "--country-code" => o.country_phone_code = take(&mut i),
            "--otp" => o.otp = take(&mut i),
            "--city-id" => o.city_id = take(&mut i),
            "--city" => o.city = take(&mut i),
            "--country" => o.country = take(&mut i),
            "--from" => o.from = take(&mut i).and_then(|s| parse_point(&s)),
            "--to" => o.to = take(&mut i).and_then(|s| parse_point(&s)),
            "--json" => o.json = true,
            "-h" | "--help" => usage(),
            other if other.starts_with("--") => {
                eprintln!("unknown option: {other}");
                usage();
            }
            other => o.extra.push(other.to_string()),
        }
        i += 1;
    }
    o
}

fn parse_point(s: &str) -> Option<GeoPoint> {
    let (lat, lon) = s.split_once(',')?;
    let lat = lat.trim().parse::<f64>().ok()?;
    let lon = lon.trim().parse::<f64>().ok()?;
    Some(GeoPoint::new(lat, lon))
}

// ── wiring ───────────────────────────────────────────────────────────────────

fn session_path(o: &Options) -> PathBuf {
    o.session_file.clone().unwrap_or_else(default_session_path)
}

/// The session file first, the environment wins on top of it.
fn load_session(o: &Options) -> Session {
    let mut s = Session::load(&session_path(o)).unwrap_or_default();
    let env = Session::from_env();
    if env.token.is_some() {
        s.token = env.token;
    }
    if env.user_id.is_some() {
        s.user_id = env.user_id;
    }
    if env.phone.is_some() {
        s.phone = env.phone;
    }
    if env.country_phone_code.is_some() {
        s.country_phone_code = env.country_phone_code;
    }
    if env.device_id.is_some() {
        s.device_id = env.device_id;
    }
    if env.device_token.is_some() {
        s.device_token = env.device_token;
    }
    if env.app_version.is_some() {
        s.app_version = env.app_version;
    }
    if let Some(t) = &o.token {
        s.token = Some(t.clone());
    }
    if let Some(u) = &o.user_id {
        s.user_id = Some(u.clone());
    }
    if let Some(p) = &o.phone {
        s.phone = Some(p.clone());
    }
    if let Some(c) = &o.country_phone_code {
        s.country_phone_code = Some(c.clone());
    }
    s
}

fn client(o: &Options, s: &Session) -> FarasClient {
    let mut c = match &o.base {
        Some(b) => FarasClient::with_base(b.clone()),
        None => FarasClient::new(),
    };
    if s.is_complete() {
        c.set_session(s.token.clone().unwrap(), s.user_id.clone().unwrap());
    }
    c
}

fn city_id(o: &Options) -> String {
    o.city_id
        .clone()
        .unwrap_or_else(|| DEFAULT_CITY_ID.to_string())
}

fn city_name(o: &Options) -> String {
    o.city
        .clone()
        .unwrap_or_else(|| "Dar es Salaam".to_string())
}

fn country_name(o: &Options) -> String {
    o.country.clone().unwrap_or_else(|| "Tanzania".to_string())
}

fn print_json<T: serde::Serialize>(value: &T) {
    match serde_json::to_string_pretty(value) {
        Ok(text) => println!("{text}"),
        Err(e) => eprintln!("error: cannot serialize the answer: {e}"),
    }
}

// ── commands ─────────────────────────────────────────────────────────────────

fn run(args: &[String]) -> Result<(), Error> {
    let command = args[0].clone();
    let o = parse_args(&args[1..]);
    let session = load_session(&o);
    let client = client(&o, &session);

    match command.as_str() {
        "login" => cmd_login(&o, &session),
        "services" => cmd_services(&client, &o),
        "fares" => cmd_fares(&client, &o),
        "nearby" => cmd_nearby(&client, &o),
        "payment" => cmd_payment(&client, &o),
        "history" => cmd_history(&client, &o),
        "trip-status" => cmd_trip_status(&client, &o),
        "promotions" => cmd_promotions(&client, &o),
        "settings" => cmd_settings(&client, &o),
        "gifs" => cmd_gifs(&client, &o),
        "delivery-types" => cmd_delivery_types(&client, &o),
        "image" => cmd_image(&client, &o),
        "raw" => cmd_raw(&client, &session, &o),
        other => {
            eprintln!("unknown command: {other}");
            usage();
        }
    }
}

fn cmd_login(o: &Options, session: &Session) -> Result<(), Error> {
    let phone = o
        .phone
        .clone()
        .or_else(|| session.phone.clone())
        .ok_or(Error::MissingField("phone (--phone or FARAS_PHONE)"))?;
    let code = o
        .country_phone_code
        .clone()
        .or_else(|| session.country_phone_code.clone())
        .unwrap_or_else(|| faras_rs::DEFAULT_COUNTRY_PHONE_CODE.to_string());

    let mut client = FarasClient::new();

    let otp = match &o.otp {
        Some(otp) => otp.clone(),
        None => {
            let res = client.request_verification(&VerificationRequest::new(&phone, &code))?;
            if !res.success {
                eprintln!("warning: Faras did not accept the verification request");
            }
            eprint!("enter the OTP that was sent to {phone}: ");
            std::io::stderr().flush().ok();
            let mut line = String::new();
            std::io::stdin().read_line(&mut line)?;
            let otp = line.trim().to_string();
            if otp.is_empty() {
                return Err(Error::MissingField("otp"));
            }
            otp
        }
    };

    let mut s = session.clone();
    let login = client.login(&s.login_request(&otp))?;
    s.apply_login(&login);

    if o.json {
        print_json(&login);
    } else {
        println!(
            "logged in as {}",
            login.full_name().unwrap_or_else(|| "?".into())
        );
        println!("user_id : {}", login.user_id.clone().unwrap_or_default());
        println!("token   : {}", login.token.clone().unwrap_or_default());
    }

    let path = session_path(o);
    s.save(&path)?;
    eprintln!("[saved] {}", path.display());
    Ok(())
}

fn cmd_services(client: &FarasClient, o: &Options) -> Result<(), Error> {
    let point = o.from.unwrap_or(GeoPoint::new(-6.778_014, 39.223_797));
    let req = CityConfigRequest::new(country_name(o), city_name(o), point.lat, point.lon);
    let cfg = client.city_config(&req)?;

    if o.json {
        print_json(&cfg);
        return Ok(());
    }

    println!(
        "{} — {} ({} points, {} trips)",
        cfg.countryname.clone().unwrap_or_default(),
        cfg.city.clone().unwrap_or_default(),
        cfg.user_points.clone().unwrap_or_default(),
        cfg.completed_request.unwrap_or(0)
    );
    println!("currency: {}", cfg.currency.clone().unwrap_or_default());
    println!();
    println!("services:");
    for s in &cfg.services {
        println!(
            "  {:<10} {}",
            s.title,
            if s.is_ready != 0 { "enabled" } else { "off" }
        );
    }
    println!();
    println!(
        "{:<12} {:>8} {:>8} {:>8} {:>8} {:>10}  vehicle",
        "type", "base", "per km", "per min", "min fare", "surge"
    );
    for t in &cfg.citytypes {
        let vehicle = t
            .type_details
            .as_ref()
            .and_then(|d| d.vehicle_type_enum.clone())
            .unwrap_or_default();
        println!(
            "{:<12} {:>8} {:>8} {:>8} {:>8} {:>10}  {}",
            t.typename.clone().unwrap_or_default(),
            t.base_price.unwrap_or(0.0),
            t.price_per_unit_distance.unwrap_or(0.0),
            t.price_for_total_time.unwrap_or(0.0),
            t.min_fare.unwrap_or(0.0),
            t.surge_multiplier.unwrap_or(1.0),
            vehicle
        );
    }
    Ok(())
}

fn cmd_fares(client: &FarasClient, o: &Options) -> Result<(), Error> {
    let from = o.from.ok_or(Error::MissingField("--from LAT,LON"))?;
    let to = o.to.ok_or(Error::MissingField("--to LAT,LON"))?;
    let req = TripFareRequest::new(city_id(o), from, to);
    let fares = client.trip_fares(&req)?;

    if o.json {
        print_json(&fares);
        return Ok(());
    }

    let est = fares.estimation_result.as_ref();
    if let Some(e) = est {
        println!(
            "route: {} km, {} min ({}), {} points",
            e.est_km.clone().unwrap_or_default(),
            e.est_time.clone().unwrap_or_default(),
            e.from.clone().unwrap_or_default(),
            e.estimated_path.len()
        );
    }
    println!();
    println!(
        "{:<12} {:>10} {:>10} {:>10} {:>8}  local check",
        "type", "distance", "min fare", "total", "min?"
    );
    for p in &fares.prices {
        let check = match p.recompute() {
            Some(b) => {
                if (b.total - p.total.unwrap_or(b.total)).abs() < 1.0 {
                    "ok".to_string()
                } else {
                    format!("differs ({:.0})", b.total - p.total.unwrap_or(0.0))
                }
            }
            None => "-".to_string(),
        };
        println!(
            "{:<12} {:>10} {:>10} {:>10} {:>8}  {}",
            p.typename.clone().unwrap_or_default(),
            p.estimated_distance.clone().unwrap_or_default(),
            p.min_fare.unwrap_or(0.0),
            p.total.unwrap_or(0.0),
            if p.is_min_fare_used.unwrap_or(0) != 0 {
                "yes"
            } else {
                "no"
            },
            check
        );
    }
    Ok(())
}

fn cmd_nearby(client: &FarasClient, o: &Options) -> Result<(), Error> {
    let point = o.from.ok_or(Error::MissingField("--from LAT,LON"))?;
    let req = NearbyProvidersRequest::new(city_id(o), point);
    let res = client.nearby_providers(&req)?;

    if o.json {
        print_json(&res);
        return Ok(());
    }

    println!("{} drivers nearby", res.providers.len());
    for p in &res.providers {
        let loc = p
            .provider_location
            .map(|g| format!("{:.5}, {:.5}", g.lat, g.lon))
            .unwrap_or_else(|| "-".into());
        println!(
            "  {:<10} {:<26} {}",
            p.typename.clone().unwrap_or_default(),
            loc,
            p.id
        );
    }
    Ok(())
}

fn cmd_payment(client: &FarasClient, o: &Options) -> Result<(), Error> {
    let res = client.payment_methods()?;
    if o.json {
        print_json(&res);
        return Ok(());
    }
    println!(
        "wallet: {} {} (wallet enabled: {})",
        res.wallet_balance.unwrap_or(0.0),
        res.currency.clone().unwrap_or_default(),
        res.wallet_on_off.unwrap_or(false)
    );
    for opt in &res.options {
        println!(
            "  {:<12} balance {}  id {}",
            opt.name.clone().unwrap_or_default(),
            opt.balance.unwrap_or(0.0),
            opt.id.clone().unwrap_or_else(|| "-".into())
        );
    }
    Ok(())
}

fn cmd_history(client: &FarasClient, o: &Options) -> Result<(), Error> {
    let res = client.user_history()?;
    if o.json {
        print_json(&res);
        return Ok(());
    }
    println!("{} trips", res.trips.len());
    for t in &res.trips {
        println!("  {}", t);
    }
    Ok(())
}

fn cmd_trip_status(client: &FarasClient, o: &Options) -> Result<(), Error> {
    let res = client.trip_status()?;
    if o.json {
        print_json(&res);
        return Ok(());
    }
    if res.no_active_trip() {
        println!("no active trip");
        return Ok(());
    }
    if !res.success {
        println!(
            "no trip (error {})",
            res.error_code.clone().unwrap_or_else(|| "?".into())
        );
        return Ok(());
    }
    match &res.trip {
        Some(t) => print_json(t),
        None => println!("active trip"),
    }
    Ok(())
}

fn cmd_promotions(client: &FarasClient, o: &Options) -> Result<(), Error> {
    let point = o.from.unwrap_or(GeoPoint::new(-6.778_014, 39.223_797));
    let req = UserPromotionRequest::new(city_name(o), point);
    let res = client.user_promotions(&req)?;

    if o.json {
        print_json(&res);
        return Ok(());
    }
    if let Some(p) = &res.promotion {
        println!(
            "promotion: {} (type {}, {} trips left, expires {})",
            p.current_promotion.unwrap_or(0.0),
            p.promotion_type.unwrap_or(0),
            p.promotion_trips_left.unwrap_or(0),
            p.promo_expire_date.clone().unwrap_or_default()
        );
    }
    println!(
        "points per currency unit: {} (max miles per trip: {})",
        res.point_value.unwrap_or(0),
        res.max_miles_per_trip.unwrap_or(0)
    );
    Ok(())
}

fn cmd_settings(client: &FarasClient, o: &Options) -> Result<(), Error> {
    let res = client.app_settings(&AppSettingsRequest::new())?;
    if o.json {
        print_json(&res);
        return Ok(());
    }
    println!(
        "app version : {}",
        res.ios_user_app_version_code.clone().unwrap_or_default()
    );
    println!(
        "force update: {}",
        res.ios_user_app_force_update.unwrap_or(false)
    );
    if let Some(msg) = &res.ios_user_app_version_message {
        println!("notes:\n{msg}");
    }
    println!("menus: {}", res.app_menus.join(", "));
    Ok(())
}

fn cmd_gifs(client: &FarasClient, o: &Options) -> Result<(), Error> {
    let res = client.gif_ads()?;
    if o.json {
        print_json(&res);
        return Ok(());
    }
    println!("{} gifs", res.gifs.len());
    for g in &res.gifs {
        println!("  {g}");
    }
    Ok(())
}

fn cmd_delivery_types(client: &FarasClient, o: &Options) -> Result<(), Error> {
    let res = client.delivery_types(&DeliveryTypesRequest::new(city_name(o)))?;
    if o.json {
        print_json(&res);
        return Ok(());
    }
    println!("{} delivery types", res.type_data.len());
    for t in &res.type_data {
        println!("  {t}");
    }
    Ok(())
}

fn cmd_image(client: &FarasClient, o: &Options) -> Result<(), Error> {
    let path = o.extra.first().ok_or(Error::MissingField("image path"))?;
    println!("{}", client.image_url(path));
    Ok(())
}

fn cmd_raw(client: &FarasClient, session: &Session, o: &Options) -> Result<(), Error> {
    let path = o.path.clone().ok_or(Error::MissingField("endpoint path"))?;
    let mut body: serde_json::Value = match &o.body {
        Some(text) => serde_json::from_str(text)
            .map_err(|e| Error::Other(format!("body is not valid JSON: {e}")))?,
        None => serde_json::json!({}),
    };
    // Stamp the session into the body when the caller did not do it already.
    if let Some(obj) = body.as_object_mut() {
        if let (Some(token), Some(user_id)) = (&session.token, &session.user_id) {
            obj.entry("token")
                .or_insert_with(|| serde_json::json!(token));
            obj.entry("user_id")
                .or_insert_with(|| serde_json::json!(user_id));
        }
    }
    let res = client.post_raw(&path, body)?;
    print_json(&res);
    Ok(())
}
