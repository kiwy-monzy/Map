//! MapMap Studio — the editor.
//!
//! A shiftable mercator map (OSM / Mapbox streets / satellite) under a
//! drawing surface: roads, bridges and railways drawn as easy as clicking
//! points, property lines traced over the map reference, ground cover areas,
//! and buildings + roads pulled out of Mapbox vector tiles of any place —
//! the mapbox-3d-builder extraction folded into the same app.

mod app;
mod render2d;
mod render3d;
mod state;
mod tiles_ui;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1480.0, 920.0])
            .with_title("MapMap Studio — Sinza / roads · bridges · railways · parcels"),
        ..Default::default()
    };
    eframe::run_native(
        "mapmap-studio",
        options,
        Box::new(|cc| Ok(Box::new(app::StudioApp::new(cc)))),
    )
}
