use include_dir::{Dir, include_dir};
use mime_guess::from_path;
use salvo::cache::{Cache, MokaStore, RequestIssuer};
use salvo::catcher::Catcher;
use salvo::cors::{self as cors, Cors};
use salvo::http::header::CONTENT_DISPOSITION;
use salvo::logging::Logger;
use salvo::prelude::*;
use salvo::rate_limiter::{BasicQuota, FixedGuard, MokaStore as RateMokaStore, RateLimiter, RemoteIpIssuer};
use salvo::session::{CookieStore, SessionHandler};
use std::sync::Arc;
use std::time::Duration;

use crate::{
    api, auth, config::settings::Settings, html,
    i18n::{I18n, i18n_middleware},
    monitor,
    services::{health, legends, raster, styles, tiles::handlers as tiles},
};

const STATIC_DIR: Dir = include_dir!("$CARGO_MANIFEST_DIR/static");

// ============================================================================
// HANDLERS
// ============================================================================

#[handler]
async fn serve_static(req: &mut Request, res: &mut Response) {
    let path = req.uri().path().trim_start_matches("/static/");

    if let Some(file) = STATIC_DIR.get_file(path) {
        let content_type = from_path(path).first_or_octet_stream().to_string();

        if let Ok(header_value) = content_type.parse() {
            res.headers_mut().insert("Content-Type", header_value);
        } else if let Ok(fallback_value) = "application/octet-stream".parse() {
            res.headers_mut().insert("Content-Type", fallback_value);
        }

        let _ = res.write_body(file.contents());
    } else {
        res.status_code(StatusCode::NOT_FOUND);
    }
}

// ============================================================================
// MIDDLEWARE BUILDERS
// ============================================================================

fn build_cors_handler() -> impl Handler + Clone {
    Cors::new()
        .allow_origin(cors::AllowOrigin::mirror_request())
        .allow_methods(cors::AllowMethods::mirror_request())
        .allow_headers(cors::AllowHeaders::mirror_request())
        .expose_headers(vec![CONTENT_DISPOSITION])
        .allow_credentials(true)
        .into_handler()
}

fn build_session_handler(settings: &Settings) -> SessionHandler<CookieStore> {
    SessionHandler::builder(CookieStore::new(), settings.security.session_secret.as_bytes())
        .session_ttl(Some(Duration::from_secs(60 * settings.security.session_duration_minutes)))
        .build()
        .expect("Failed to build session handler")
}

fn build_cache_middleware(ttl_secs: u64) -> Cache<MokaStore<String>, RequestIssuer> {
    Cache::new(
        MokaStore::builder()
            .time_to_live(Duration::from_secs(ttl_secs))
            .build(),
        RequestIssuer::default(),
    )
}

fn build_login_rate_limiter() -> impl Handler {
    RateLimiter::new(
        FixedGuard::new(),
        RateMokaStore::new(),
        RemoteIpIssuer,
        BasicQuota::per_minute(10),
    )
}

// ============================================================================
// ROUTE BUILDERS
// ============================================================================

fn build_auth_routes() -> Router {
    Router::new()
        .push(Router::with_path("login").get(html::pages::login))
        .push(
            Router::with_path("logout")
                .hoop(auth::session_auth_handler)
                .get(auth::logout),
        )
        .push(
            Router::with_path("auth/login")
                .hoop(build_login_rate_limiter())
                .post(auth::login),
        )
        .push(
            Router::with_path("changepassword")
                .hoop(auth::session_auth_handler)
                .get(html::pages::change_password),
        )
        .push(
            Router::with_path("auth/changepassword")
                .hoop(auth::session_auth_handler)
                .post(auth::change_password),
        )
}

fn build_protected_pages() -> Router {
    Router::new()
        .hoop(auth::session_auth_handler)
        .push(Router::with_path("catalog").get(html::catalog::page_catalog))
        .push(Router::with_path("catalogtable").get(html::catalog::table_catalog))
        .push(Router::with_path("styles").get(html::styles::page_styles))
        .push(Router::with_path("styletable").get(html::styles::table_styles))
        .push(Router::with_path("sprites").get(html::assets::page_sprites))
        .push(Router::with_path("glyphs").get(html::assets::page_glyphs))
        .push(Router::with_path("maplayer/{layer_name}").get(html::maps::page_map_layer))
        .push(Router::with_path("mapview/{style_id}").get(html::maps::page_map_view))
}

