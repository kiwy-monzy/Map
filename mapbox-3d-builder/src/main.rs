mod buildings;
mod mapbox;
mod mvt;
mod renderer;

use eframe::egui;

fn main() -> eframe::Result<()> {
    eprintln!("DEBUG main: starting");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_title("Dar es Salaam 3D Buildings"),
        ..Default::default()
    };

    eframe::run_native(
        "mapbox_3d_buildings",
        options,
        Box::new(|cc| Ok(Box::new(renderer::AppState::new(cc)))),
    )
}
