#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use castiel::App;
use eframe::egui::ViewportBuilder;

fn main() -> eframe::Result {
    // `--demo` opens the sample meme from the design.
    let demo = std::env::args().any(|arg| arg == "--demo");
    // `--demo-update` opens the update dialog with the example from the design.
    let demo_update = std::env::args().any(|arg| arg == "--demo-update");
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/logo.png"))
        .expect("the logo is a valid image");
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Castiel")
            .with_app_id("castiel")
            .with_icon(icon)
            .with_inner_size(castiel::app::WINDOW_SIZE)
            .with_min_inner_size(castiel::app::WINDOW_SIZE),
        ..Default::default()
    };
    eframe::run_native(
        "Castiel",
        options,
        Box::new(move |cc| {
            let mut app = App::new(&cc.egui_ctx, demo);
            if demo_update {
                app.updater.demo();
            } else {
                app.start_updater(&cc.egui_ctx);
            }
            Ok(Box::new(app))
        }),
    )
}