fn build_admin_users_routes() -> Router {
    Router::with_path("users")
        .hoop(auth::require_user_admin)
        .get(html::admin::users::list_users)
        .push(Router::with_path("new").get(html::admin::users::new_user_page))
        .push(Router::with_path("create").post(html::admin::users::create_user))
        .push(Router::with_path("edit/{id}").get(html::admin::users::edit_user_page))
        .push(Router::with_path("update").post(html::admin::users::update_user))
        .push(Router::with_path("delete/{id}").get(html::admin::users::delete_user))
}

fn build_admin_categories_routes() -> Router {
    Router::with_path("categories")
        .hoop(auth::require_user_admin)
        .get(html::admin::categories::list_categories)
        .push(Router::with_path("new").get(html::admin::categories::new_category_page))
        .push(Router::with_path("create").post(html::admin::categories::create_category))
        .push(Router::with_path("edit/{id}").get(html::admin::categories::edit_category_page))
        .push(Router::with_path("update").post(html::admin::categories::update_category))
        .push(Router::with_path("delete/{id}").get(html::admin::categories::delete_category))
}

fn build_admin_styles_routes() -> Router {
    Router::with_path("styles")
        .hoop(auth::require_user_admin)
        .get(html::admin::styles::list_styles)
        .push(Router::with_path("new").get(html::admin::styles::new_style_page))
        .push(Router::with_path("create").post(html::admin::styles::create_style))
        .push(Router::with_path("edit/{id}").get(html::admin::styles::edit_style_page))
        .push(Router::with_path("update").post(html::admin::styles::update_style))
        .push(Router::with_path("delete/{id}").get(html::admin::styles::delete_style))
}

fn build_admin_groups_routes() -> Router {
    Router::with_path("groups")
        .hoop(auth::require_user_admin)
        .get(html::admin::groups::list_groups)
        .push(Router::with_path("new").get(html::admin::groups::new_group_page))
        .push(Router::with_path("create").post(html::admin::groups::create_group))
        .push(Router::with_path("edit/{id}").get(html::admin::groups::edit_group_page))
        .push(Router::with_path("update").post(html::admin::groups::update_group))
        .push(Router::with_path("delete/{id}").get(html::admin::groups::delete_group))
}

fn build_admin_catalog_routes() -> Router {
    Router::with_path("catalog")
        .hoop(auth::require_user_admin)
        .get(html::admin::catalog::catalog_page)
        .push(Router::with_path("layers/new").get(html::admin::catalog::new_layer_page))
        .push(Router::with_path("layers/create").post(html::admin::catalog::create_layer))
        .push(Router::with_path("layers/edit/{id}").get(html::admin::catalog::edit_layer_page))
        .push(Router::with_path("layers/delete/{id}").get(html::admin::catalog::delete_layer))
        .push(Router::with_path("layers/update").post(html::admin::catalog::update_layer))
        .push(
            Router::with_path("layers/swichpublished/{id}")
                .get(html::admin::catalog::swich_published),
        )
        .push(
            Router::with_path("layers/delete_cache/{id}")
                .get(html::admin::catalog::delete_layer_cache),
        )
}

fn build_admin_database_routes() -> Router {
    Router::with_path("database")
        .push(Router::with_path("schemas").get(html::admin::database::schemas))
        .push(Router::with_path("tables").get(html::admin::database::tables))
        .push(Router::with_path("fields").get(html::admin::database::fields))
        .push(Router::with_path("srid").get(html::admin::database::srid))
}

fn build_admin_monitor_routes() -> Router {
    Router::with_path("monitor")
        .push(Router::with_path("dashboard").get(monitor::handlers::dashboard))
        .push(Router::with_path("ssemetrics").get(monitor::handlers::sse_metrics))
}

fn build_admin_settings_routes() -> Router {
    Router::with_path("settings")
        .hoop(auth::require_user_admin)
        .get(html::admin::settings::settings_page)
        .push(Router::with_path("apikey").post(html::admin::settings::save_api_key))
        .push(Router::with_path("mapbox-import").post(html::admin::settings::mapbox_import))
}

fn build_admin_geodata_routes() -> Router {
    Router::with_path("geodata")
        .hoop(auth::require_user_admin)
        .get(html::admin::geodata::geodata_page)
        .push(Router::with_path("upload").post(html::admin::geodata::upload_geojson))
        .push(Router::with_path("delete/{id}").get(html::admin::geodata::delete_geodata_layer))
}

