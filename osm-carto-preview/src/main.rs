mod mercator;
mod osm;
mod palette;
mod render;
mod style;
#[cfg(feature = "gpu")]
mod gpu;

use std::net::SocketAddr;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse},
    routing::get,
    Router,
};
use anyhow::Context;
use clap::{Parser, ValueEnum};

#[derive(Clone, Copy, Debug, ValueEnum)]
enum GpuMode {
    Auto,
    Vulkan,
    Off,
}
use lru::LruCache;
use parking_lot::Mutex;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

#[derive(Parser, Debug)]
#[command(name = "osm-carto-preview")]
struct Args {
    /// Path to .osm.pbf file
    #[arg(long, default_value = "E:\\osm\\tanzania-latest.osm.pbf")]
    pbf: PathBuf,

    /// Palette TOML (colors extracted from openstreetmap-carto .mss)
    #[arg(long, default_value = "assets\\palette\\carto.toml")]
    palette: PathBuf,

    /// GPU rasterization: auto (Vulkan first, then other backends, else CPU),
    /// vulkan (Vulkan only), or off (CPU only)
    #[arg(long, value_enum, default_value_t = GpuMode::Auto)]
    gpu: render::GpuMode,

    /// Bind address
    #[arg(long, default_value = "127.0.0.1:8080")]
    bind: String,

    /// Font file for labels (regular)
    #[arg(long, default_value = "assets\\NotoSans-Regular.ttf")]
    font: PathBuf,

    /// Bold font for important labels
    #[arg(long, default_value = "assets\\NotoSans-Bold.ttf")]
    font_bold: PathBuf,

    /// Tile cache size
    #[arg(long, default_value_t = 2048)]
    cache: usize,
}

struct AppState {
    renderer: render::Renderer,
    cache: Mutex<LruCache<(u8, u32, u32), Vec<u8>>>,
}

fn resolve_font(p: &PathBuf) -> PathBuf {
    if p.exists() {
        return p.clone();
    }
    // try relative to exe / cwd
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let cand = dir.join("assets").join(p.file_name().unwrap_or_default());
            if cand.exists() {
                return cand;
            }
            let cand2 = dir.join("..").join("assets").join(p.file_name().unwrap_or_default());
            if cand2.exists() {
                return cand2;
            }
        }
    }
    for cand in [
        "C:\\Windows\\Fonts\\arial.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
    ] {
        let c = PathBuf::from(cand);
        if c.exists() {
            tracing::warn!(?c, "font fallback");
            return c;
        }
    }
    p.clone()
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let args = Args::parse();
    tracing::info!("loading palette…");
    let palette = Arc::new(
        palette::Palette::load(&args.palette).context("load palette")?,
    );
    tracing::info!("loading PBF (multi-pass)…");
    let t0 = Instant::now();
    let data = Arc::new(osm::load_pbf(&args.pbf, &palette)?);
    tracing::info!(secs = t0.elapsed().as_secs(), "PBF loaded");

    let font = resolve_font(&args.font);
    let font_bold = resolve_font(&args.font_bold);
    tracing::info!(?font, ?font_bold, "fonts");

    let renderer = render::Renderer::new(
        data,
        palette,
        match args.gpu {
            GpuMode::Auto => render::GpuMode::Auto,
            GpuMode::Vulkan => render::GpuMode::Vulkan,
            GpuMode::Off => render::GpuMode::Off,
        },
        font.to_str().unwrap_or("assets\\NotoSans-Regular.ttf"),
        font_bold.to_str().unwrap_or("assets\\NotoSans-Bold.ttf"),
    )?;
    let state = Arc::new(AppState {
        renderer,
        cache: Mutex::new(LruCache::new(
            NonZeroUsize::new(args.cache.max(1)).unwrap(),
        )),
    });

    let app = Router::new()
        .route("/", get(index))
        .route("/tiles/{z}/{x}/{y}", get(tile))
        .route("/health", get(|| async { "ok" }))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let addr: SocketAddr = args.bind.parse()?;
    tracing::info!("listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

async fn index() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

async fn tile(
    State(state): State<Arc<AppState>>,
    Path((z, x, y)): Path<(u8, u32, u32)>,
) -> impl IntoResponse {
    if z > 22 {
        return (StatusCode::BAD_REQUEST, "z > 22".to_string()).into_response();
    }
    let n = 1u32 << z;
    if x >= n || y >= n {
        return (StatusCode::NOT_FOUND, "out of range".to_string()).into_response();
    }

    {
        let mut cache = state.cache.lock();
        if let Some(png) = cache.get(&(z, x, y)) {
            return (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "image/png".to_string()),
                    (header::CACHE_CONTROL, "public, max-age=3600".to_string()),
                ],
                png.clone(),
            )
                .into_response();
        }
    }

    let t = Instant::now();
    let result = tokio::task::spawn_blocking({
        let state = state.clone();
        move || state.renderer.render_tile(z, x, y)
    })
    .await;

    match result {
        Ok(Ok((png, _labels))) => {
            tracing::debug!(z, x, y, ms = t.elapsed().as_millis(), "tile rendered");
            state.cache.lock().put((z, x, y), png.clone());
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, "image/png".to_string()),
                    (header::CACHE_CONTROL, "public, max-age=3600".to_string()),
                ],
                png,
            )
                .into_response()
        }
        Ok(Err(e)) => {
            tracing::error!(?e, "render error");
            (StatusCode::INTERNAL_SERVER_ERROR, format!("render error: {e}")).into_response()
        }
        Err(e) => {
            tracing::error!(?e, "task join error");
            (StatusCode::INTERNAL_SERVER_ERROR, "join error".to_string()).into_response()
        }
    }
}
