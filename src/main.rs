#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use castiel::App;
use castiel::background::Background;
use castiel::settings_file::SettingsFile;
use castiel::update::Restart;
use eframe::egui::{Context, Ui, ViewportBuilder};

fn main() -> eframe::Result {
    let Ok(background) = Background::start() else {
        // The app is running already, and shows its window now.
        return Ok(());
    };
    // `--demo` opens the sample meme from the design.
    let demo = std::env::args().any(|arg| arg == "--demo");
    // `--demo-update` opens the update dialog with the example from the design.
    let demo_update = std::env::args().any(|arg| arg == "--demo-update");
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/logo.png"))
        .expect("the logo is a valid image");
    let icon = std::sync::Arc::new(icon);

    let mut app = App::without_window(demo, Some(background));
    app.load_settings(SettingsFile::find());
    let mut started = false;
    loop {
        let builder = ViewportBuilder::default()
            .with_title("Castiel")
            .with_app_id("castiel")
            .with_icon(icon.clone())
            .with_inner_size(app.window_size)
            .with_min_inner_size(app.min_window_size())
            .with_window_level(app.window_level());
        let options = eframe::NativeOptions {
            viewport: castiel::window::floating(builder),
            ..Default::default()
        };
        let app_ref = &mut app;
        let first = !std::mem::replace(&mut started, true);
        eframe::run_native(
            "Castiel",
            options,
            Box::new(move |cc| {
                app_ref.open(&cc.egui_ctx);
                if first && demo_update {
                    app_ref.updater.demo();
                } else if first {
                    app_ref.start_updater(&cc.egui_ctx);
                }
                Ok(Box::new(Window(app_ref)))
            }),
        )?;
        if !app.wait() {
            break;
        }
    }

    let restart = app.restart().cloned();
    // The new program must not find this one running.
    drop(app);
    if let Some(Restart::Program(program)) = restart {
        let _ = std::process::Command::new(program).spawn();
    }
    Ok(())
}

/// One window of the app, which outlives it.
struct Window<'a>(&'a mut App);

impl eframe::App for Window<'_> {
    fn logic(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        self.0.logic(ctx, frame);
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.0.ui(ui, frame);
    }

    fn output_hook(&mut self, ctx: &Context, output: &mut eframe::egui::FullOutput) {
        self.0.output_hook(ctx, output);
    }

    fn clear_color(&self, visuals: &eframe::egui::Visuals) -> [f32; 4] {
        self.0.clear_color(visuals)
    }
}