fn build_admin_raster_routes() -> Router {
    Router::with_path("raster")
        .hoop(auth::require_user_admin)
        .get(html::admin::raster::raster_page)
        .push(Router::with_path("create").post(html::admin::raster::create_provider))
        .push(Router::with_path("delete/{id}").get(html::admin::raster::delete_provider))
}

fn build_admin_fleet_routes() -> Router {
    Router::with_path("fleet")
        .hoop(auth::require_user_admin)
        .get(html::admin::fleet::fleet_page)
        .push(
            Router::with_path("bolt")
                .push(Router::with_path("start").post(html::admin::fleet::bolt_start))
                .push(Router::with_path("confirm").post(html::admin::fleet::bolt_confirm))
                .push(Router::with_path("logout").post(html::admin::fleet::bolt_logout)),
        )
}

fn build_admin_wallet_routes() -> Router {
    Router::with_path("wallet")
        .hoop(auth::require_user_admin)
        .get(html::admin::wallet::wallet_page)
        .push(Router::with_path("preview/{id}").get(html::admin::wallet::preview_pass))
        .push(Router::with_path("sign").post(html::admin::wallet::sign_edited))
}

fn build_admin_rooms_routes() -> Router {
    Router::with_path("rooms")
        .hoop(auth::require_user_admin)
        .get(html::admin::rooms::rooms_page)
        .push(Router::with_path("data").get(crate::services::rtc::rooms_json))
}

fn build_admin_routes() -> Router {
    Router::with_path("admin")
        .hoop(auth::session_auth_handler)
        .get(html::admin::dashboard::index)
        .push(build_admin_wallet_routes())
        .push(build_admin_rooms_routes())
        .push(build_admin_settings_routes())
        .push(build_admin_geodata_routes())
        .push(build_admin_raster_routes())
        .push(build_admin_fleet_routes())
        .push(build_admin_users_routes())
        .push(build_admin_categories_routes())
        .push(build_admin_styles_routes())
        .push(build_admin_groups_routes())
        .push(build_admin_catalog_routes())
        .push(build_admin_database_routes())
        .push(build_admin_monitor_routes())
        .push(Router::with_path("plugins").get(html::admin::plugins::index))
}

fn build_api_users_routes() -> Router {
    Router::with_path("users")
        .hoop(auth::validate_token)
        .get(api::users::index)
        .post(api::users::create)
}

fn build_api_database_routes() -> Router {
    Router::with_path("database")
        .hoop(auth::validate_token)
        .push(Router::with_path("schemas").get(api::database::schemas))
        .push(Router::with_path("tables/{schema}").get(api::database::tables))
        .push(Router::with_path("fields/{schema}/{table}").get(api::database::fields))
        .push(Router::with_path("srid/{schema}/{table}/{geometry}").get(api::database::srid))
}

fn build_api_catalog_routes() -> Router {
    Router::with_path("catalog/layer")
        .hoop(auth::validate_token)
        .get(api::catalog::list)
        .post(api::catalog::create_layer)
}

fn build_api_rtc_routes() -> Router {
    Router::with_path("rtc")
        .hoop(auth::validate_token)
        .push(Router::with_path("rooms").get(crate::services::rtc::rooms_json))
}

fn build_api_routes() -> Router {
    Router::with_path("api")
        .push(
            Router::with_path("users/login")
                .hoop(build_login_rate_limiter())
                .post(api::users::login),
        )
        .push(Router::with_path("monitor/metrics").get(monitor::handlers::metrics))
        .push(Router::with_path("catalog/layer").get(api::catalog::list))
        .push(Router::with_path("raster/providers").get(raster::list_providers))
        .push(
            Router::with_path("admin")
                .hoop(auth::jwt_auth_handler())
                .push(build_api_users_routes())
                .push(build_api_database_routes())
                .push(build_api_catalog_routes())
                .push(build_api_rtc_routes())
                .push(
                    Router::with_path("raster/providers")
                        .get(api::raster::list_all)
                        .post(api::raster::create)
                        .push(Router::with_path("{id}").delete(api::raster::delete)),
                ),
        )
}

