//! Drives the real app without a window, and renders the screens drawn in the design.

use castiel::App;
use castiel::settings::{Settings, SettingsWindow};
use castiel::theme::ThemeChoice;
use eframe::egui::{Key, PointerButton, Pos2, UiBuilder, Vec2, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type AppHarness = Harness<'static, App>;

fn app(demo: bool) -> AppHarness {
    let mut harness = Harness::builder()
        .with_size(castiel::app::WINDOW_SIZE)
        .with_max_steps(20)
        .build_eframe(move |cc| App::new(&cc.egui_ctx, demo));
    harness.run();
    harness
}

fn selected_name(harness: &AppHarness) -> Option<String> {
    let editor = &harness.state().editor;
    let layer = editor.document.as_ref()?.layer(editor.selected?)?;
    Some(layer.name.clone())
}

fn layer_count(harness: &AppHarness) -> usize {
    let document = harness.state().editor.document.as_ref();
    document.map_or(0, |document| document.layers().len())
}

fn drag(harness: &mut AppHarness, from: Pos2, to: Pos2) {
    harness.hover_at(from);
    harness.step();
    harness.drag_at(from);
    harness.step();
    harness.hover_at(from.lerp(to, 0.5));
    harness.step();
    harness.hover_at(to);
    harness.step();
    harness.drop_at(to);
    harness.run();
}

fn right_click(harness: &mut AppHarness, pos: Pos2) {
    harness.hover_at(pos);
    for pressed in [true, false] {
        harness.event(eframe::egui::Event::PointerButton {
            pos,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Default::default(),
        });
        harness.step();
    }
    harness.run();
}

#[test]
fn text_needs_an_image_first() {
    let mut harness = app(false);
    harness.key_press(Key::T);
    harness.run();
    assert_eq!(layer_count(&harness), 0);
}

#[test]
fn t_adds_a_text_layer_that_can_be_typed_in() {
    let mut harness = app(true);
    harness.key_press(Key::T);
    harness.run_steps(4);
    assert_eq!(layer_count(&harness), 4);
    assert_eq!(selected_name(&harness).as_deref(), Some("Text 3"));

    // While typing, T is a letter and Delete does not remove the layer.
    harness.key_press(Key::T);
    harness.key_press(Key::Delete);
    harness.run_steps(2);
    assert_eq!(layer_count(&harness), 4);
}

#[test]
fn dragging_moves_a_layer_unless_it_is_locked() {
    let mut harness = app(true);
    let top = |harness: &AppHarness| {
        let document = harness.state().editor.document.as_ref().unwrap();
        document.layers()[2].rect.top()
    };
    drag(&mut harness, pos2(205.0, 377.0), pos2(205.0, 337.0));
    assert_eq!(top(&harness), 208.0);

    right_click(&mut harness, pos2(205.0, 337.0));
    harness.get_by_label("Lock").click();
    harness.run();
    drag(&mut harness, pos2(205.0, 337.0), pos2(205.0, 377.0));
    assert_eq!(top(&harness), 208.0);
}

#[test]
fn a_handle_resizes_the_selected_layer() {
    let mut harness = app(true);
    drag(&mut harness, pos2(324.0, 396.0), pos2(205.0, 377.0));
    let document = harness.state().editor.document.as_ref().unwrap();
    let rect = document.layers()[2].rect;
    assert_eq!(rect.min, pos2(16.0, 248.0));
    assert!((rect.width() - 119.0).abs() < 1.0, "{rect:?}");
}

#[test]
fn the_context_menu_deletes_the_layer_below_the_pointer() {
    let mut harness = app(true);
    right_click(&mut harness, pos2(205.0, 141.0));
    assert_eq!(selected_name(&harness).as_deref(), Some("Text 1"));
    harness.get_by_label("Delete").click();
    harness.run();
    assert_eq!(layer_count(&harness), 2);
    assert_eq!(selected_name(&harness), None);
}

#[test]
fn the_layers_panel_selects_hides_and_minimizes() {
    let mut harness = app(true);
    harness.get_by_label("Image").click();
    harness.run();
    assert_eq!(selected_name(&harness).as_deref(), Some("Image"));
    harness.get_by_label("Flip horizontally");

    harness.get_by_label("Hide Image").click();
    harness.run();
    let document = harness.state().editor.document.as_ref().unwrap();
    assert!(!document.layers()[0].visible);

    harness.get_by_label("Hide layers").click();
    harness.run();
    assert!(harness.state().editor.layers_minimized);
    assert!(harness.query_by_label("Text 1").is_none());
}

#[test]
fn settings_only_apply_after_save() {
    let mut harness = app(false);
    harness.get_by_label("Settings").click();
    harness.run();
    harness.get_by_label("Change theme").click();
    harness.run();
    harness.get_by_label("Dark").click();
    harness.run();
    assert_eq!(harness.state().settings.theme, ThemeChoice::Pastel);
    harness.get_by_label("Save").click();
    harness.run();
    assert_eq!(harness.state().settings.theme, ThemeChoice::Dark);
    assert!(harness.query_by_label("Save").is_none());
}

/// Writes the screens to `target/screens`, to compare them with the design:
/// `cargo test --test screens -- --ignored`
#[test]
#[ignore = "needs a graphics driver and the Lovelo font"]
fn render_screens() {
    fn save<S>(harness: &mut Harness<'_, S>, name: &str) {
        std::fs::create_dir_all("target/screens").unwrap();
        let image = harness.render().unwrap();
        image.save(format!("target/screens/{name}.png")).unwrap();
    }

    save(&mut app(false), "editor-empty");

    let mut harness = app(true);
    save(&mut harness, "editor-text");
    right_click(&mut harness, pos2(185.0, 148.0));
    save(&mut harness, "editor-menu");

    let mut harness = app(true);
    harness.get_by_label("Hide layers").click();
    harness.run();
    harness.remove_cursor();
    harness.run();
    save(&mut harness, "editor-minimized");

    let mut harness = app(true);
    harness.get_by_label("Image").click();
    harness.run();
    harness.remove_cursor();
    harness.run();
    save(&mut harness, "editor-image");

    harness.set_size(Vec2::new(1100.0, 750.0));
    harness.key_press(Key::T);
    harness.run_steps(4);
    save(&mut harness, "editor-large");

    for (theme, name) in [(ThemeChoice::Pastel, "pastel"), (ThemeChoice::Dark, "dark")] {
        let mut harness = app(true);
        theme.theme().apply(&harness.ctx);
        harness.run();
        save(&mut harness, &format!("editor-{name}"));

        let mut harness = Harness::builder()
            .with_size(SettingsWindow::SIZE)
            .with_max_steps(20)
            // The app installs the fonts and image loaders when it starts.
            .with_context_setup(|ctx| drop(App::new(ctx, false)))
            .build_ui_state(
                |ui, window: &mut SettingsWindow| {
                    // Fill the whole window, like in the app, without the harness's margin.
                    let builder = UiBuilder::new().max_rect(ui.ctx().content_rect());
                    ui.scope_builder(builder, |ui| window.show(ui));
                },
                SettingsWindow::new(Settings::default()),
            );
        theme.theme().apply(&harness.ctx);
        harness.run();
        save(&mut harness, &format!("settings-{name}"));
        harness.get_by_label("Advanced").click();
        harness.run();
        harness.remove_cursor();
        harness.run();
        save(&mut harness, &format!("settings-{name}-advanced"));
    }
}