fn build_tiles_routes() -> Router {
    Router::new()
        .push(
            Router::with_path("tiles/{layer_name}/{z}/{x}/{y}.pbf")
                .get(tiles::get_single_layer_tile),
        )
        .push(
            Router::with_path("tiles/multi/{layers}/{z}/{x}/{y}.pbf")
                .get(tiles::get_composite_layers_tile),
        )
        .push(
            Router::with_path("tiles/category/{category}/{z}/{x}/{y}.pbf")
                .get(tiles::get_category_layers_tile),
        )
}

fn build_services_routes(settings: &Settings, cache: impl Handler) -> Router {
    Router::with_path("services")
        .hoop(cache)
        .push(build_tiles_routes())
        .push(Router::with_path("styles/auto/all.json").get(crate::services::style_auto::auto_all))
        .push(crate::services::fleet::routes())
        .push(Router::with_path("styles/{style_name}").get(styles::index))
        .push(Router::with_path("legends/{style_name}").get(legends::index))
        .push(
            Router::with_path("raster/{provider}/{z}/{x}/{y}")
                .get(raster::serve_tile),
        )
        .push(
            Router::with_path("map_assets/{**path}").get(
                StaticDir::new([&settings.paths.assets])
                    .include_dot_files(false)
                    .defaults("index.html")
                    .auto_list(true),
            ),
        )
}

fn build_public_routes() -> Router {
    Router::new()
        .hoop(i18n_middleware)
        .get(html::pages::index)
        .push(build_auth_routes())
        .push(build_protected_pages())
        .push(build_admin_routes())
}

// ============================================================================
// MAIN ROUTER
// ============================================================================

/// Strips `Set-Cookie` from tile responses at the Service level, which runs
/// its after-phase AFTER the router (including session_handler) has finished.
/// This lets browsers cache tiles while keeping session auth intact for tiles
/// that require group-based access control.
#[handler]
async fn strip_tile_cookie(
    req: &mut Request,
    depot: &mut Depot,
    res: &mut Response,
    ctrl: &mut FlowCtrl,
) {
    ctrl.call_next(req, depot, res).await;
    if req.uri().path().starts_with("/services/tiles/") {
        res.headers_mut().remove("set-cookie");
    }
}

/// WebRTC signaling + ICE config on the main port (5887). The WS relay carries
/// SDP/ICE for both the browser/Tauri video tabs and the native egui client.
fn build_rtc_routes() -> Router {
    use crate::services::rtc;
    Router::with_path("rtc")
        .push(Router::with_path("ws").get(rtc::signaling))
        .push(Router::with_path("config").get(rtc::ice_config))
}

/// Public Apple Wallet endpoints (reachable from the iPhone, no admin session):
/// signed `.pkpass` downloads + the pass-update web service (`/wallet/v1/...`).
fn build_wallet_routes() -> Router {
    use crate::services::wallet as w;
    Router::with_path("wallet")
        .push(Router::with_path("sample/{id}").get(w::download_sample))
        .push(Router::with_path("pass/{serial}").get(w::download_pass))
        .push(
            Router::with_path("v1")
                .push(
                    Router::with_path("devices/{device_id}/registrations/{pass_type}/{serial}")
                        .post(w::register_device)
                        .delete(w::unregister_device),
                )
                .push(
                    Router::with_path("devices/{device_id}/registrations/{pass_type}")
                        .get(w::list_updated_serials),
                )
                .push(
                    Router::with_path("passes/{pass_type}/{serial}").get(w::get_latest_pass),
                )
                .push(Router::with_path("log").post(w::web_service_log)),
        )
}

pub fn app_router(settings: &Settings, i18n_service: Arc<I18n>) -> Service {
    let cache_5s = build_cache_middleware(5);
    let cors_handler = build_cors_handler();
    let session_handler = build_session_handler(settings);

    let router = Router::new()
        .options(handler::empty()) // Catch-all OPTIONS para preflight
        .hoop(Logger::default())
        .hoop(affix_state::inject(i18n_service))
        .hoop(session_handler)
        .push(build_public_routes())
        .push(build_api_routes())
        .push(Router::with_path("health").get(health::get_health))
        .push(build_services_routes(settings, cache_5s))
        .push(crate::services::osm_extract::routes())
        .push(build_wallet_routes())
        .push(build_rtc_routes())
        .push(Router::with_path("static/{**path}").get(serve_static));

    Service::new(router)
        .hoop(strip_tile_cookie) // outermost: after-phase runs after session_handler
        .hoop(cors_handler)
        .catcher(Catcher::default().hoop(html::errors::handle_errors))
}
