//! Drives the real app without a window, and renders the screens drawn in the design.

use castiel::App;
use castiel::about::AboutWindow;
use castiel::background::Background;
use castiel::editor::{
    Document, Editor, EditorAction, LayerKind, ShapeKind, ShapeStyle, Snapshot, TextAlign, Tool,
};
use castiel::fonts::FontChoice;
use castiel::settings::{Settings, SettingsWindow};
use castiel::settings_file::SettingsFile;
use castiel::theme::ThemeChoice;
use eframe::egui::viewport::ResizeDirection;
use eframe::egui::{
    Color32, ColorImage, CursorIcon, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit,
    PointerButton, Pos2, Rect, TouchPhase, UiBuilder, Vec2, ViewportCommand, ViewportId,
    WindowLevel, pos2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type AppHarness = Harness<'static, App>;

fn app(demo: bool) -> AppHarness {
    let mut harness = Harness::builder()
        .with_size(castiel::app::WINDOW_SIZE)
        .with_max_steps(20)
        .build_eframe(move |cc| {
            let mut app = App::new(&cc.egui_ctx, demo);
            if demo {
                app.editor = Editor::open(demo_with_set_widths());
            }
            app
        });
    harness.run();
    harness
}

/// The demo with captions as wide as in the design, so that their size doesn't depend on
/// whether the system has Lovelo.
fn demo_with_set_widths() -> Document {
    let mut document = Document::demo();
    for id in [2, 3] {
        if let LayerKind::Text(text) = &mut document.layer_mut(id).unwrap().kind {
            text.fit_width = None;
        }
    }
    document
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

fn click(harness: &mut AppHarness, pos: Pos2) {
    harness.hover_at(pos);
    harness.step();
    harness.drag_at(pos);
    harness.step();
    harness.drop_at(pos);
    harness.run_steps(4);
}

fn cursor(harness: &AppHarness) -> CursorIcon {
    harness.output().platform_output.cursor_icon
}

#[test]
fn the_text_tool_adds_text_where_the_canvas_is_clicked() {
    let mut harness = app(true);
    harness.get_by_label("Add text (T)").click();
    harness.run_steps(2);
    assert_eq!(harness.state().editor.tool, Tool::Text);
    assert_eq!(layer_count(&harness), 3);

    // Over the canvas, the painted icon replaces the system cursor.
    let point = pos2(180.0, 220.0);
    harness.hover_at(point);
    harness.run_steps(2);
    assert_eq!(cursor(&harness), CursorIcon::None);

    // Dragging with the text tool does not move the layer below.
    let rects = |harness: &AppHarness| {
        let document = harness.state().editor.document.as_ref().unwrap();
        let rects = document.layers().iter().map(|layer| layer.rect);
        rects.collect::<Vec<_>>()
    };
    let before = rects(&harness);
    drag(&mut harness, pos2(205.0, 377.0), pos2(205.0, 300.0));
    assert_eq!(rects(&harness), before);

    click(&mut harness, point);
    assert_eq!(layer_count(&harness), 4);
    assert_eq!(selected_name(&harness).as_deref(), Some("Text 3"));
    // The demo canvas is shown at full size, with its corner at (70, 110).
    let center = rects(&harness)[3].center();
    assert!(center.distance(pos2(110.0, 110.0)) < 1.0, "{center:?}");

    // The next click ends the typing and adds nothing.
    assert_eq!(harness.state().editor.tool, Tool::Select);
    click(&mut harness, pos2(205.0, 330.0));
    assert_eq!(layer_count(&harness), 4);
    assert_ne!(cursor(&harness), CursorIcon::None);
}

#[test]
fn escape_leaves_the_text_tool() {
    let mut harness = app(true);
    harness.key_press(Key::T);
    harness.run();
    assert_eq!(harness.state().editor.tool, Tool::Text);
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(harness.state().editor.tool, Tool::Select);
}

#[test]
fn the_select_tool_replaces_the_resize_tool() {
    let mut harness = app(true);
    let rect = |harness: &AppHarness| {
        let document = harness.state().editor.document.as_ref().unwrap();
        document.layers()[2].rect
    };
    let before = rect(&harness);
    harness.get_by_label("Resize (R)").click();
    harness.run();
    harness.get_by_label("Select and move (V)").click();
    harness.run();
    assert_eq!(harness.state().editor.tool, Tool::Select);
    drag(&mut harness, pos2(205.0, 377.0), pos2(205.0, 337.0));
    assert_eq!(rect(&harness).size(), before.size());
    assert_eq!(rect(&harness).top(), before.top() - 40.0);
}

#[test]
fn t_picks_the_text_tool_and_the_text_can_be_typed_in() {
    let mut harness = app(true);
    harness.key_press(Key::T);
    harness.run();
    click(&mut harness, pos2(205.0, 260.0));
    assert_eq!(layer_count(&harness), 4);
    assert_eq!(selected_name(&harness).as_deref(), Some("Text 3"));

    // While typing, T is a letter and Delete does not remove the layer.
    harness.key_press(Key::T);
    harness.key_press(Key::Delete);
    harness.run_steps(2);
    assert_eq!(layer_count(&harness), 4);
}

fn top_shape(harness: &AppHarness) -> ShapeStyle {
    let document = harness.state().editor.document.as_ref().unwrap();
    let LayerKind::Shape(shape) = &document.layers().last().unwrap().kind else {
        panic!("expected a shape");
    };
    shape.style
}

/// The demo canvas is shown at full size, with its corner at (70, 110).
fn on_screen(x: f32, y: f32) -> Pos2 {
    pos2(70.0 + x, 110.0 + y)
}

#[test]
fn shapes_need_an_image_first() {
    let mut harness = app(false);
    harness.key_press(Key::S);
    harness.run();
    assert_eq!(harness.state().editor.tool, Tool::Select);
}

#[test]
fn the_shape_tool_draws_shapes_until_it_is_left() {
    let mut harness = app(true);
    harness.get_by_label("Add shapes (S)").click();
    harness.run();
    assert_eq!(harness.state().editor.tool, Tool::Shape);
    harness.hover_at(on_screen(60.0, 100.0));
    harness.run();
    assert_eq!(cursor(&harness), CursorIcon::Crosshair);

    harness.get_by_label("Star").click();
    harness.run();
    drag(
        &mut harness,
        on_screen(60.0, 100.0),
        on_screen(160.0, 180.0),
    );
    assert_eq!(layer_count(&harness), 4);
    assert_eq!(selected_name(&harness).as_deref(), Some("Star"));
    assert_eq!(top_shape(&harness).kind, ShapeKind::Star);
    let drawn = Rect::from_min_max(pos2(60.0, 100.0), pos2(160.0, 180.0));
    assert_eq!(top_layer_rect(&harness), drawn);

    // The tool moves and resizes the new shape, and draws everywhere else.
    drag(
        &mut harness,
        on_screen(110.0, 140.0),
        on_screen(120.0, 150.0),
    );
    let moved = drawn.translate(Vec2::splat(10.0));
    assert_eq!(top_layer_rect(&harness), moved);
    drag(
        &mut harness,
        on_screen(170.0, 190.0),
        on_screen(150.0, 210.0),
    );
    let resized = Rect::from_min_max(moved.min, pos2(150.0, 210.0));
    assert_eq!(top_layer_rect(&harness), resized);
    assert_eq!(layer_count(&harness), 4);
    drag(&mut harness, on_screen(200.0, 60.0), on_screen(230.0, 90.0));
    assert_eq!(selected_name(&harness).as_deref(), Some("Star 2"));

    // Drawing is one step each.
    undo(&mut harness);
    assert_eq!(layer_count(&harness), 4);
    redo(&mut harness);
    assert_eq!(layer_count(&harness), 5);

    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(harness.state().editor.tool, Tool::Select);
    drag(&mut harness, on_screen(20.0, 90.0), on_screen(30.0, 95.0));
    assert_eq!(layer_count(&harness), 5);
}

#[test]
fn a_click_adds_a_small_shape_and_the_toolbar_changes_it() {
    let mut harness = app(true);
    harness.key_press(Key::S);
    harness.run();
    click(&mut harness, on_screen(100.0, 150.0));
    let rect = Rect::from_center_size(pos2(100.0, 150.0), Vec2::splat(44.0));
    assert_eq!(top_layer_rect(&harness), rect);
    assert_eq!(selected_name(&harness).as_deref(), Some("Circle"));
    // Another click on it adds nothing.
    click(&mut harness, on_screen(100.0, 150.0));
    assert_eq!(layer_count(&harness), 4);

    harness.get_by_label("Triangle").click();
    harness.run();
    assert_eq!(selected_name(&harness).as_deref(), Some("Triangle"));
    assert_eq!(top_shape(&harness).kind, ShapeKind::Triangle);
    assert_eq!(top_layer_rect(&harness), rect);

    // The click that closes the color picker adds nothing.
    harness.get_by_label("Fill color").click();
    harness.run();
    harness.get_by_label("Hex code").click();
    harness.run_steps(4);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    type_text(&mut harness, "FF0000");
    harness.run_steps(4);
    assert_eq!(top_shape(&harness).fill, Color32::RED);
    click(&mut harness, on_screen(20.0, 280.0));
    assert_eq!(layer_count(&harness), 4);

    // The next shape looks the same.
    click(&mut harness, on_screen(200.0, 220.0));
    assert_eq!(layer_count(&harness), 5);
    assert_eq!(selected_name(&harness).as_deref(), Some("Triangle 2"));
    assert_eq!(top_shape(&harness).fill, Color32::RED);
}

/// Types a number in the toolbar's field at `x`, in the design's toolbar for shapes.
fn type_in_shape_toolbar(harness: &mut AppHarness, x: f32, number: &str) {
    // The toolbar is 310 wide, in the middle of the window.
    click(harness, pos2(95.0 + x, 70.0));
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    type_text(harness, number);
    harness.key_press(Key::Enter);
    harness.run_steps(4);
}

#[test]
fn the_outline_width_and_opacity_of_shapes_can_be_set() {
    let width_and_opacity = |harness: &AppHarness| {
        let document = document(harness);
        let layer = document.layers().last().unwrap();
        let LayerKind::Shape(shape) = &layer.kind else {
            panic!("expected a shape");
        };
        (shape.outline_width, layer.opacity)
    };
    let mut harness = app(true);
    harness.key_press(Key::S);
    harness.run();
    // Before there is a shape, they are for the first one.
    type_in_shape_toolbar(&mut harness, 230.0, "5");
    click(&mut harness, on_screen(60.0, 150.0));
    assert_eq!(width_and_opacity(&harness), (5.0, 100.0));

    type_in_shape_toolbar(&mut harness, 230.0, "0");
    type_in_shape_toolbar(&mut harness, 285.0, "40");
    assert_eq!(width_and_opacity(&harness), (0.0, 40.0));
    undo(&mut harness);
    assert_eq!(width_and_opacity(&harness), (0.0, 100.0));
    redo(&mut harness);

    click(&mut harness, on_screen(200.0, 150.0));
    assert_eq!(layer_count(&harness), 5);
    assert_eq!(width_and_opacity(&harness), (0.0, 40.0));
}

#[test]
fn shift_draws_and_resizes_evenly() {
    let mut harness = app(true);
    harness.key_press(Key::S);
    harness.run();
    let shift_drag = |harness: &mut AppHarness, from, to| {
        harness.event(Event::ModifiersChanged(Modifiers::SHIFT));
        drag(harness, from, to);
        harness.event(Event::ModifiersChanged(Modifiers::NONE));
        harness.run();
    };
    shift_drag(
        &mut harness,
        on_screen(60.0, 100.0),
        on_screen(120.0, 130.0),
    );
    let rect = Rect::from_min_size(pos2(60.0, 100.0), Vec2::splat(60.0));
    assert_eq!(top_layer_rect(&harness), rect);
    shift_drag(
        &mut harness,
        on_screen(120.0, 160.0),
        on_screen(150.0, 190.0),
    );
    let size = top_layer_rect(&harness).size();
    assert!((size - Vec2::splat(90.0)).length() < 0.01, "{size:?}");
}

/// Writes the shape tool to `target/screens`, to compare it with the design.
#[test]
#[ignore = "needs a graphics driver"]
fn render_shapes() {
    let mut harness = app(true);
    harness.key_press(Key::S);
    harness.run();
    drag(
        &mut harness,
        on_screen(210.0, 80.0),
        on_screen(254.0, 124.0),
    );
    harness.remove_cursor();
    harness.run();
    std::fs::create_dir_all("target/screens").unwrap();
    let image = harness.render().unwrap();
    image.save("target/screens/shape-tool.png").unwrap();

    // Every shape, as drawn, flat, high, small, turned, and see-through.
    let mut document = Document::new(Vec2::new(620.0, 440.0));
    let kinds = [
        ShapeKind::Circle,
        ShapeKind::Rectangle,
        ShapeKind::Triangle,
        ShapeKind::Star,
    ];
    for (row, kind) in kinds.into_iter().enumerate() {
        let style = ShapeStyle {
            kind,
            ..Default::default()
        };
        let top = 10.0 + 108.0 * row as f32;
        for (left, size, rotation, opacity) in [
            (10.0, Vec2::new(100.0, 100.0), 0.0, 100.0),
            (120.0, Vec2::new(150.0, 30.0), 0.0, 100.0),
            (280.0, Vec2::new(30.0, 100.0), 0.0, 100.0),
            (330.0, Vec2::new(12.0, 12.0), 0.0, 100.0),
            (370.0, Vec2::new(90.0, 60.0), 30.0, 100.0),
            (490.0, Vec2::new(100.0, 100.0), 0.0, 40.0),
        ] {
            let id = document.add_shape(style, Rect::from_min_size(pos2(left, top), size));
            let layer = document.layer_mut(id).unwrap();
            layer.rotation = rotation;
            layer.opacity = opacity;
        }
    }
    let image = Snapshot::new(&harness.ctx, &document).render().unwrap();
    image.save("target/screens/shapes.png").unwrap();
}

fn top_layer_rect(harness: &AppHarness) -> Rect {
    let document = harness.state().editor.document.as_ref().unwrap();
    document.layers().last().unwrap().rect
}

fn set_text(harness: &mut AppHarness, new: &str) {
    let document = harness.state_mut().editor.document.as_mut().unwrap();
    let id = document.layers().last().unwrap().id;
    let LayerKind::Text(text) = &mut document.layer_mut(id).unwrap().kind else {
        panic!("the demo's top layer is text");
    };
    text.text = new.to_owned();
    harness.run();
}

#[test]
fn a_text_box_is_as_high_as_its_text() {
    let mut harness = app(true);
    let one_line = top_layer_rect(&harness);

    set_text(&mut harness, "One\nTwo");
    let two_lines = top_layer_rect(&harness);
    let line = two_lines.height() - one_line.height();
    assert!(line > 15.0, "{two_lines:?}");
    assert_eq!(two_lines.min, one_line.min);
    assert_eq!(two_lines.width(), one_line.width());

    // An empty last line counts, and so do lines that wrap.
    set_text(&mut harness, "One\nTwo\n");
    let height = top_layer_rect(&harness).height();
    assert!((height - one_line.height() - 2.0 * line).abs() < 1.5);
    set_text(&mut harness, &"When it works ".repeat(6));
    let wrapped = top_layer_rect(&harness);
    assert!(wrapped.height() > one_line.height() + 1.5 * line);

    // Zooming in keeps the box the same, apart from rounding to pixels.
    harness.set_size(Vec2::new(1100.0, 750.0));
    harness.run();
    let zoomed = top_layer_rect(&harness);
    assert_eq!(zoomed.min, wrapped.min);
    assert!((zoomed.height() - wrapped.height()).abs() < 3.0);

    set_text(&mut harness, "One");
    assert_eq!(top_layer_rect(&harness), one_line);
}

#[test]
fn a_text_box_grows_and_shrinks_while_typing() {
    let mut harness = app(true);
    harness.key_press(Key::T);
    harness.run();
    click(&mut harness, pos2(205.0, 260.0));
    let one_line = top_layer_rect(&harness);
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    let two_lines = top_layer_rect(&harness);
    assert!(two_lines.height() > one_line.height() + 15.0);
    assert_eq!(two_lines.top(), one_line.top());
    harness.key_press(Key::Backspace);
    harness.run_steps(4);
    assert_eq!(top_layer_rect(&harness).height(), one_line.height());
}

fn top_text(harness: &AppHarness) -> castiel::editor::Layer {
    document(harness).layers().last().unwrap().clone()
}

fn text_and_size(harness: &AppHarness) -> (String, f32) {
    match top_text(harness).kind {
        LayerKind::Text(text) => (text.text, text.size),
        _ => panic!("expected text"),
    }
}

fn double_click(harness: &mut AppHarness, pos: Pos2) {
    harness.hover_at(pos);
    // Each step takes a quarter of a second. Don't count earlier clicks.
    let slow =
        |options: &mut eframe::egui::Options| options.input_options.max_double_click_delay = 2.0;
    harness.ctx.options_mut(slow);
    harness.run_steps(30);
    for _ in 0..2 {
        harness.drag_at(pos);
        harness.step();
        harness.drop_at(pos);
        harness.step();
    }
    harness.run_steps(4);
}

/// Adds a text box and leaves it selected, without typing.
fn add_text(harness: &mut AppHarness, at: Pos2) {
    harness.key_press(Key::T);
    harness.run();
    click(harness, at);
    harness.key_press(Key::Escape);
    harness.run_steps(4);
}

#[test]
fn a_new_text_box_fits_its_text_which_typing_replaces() {
    let mut harness = app(true);
    harness.key_press(Key::T);
    harness.run();
    click(&mut harness, pos2(205.0, 260.0));
    assert_eq!(text_and_size(&harness).0, "Text");
    let new = top_layer_rect(&harness);
    assert!(new.width() < 90.0 && new.width() > 30.0, "{new:?}");

    harness.event(Event::Text("Hi there you".to_owned()));
    harness.run_steps(4);
    assert_eq!(text_and_size(&harness).0, "Hi there you");
    let typed = top_layer_rect(&harness);
    assert!(typed.width() > new.width() + 20.0);
    assert!((typed.center().x - new.center().x).abs() < 0.01);
    assert_eq!(typed.height(), new.height());

    // Long text wraps before it is wider than the canvas.
    harness.event(Event::Text(" and everyone else as well".to_owned()));
    harness.run_steps(4);
    let wrapped = top_layer_rect(&harness);
    assert!(wrapped.width() < 238.0, "{wrapped:?}");
    assert!(wrapped.height() > new.height() + 15.0);

    // Typing in it again starts without a selection.
    harness.key_press(Key::Escape);
    harness.run_steps(4);
    let before = text_and_size(&harness).0;
    let center = pos2(70.0, 110.0) + wrapped.center().to_vec2();
    double_click(&mut harness, center);
    harness.event(Event::Text("!".to_owned()));
    harness.run_steps(4);
    assert_eq!(text_and_size(&harness).0.len(), before.len() + 1);
}

#[test]
fn pulling_a_text_box_keeps_the_font_size() {
    let mut harness = app(true);
    add_text(&mut harness, pos2(205.0, 260.0));
    let size = text_and_size(&harness).1;
    let on_screen = |rect: Rect| rect.translate(Vec2::new(70.0, 110.0));

    // A corner, then each side.
    for (side, offset) in [
        (Vec2::new(1.0, 1.0), Vec2::new(40.0, 30.0)),
        (Vec2::new(1.0, 0.0), Vec2::new(20.0, 9.0)),
        (Vec2::new(-1.0, 0.0), Vec2::new(-20.0, 9.0)),
        (Vec2::new(0.0, 1.0), Vec2::new(9.0, 20.0)),
        (Vec2::new(0.0, -1.0), Vec2::new(9.0, -20.0)),
    ] {
        let before = top_layer_rect(&harness);
        let shown = on_screen(before);
        let from = shown.center() + side * shown.size() / 2.0;
        drag(&mut harness, from, from + offset);
        let after = top_layer_rect(&harness);
        let grown = after.size() - before.size() - side * offset;
        assert!(grown.length() < 0.1, "{side:?} {before:?} {after:?}");
        assert_eq!(text_and_size(&harness).1, size);
    }

    // It keeps its size for other text, but never gets smaller than the text needs.
    let large = top_layer_rect(&harness);
    set_text(&mut harness, "I");
    assert_eq!(top_layer_rect(&harness), large);
    set_text(&mut harness, "One two");
    let corner = on_screen(large).max;
    drag(&mut harness, corner, corner - Vec2::new(90.0, 85.0));
    let small = top_layer_rect(&harness);
    assert!(small.height() > 38.0 && small.width() < large.width() - 80.0);
    assert!(small.min.distance(large.min) < 0.1);
    undo(&mut harness);
    assert_eq!(top_layer_rect(&harness), large);
}

#[test]
fn a_text_box_can_be_rotated_while_zoomed_in() {
    let mut harness = app(true);
    add_text(&mut harness, pos2(205.0, 260.0));
    let before = top_text(&harness);
    scroll(&mut harness, pos2(205.0, 260.0), 3.0);
    let canvas = shown_canvas(&harness);
    let scale = canvas.width() / 270.0;
    let screen = |point: Pos2| canvas.min + point.to_vec2() * scale;
    let center = screen(before.rect.center());

    // The round handle above the box, moved to the right of it.
    let up = before.rect.height() / 2.0 * scale + 22.0;
    drag(&mut harness, center - Vec2::Y * up, center + Vec2::X * up);
    let turned = top_text(&harness);
    assert!((turned.rotation - 90.0).abs() < 0.5, "{}", turned.rotation);
    assert_eq!(turned.rect, before.rect);

    // Its right side is at the bottom now.
    let bottom = center + Vec2::Y * before.rect.width() / 2.0 * scale;
    drag(&mut harness, bottom, bottom + Vec2::Y * 20.0 * scale);
    let pulled = top_text(&harness);
    let grown = pulled.rect.width() - before.rect.width();
    assert!((grown - 20.0).abs() < 0.2, "{grown}");
    assert_eq!(pulled.rect.height(), before.rect.height());
    // The other end stays.
    assert!(pulled.corners()[0].distance(turned.corners()[0]) < 0.1);
    harness.get_by_label("Font");
}

#[test]
fn a_box_with_more_lines_aligns_by_its_full_height() {
    let mut harness = app(true);
    set_text(&mut harness, "One\nTwo\nThree");
    harness.get_by_label("More alignments").click();
    harness.run();
    harness.get_by_label("Align bottom").click();
    harness.run();
    let rect = top_layer_rect(&harness);
    assert!(rect.height() > 70.0);
    assert!((rect.bottom() - 300.0).abs() < 0.01, "{rect:?}");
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

fn undo(harness: &mut AppHarness) {
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run_steps(4);
}

fn redo(harness: &mut AppHarness) {
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    harness.run_steps(4);
}

fn document(harness: &AppHarness) -> Document {
    harness.state().editor.document.clone().unwrap()
}

#[test]
fn undo_and_redo_restore_the_exact_document() {
    let mut harness = app(true);
    let mut versions = vec![document(&harness)];

    // A whole drag, holding an arrow key, and each click are one step each.
    drag(&mut harness, pos2(205.0, 377.0), pos2(205.0, 337.0));
    versions.push(document(&harness));
    for repeat in [false, true, true] {
        harness.event(Event::Key {
            key: Key::ArrowRight,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: Modifiers::NONE,
        });
        harness.step();
    }
    harness.key_up(Key::ArrowRight);
    harness.run();
    assert_eq!(top_layer_position(&harness), pos2(19.0, 208.0));
    versions.push(document(&harness));
    harness.get_by_label("Bold").click();
    harness.run();
    versions.push(document(&harness));
    harness.get_by_label("Hide Text 1").click();
    harness.run();
    versions.push(document(&harness));
    harness.key_press(Key::Delete);
    harness.run();
    versions.push(document(&harness));
    assert_eq!(selected_name(&harness), None);

    for version in versions.iter().rev().skip(1) {
        undo(&mut harness);
        assert_eq!(document(&harness), *version);
        assert_eq!(selected_name(&harness).as_deref(), Some("Text 2"));
    }
    undo(&mut harness);
    assert_eq!(document(&harness), versions[0]);

    for version in &versions[1..] {
        redo(&mut harness);
        assert_eq!(document(&harness), *version);
    }
    redo(&mut harness);
    assert_eq!(document(&harness), versions[5]);

    // Ctrl+Y also redoes.
    undo(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Y);
    harness.run();
    assert_eq!(document(&harness), versions[5]);
}

#[test]
fn typing_is_one_step_and_the_text_field_has_its_own_undo() {
    let mut harness = app(true);
    let before = document(&harness);
    harness.key_press(Key::T);
    harness.run();
    click(&mut harness, pos2(205.0, 260.0));
    harness.event(Event::Text("!".to_owned()));
    harness.run_steps(4);
    // While typing, this does not take the layer away.
    undo(&mut harness);
    assert_eq!(layer_count(&harness), 4);
    harness.event(Event::Text("?".to_owned()));
    harness.run_steps(4);
    harness.key_press(Key::Escape);
    harness.run_steps(4);
    let typed = document(&harness);

    undo(&mut harness);
    assert_eq!(document(&harness), before);
    redo(&mut harness);
    assert_eq!(document(&harness), typed);
}

#[test]
fn resizing_the_window_is_no_step() {
    let mut harness = app(true);
    set_text(&mut harness, "One\nTwo");
    harness.set_size(Vec2::new(1100.0, 750.0));
    harness.run();
    harness.set_size(Vec2::new(830.0, 610.0));
    harness.run();
    undo(&mut harness);
    let document = document(&harness);
    let LayerKind::Text(text) = &document.layers()[2].kind else {
        panic!("the demo's top layer is text");
    };
    assert_eq!(text.text, "On the first try");
    // Fitting the text again after undo keeps what can be redone.
    redo(&mut harness);
    assert!(top_layer_rect(&harness).height() > 50.0);
}

#[test]
fn undo_waits_until_a_drag_ends() {
    let mut harness = app(true);
    let before = document(&harness);
    harness.hover_at(pos2(205.0, 377.0));
    harness.step();
    harness.drag_at(pos2(205.0, 377.0));
    harness.step();
    harness.hover_at(pos2(205.0, 337.0));
    harness.step();
    let moved = top_layer_position(&harness);
    assert_ne!(moved, before.layers()[2].rect.min);
    undo(&mut harness);
    assert_eq!(top_layer_position(&harness), moved);
    harness.drop_at(pos2(205.0, 337.0));
    harness.run();
    undo(&mut harness);
    assert_eq!(document(&harness), before);
}

#[test]
fn letters_pick_the_tools_except_while_typing() {
    let mut harness = app(true);
    for (key, tool) in [
        (Key::R, Tool::Resize),
        (Key::V, Tool::Select),
        (Key::T, Tool::Text),
        (Key::R, Tool::Resize),
        (Key::T, Tool::Text),
    ] {
        harness.key_press(key);
        harness.run();
        assert_eq!(harness.state().editor.tool, tool);
    }
    click(&mut harness, pos2(205.0, 260.0));
    harness.key_press(Key::R);
    harness.run_steps(4);
    assert_eq!(harness.state().editor.tool, Tool::Select);

    // Pasting with Ctrl+V picks no tool.
    harness.key_press(Key::Escape);
    harness.run_steps(4);
    harness.key_press(Key::R);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::V);
    harness.run();
    assert_eq!(harness.state().editor.tool, Tool::Resize);
}

/// Where the top layer is on the canvas. The demo starts with it selected.
fn top_layer_position(harness: &AppHarness) -> Pos2 {
    let document = harness.state().editor.document.as_ref().unwrap();
    document.layers().last().unwrap().rect.min
}

#[test]
fn arrow_keys_move_the_selected_layer() {
    let mut harness = app(true);
    // In a larger window the meme is zoomed in, but the steps stay canvas pixels.
    harness.set_size(Vec2::new(1100.0, 750.0));
    harness.run();
    assert_eq!(top_layer_position(&harness), pos2(16.0, 248.0));

    for (key, modifiers, expected) in [
        (Key::ArrowRight, Modifiers::NONE, pos2(17.0, 248.0)),
        (Key::ArrowDown, Modifiers::NONE, pos2(17.0, 249.0)),
        (Key::ArrowLeft, Modifiers::NONE, pos2(16.0, 249.0)),
        (Key::ArrowUp, Modifiers::NONE, pos2(16.0, 248.0)),
        (Key::ArrowRight, Modifiers::SHIFT, pos2(26.0, 248.0)),
        (Key::ArrowDown, Modifiers::SHIFT, pos2(26.0, 258.0)),
        (Key::ArrowLeft, Modifiers::SHIFT, pos2(16.0, 258.0)),
        (Key::ArrowUp, Modifiers::SHIFT, pos2(16.0, 248.0)),
        (Key::ArrowUp, Modifiers::COMMAND, pos2(16.0, 248.0)),
    ] {
        harness.key_press_modifiers(modifiers, key);
        harness.run();
        assert_eq!(
            top_layer_position(&harness),
            expected,
            "{modifiers:?} {key:?}"
        );
    }
}

#[test]
fn arrow_keys_do_not_move_locked_or_hidden_layers() {
    let mut harness = app(true);
    let before = top_layer_position(&harness);
    right_click(&mut harness, pos2(205.0, 377.0));
    harness.get_by_label("Lock").click();
    harness.run();
    harness.key_press(Key::ArrowUp);
    harness.run();
    assert_eq!(top_layer_position(&harness), before);

    let mut harness = app(true);
    harness.get_by_label("Hide Text 2").click();
    harness.run();
    harness.key_press(Key::ArrowUp);
    harness.run();
    assert_eq!(top_layer_position(&harness), before);
}

#[test]
fn arrow_keys_do_not_move_the_layer_while_typing() {
    let mut harness = app(true);
    harness.key_press(Key::T);
    harness.run();
    click(&mut harness, pos2(205.0, 260.0));
    let before = top_layer_position(&harness);
    harness.key_press(Key::ArrowLeft);
    harness.key_press_modifiers(Modifiers::SHIFT, Key::ArrowLeft);
    harness.run_steps(4);
    assert_eq!(top_layer_position(&harness), before);

    // Once the typing ends, they move the layer again.
    harness.key_press(Key::Escape);
    harness.run_steps(4);
    harness.key_press(Key::ArrowLeft);
    harness.run();
    assert_eq!(top_layer_position(&harness), before - Vec2::X);

    open_outline_picker(&mut harness);
    let field = harness.get_by_label("Hex code").rect().center();
    click(&mut harness, field);
    harness.key_press(Key::ArrowLeft);
    harness.run_steps(4);
    assert_eq!(top_layer_position(&harness), before - Vec2::X);
}

#[test]
fn a_handle_resizes_the_selected_layer() {
    let mut harness = app(true);
    harness.get_by_label("Image").click();
    harness.run();
    drag(&mut harness, pos2(340.0, 410.0), pos2(205.0, 260.0));
    let rect = document(&harness).layers()[0].rect;
    let expected = Rect::from_min_size(Pos2::ZERO, Vec2::new(135.0, 150.0));
    assert!(rect.max.distance(expected.max) < 1.0, "{rect:?}");
    assert!(rect.min.distance(expected.min) < 0.01, "{rect:?}");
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
fn the_update_dialog_blocks_the_editor_until_it_is_closed() {
    let mut harness = app(true);
    harness.state_mut().updater.demo();
    harness.run();
    harness.get_by_label("Update available: 1.1.0");
    harness.key_press(Key::T);
    harness.key_press(Key::Delete);
    click(&mut harness, pos2(205.0, 480.0));
    assert_eq!(harness.state().editor.tool, Tool::Select);
    assert_eq!(layer_count(&harness), 3);
    assert_eq!(selected_name(&harness).as_deref(), Some("Text 2"));
    assert!(harness.state().updater.is_open());

    harness.key_press(Key::Escape);
    harness.run();
    assert!(!harness.state().updater.is_open());
    harness.key_press(Key::Delete);
    harness.run();
    assert_eq!(layer_count(&harness), 2);
}

/// An app that can hide its window, unlike the one in the other tests.
fn floating_app() -> AppHarness {
    let mut harness = Harness::builder()
        .with_size(castiel::app::WINDOW_SIZE)
        .with_max_steps(20)
        .build_eframe(|cc| {
            let mut app = App::without_window(true, Some(Background::for_tests()));
            app.open(&cc.egui_ctx);
            app
        });
    harness.run();
    harness
}

#[test]
fn dragging_the_expander_resizes_the_window() {
    let mut harness = app(true);
    let commands = |harness: &AppHarness| {
        let window = &harness.output().viewport_output[&ViewportId::ROOT];
        window.commands.clone()
    };
    // The inner end of the grip, which the edges of the window don't reach.
    let grip = pos2(494.0, 488.0);
    harness.hover_at(grip);
    harness.run();
    assert_eq!(cursor(&harness), CursorIcon::ResizeNwSe);
    harness.drag_at(grip);
    harness.step();
    let resize = ViewportCommand::BeginResize(ResizeDirection::SouthEast);
    assert_eq!(commands(&harness), [resize]);
    harness.drop_at(grip);
    harness.run();

    // The other page doesn't have it.
    harness.get_by_label("Browse").click();
    harness.run();
    harness.hover_at(grip);
    harness.run();
    assert_eq!(cursor(&harness), CursorIcon::Default);
}

#[test]
fn escape_hides_the_window_unless_something_else_needs_it() {
    let mut harness = floating_app();
    // The text tool, typing, a menu and the update dialog come first.
    harness.key_press(Key::T);
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!harness.state().is_hidden());

    harness.key_press(Key::T);
    harness.run();
    click(&mut harness, pos2(205.0, 260.0));
    harness.key_press(Key::Escape);
    harness.run_steps(4);
    assert!(!harness.state().is_hidden());

    open_outline_picker(&mut harness);
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_label("Hex code").is_none());
    assert!(!harness.state().is_hidden());

    harness.state_mut().updater.demo();
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!harness.state().updater.is_open());
    assert!(!harness.state().is_hidden());

    harness.key_press(Key::Escape);
    harness.step();
    assert!(harness.state().is_hidden());

    // A new window shows the same meme.
    let layers = layer_count(&harness);
    let ctx = harness.ctx.clone();
    harness.state_mut().open(&ctx);
    harness.run();
    assert!(!harness.state().is_hidden());
    assert_eq!(layer_count(&harness), layers);
}

fn set_focus(harness: &mut AppHarness, focused: bool) {
    let viewports = &mut harness.input_mut().viewports;
    let window = viewports.entry(ViewportId::ROOT).or_default();
    window.focused = Some(focused);
    harness.run_steps(20);
}

#[test]
fn losing_the_focus_hides_the_window() {
    let mut harness = floating_app();
    // Not before the window had the focus.
    set_focus(&mut harness, false);
    assert!(!harness.state().is_hidden());
    set_focus(&mut harness, true);
    assert!(!harness.state().is_hidden());
    set_focus(&mut harness, false);
    assert!(harness.state().is_hidden());
}

#[test]
fn a_pinned_window_stays_open_without_the_focus() {
    let mut harness = floating_app();
    let level = |harness: &AppHarness| {
        let window = &harness.output().viewport_output[&ViewportId::ROOT];
        let mut commands = window.commands.iter();
        commands.find_map(|command| match command {
            ViewportCommand::WindowLevel(level) => Some(*level),
            _ => None,
        })
    };
    set_focus(&mut harness, true);
    harness.get_by_label("Pin window").click();
    harness.step();
    assert_eq!(level(&harness), Some(WindowLevel::AlwaysOnTop));
    set_focus(&mut harness, false);
    assert!(!harness.state().is_hidden());

    // Esc still hides it, and it is still pinned when it opens again.
    set_focus(&mut harness, true);
    harness.key_press(Key::Escape);
    harness.step();
    assert!(harness.state().is_hidden());
    let ctx = harness.ctx.clone();
    harness.state_mut().open(&ctx);
    set_focus(&mut harness, true);
    set_focus(&mut harness, false);
    assert!(!harness.state().is_hidden());

    set_focus(&mut harness, true);
    harness.get_by_label("Pin window").click();
    harness.step();
    assert_eq!(level(&harness), Some(WindowLevel::Normal));
    set_focus(&mut harness, true);
    assert!(!harness.state().is_hidden());
    set_focus(&mut harness, false);
    assert!(harness.state().is_hidden());
}

#[test]
fn escape_and_the_gear_close_the_settings_without_saving() {
    let mut harness = app(false);
    for by_key in [true, false] {
        harness.get_by_label("Settings").click();
        harness.run();
        harness.get_by_label("Save");
        if by_key {
            harness.key_press(Key::Escape);
        } else {
            harness.get_by_label("Settings").click();
        }
        harness.run();
        assert!(harness.query_by_label("Save").is_none());
    }
}

#[test]
fn the_shortcut_is_off_until_it_is_turned_on_and_can_be_recorded() {
    let mut harness = app(false);
    assert_eq!(harness.state().settings.shortcuts.active(), None);
    harness.get_by_label("Settings").click();
    harness.run();
    harness.get_by_label("Editor").click();
    harness.run_steps(30);
    // Recording needs the switch to be on.
    harness.get_by_label("Record shortcut").click();
    harness.run_steps(2);
    harness.key_press_modifiers(Modifiers::CTRL | Modifiers::SHIFT, Key::K);
    harness.run_steps(2);
    harness.get_by_label("Shortcuts").click();
    harness.run_steps(2);
    harness.get_by_label("Record shortcut").click();
    harness.run_steps(2);
    // Esc only stops recording, and a key without Ctrl or Alt is ignored.
    harness.key_press(Key::Escape);
    harness.run_steps(2);
    harness.get_by_label("Record shortcut").click();
    harness.run_steps(2);
    harness.key_press(Key::J);
    harness.run_steps(2);
    harness.key_press_modifiers(Modifiers::ALT | Modifiers::SHIFT, Key::J);
    harness.run_steps(2);
    harness.key_press_modifiers(Modifiers::ALT, Key::L);
    harness.run_steps(2);
    assert_eq!(harness.state().settings.shortcuts.active(), None);
    harness.get_by_label("Save").click();
    harness.run();
    let shortcut = harness.state().settings.shortcuts.active().unwrap();
    assert_eq!(shortcut.to_string(), "Alt + Shift + J");
}

fn outline(harness: &AppHarness) -> Color32 {
    let editor = &harness.state().editor;
    let layer = editor.document.as_ref().unwrap().layers().last().unwrap();
    match &layer.kind {
        LayerKind::Text(text) => text.outline,
        _ => panic!("the demo's top layer is text"),
    }
}

fn open_outline_picker(harness: &mut AppHarness) {
    harness.get_by_label("Outline color").click();
    harness.run();
}

#[test]
fn the_color_picker_sets_colors_by_hex_code() {
    let mut harness = app(true);
    open_outline_picker(&mut harness);
    let field = harness.get_by_label("Hex code").rect().center();

    // A pasted code replaces the old one, and applies right away.
    click(&mut harness, field);
    harness.event(Event::Paste("#ff8000".to_owned()));
    harness.run_steps(2);
    assert_eq!(outline(&harness), Color32::from_rgb(0xFF, 0x80, 0));

    // Incomplete codes change nothing.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run_steps(2);
    harness.event(Event::Text("0f".to_owned()));
    harness.run_steps(2);
    assert_eq!(outline(&harness), Color32::from_rgb(0xFF, 0x80, 0));

    // The short form works too, also when the click that closes the picker deselects the layer.
    harness.event(Event::Text("8".to_owned()));
    harness.run_steps(2);
    click(&mut harness, pos2(80.0, 440.0));
    assert_eq!(outline(&harness), Color32::from_rgb(0, 0xFF, 0x88));
    assert!(harness.query_by_label("Hex code").is_none());
}

#[test]
fn the_color_picker_sliders_keep_the_hue() {
    let mut harness = app(true);
    open_outline_picker(&mut harness);
    let area = harness.get_by_label("Saturation and brightness").rect();
    let hue = harness.get_by_label("Hue").rect();

    // Black has no hue of its own, but the slider stays where it was put.
    click(&mut harness, area.left_bottom() + Vec2::new(1.0, -0.5));
    assert!(outline(&harness).r() <= 1, "{:?}", outline(&harness));
    click(&mut harness, hue.center());
    drag(
        &mut harness,
        area.center(),
        area.right_top() + Vec2::new(40.0, -40.0),
    );
    assert_eq!(outline(&harness), Color32::from_rgb(0, 0xFF, 0xFF));
}

fn text_align(harness: &AppHarness) -> TextAlign {
    let editor = &harness.state().editor;
    let layer = editor.document.as_ref().unwrap().layers().last().unwrap();
    match &layer.kind {
        LayerKind::Text(text) => text.align,
        _ => panic!("the demo's top layer is text"),
    }
}

#[test]
fn the_text_can_be_aligned_in_its_box() {
    let mut harness = app(true);
    let position = top_layer_position(&harness);
    assert_eq!(text_align(&harness), TextAlign::Center);
    // The button starts as center, then shows what was used last.
    harness.get_by_label("Center text");
    for (label, expected) in [
        ("Align text left", TextAlign::Left),
        ("Align text right", TextAlign::Right),
        ("Justify text", TextAlign::Justify),
        ("Center text", TextAlign::Center),
        ("Justify text", TextAlign::Justify),
    ] {
        assert!(harness.query_by_label(label).is_none());
        harness.get_by_label("More text alignments").click();
        harness.run();
        harness.get_by_label(label).click();
        harness.run();
        assert_eq!(text_align(&harness), expected);
        harness.get_by_label(label);
    }
    assert_eq!(top_layer_position(&harness), position);

    // It applies the last alignment to other layers too.
    harness.get_by_label("Text 1").click();
    harness.run();
    harness.get_by_label("Justify text").click();
    harness.run();
    let document = harness.state().editor.document.as_ref().unwrap();
    let LayerKind::Text(text) = &document.layers()[1].kind else {
        panic!("expected text");
    };
    assert_eq!(text.align, TextAlign::Justify);
}

#[test]
fn text_boxes_can_be_aligned_with_the_canvas() {
    // The box is 238 by 38 on a canvas of 270 by 300.
    let mut harness = app(true);
    for (label, expected) in [
        ("Align left", pos2(0.0, 248.0)),
        ("Align right", pos2(32.0, 248.0)),
        ("Align center", pos2(16.0, 248.0)),
        ("Align top", pos2(16.0, 0.0)),
        ("Align middle", pos2(16.0, 131.0)),
        ("Align bottom", pos2(16.0, 262.0)),
    ] {
        assert!(harness.query_by_label(label).is_none());
        harness.get_by_label("More alignments").click();
        harness.run();
        harness.get_by_label(label).click();
        harness.run();
        assert_eq!(top_layer_position(&harness), expected, "{label}");
    }

    // The button repeats the last alignment.
    harness.key_press(Key::ArrowUp);
    harness.run();
    harness.get_by_label("Align bottom").click();
    harness.run();
    assert_eq!(top_layer_position(&harness), pos2(16.0, 262.0));

    // The image's buttons count as well.
    harness.get_by_label("Image").click();
    harness.run();
    harness.get_by_label("Align top").click();
    harness.run();
    harness.get_by_label("Text 2").click();
    harness.run();
    harness.get_by_label("Align top").click();
    harness.run();
    assert_eq!(top_layer_position(&harness), pos2(16.0, 0.0));
}

#[test]
fn saved_settings_are_used_by_the_next_start() {
    let folder = std::env::temp_dir().join(format!("castiel-start-{}", std::process::id()));
    let start = || {
        let file = SettingsFile::in_folder(&folder);
        let mut harness = Harness::builder()
            .with_size(castiel::app::WINDOW_SIZE)
            .with_max_steps(20)
            .build_eframe(|cc| {
                let mut app = App::without_window(false, None);
                app.load_settings(Some(file));
                app.open(&cc.egui_ctx);
                app
            });
        harness.run();
        harness
    };
    let mut harness = start();
    // Nothing is written before something is saved.
    assert!(!folder.exists());
    harness.get_by_label("Settings").click();
    harness.run();
    for (setting, value) in [("Change theme", "Dark"), ("UI scale", "Small")] {
        harness.get_by_label(setting).click();
        harness.run();
        harness.get_by_label(value).click();
        harness.run();
    }
    harness.get_by_label("Save").click();
    harness.run();

    let harness = start();
    let app = harness.state();
    assert_eq!(app.settings.theme, ThemeChoice::Dark);
    assert_eq!(app.window_size, app.min_window_size());
    assert_eq!(harness.ctx.zoom_factor(), 0.85);
    std::fs::remove_dir_all(&folder).unwrap();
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

#[test]
fn copy_and_export_need_an_image_first() {
    for label in ["Copy", "Export"] {
        let mut harness = app(false);
        harness.get_by_label(label).click();
        harness.run_steps(3);
        assert!(shows(&harness, "Add an image first"), "{label}");
    }
}

fn paste_image(harness: &mut AppHarness, size: [usize; 2], color: Color32) {
    let count = layer_count(harness);
    let image = ColorImage::filled(size, color);
    harness.event(Event::PasteImage(image.into()));
    wait_until(harness, |harness| layer_count(harness) == count + 1);
}

/// Images are read on another thread.
fn wait_until(harness: &mut AppHarness, done: impl Fn(&AppHarness) -> bool) {
    for _ in 0..500 {
        harness.step();
        if done(harness) {
            harness.run_steps(3);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("waited too long");
}

#[derive(Debug)]
struct TestFile(std::path::PathBuf);

impl eframe::egui::DroppedFile for TestFile {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|error| error.to_string())
    }
}

#[test]
fn the_first_image_sets_the_canvas_size_and_others_become_layers() {
    let mut harness = app(false);
    paste_image(&mut harness, [800, 400], Color32::RED);
    let canvas = |harness: &AppHarness| harness.state().editor.document.as_ref().unwrap().size;
    assert_eq!(canvas(&harness), Vec2::new(800.0, 400.0));
    let full = Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 400.0));
    assert_eq!(top_layer_rect(&harness), full);

    // A small image keeps its size, and a large one is made to fit.
    paste_image(&mut harness, [100, 50], Color32::GREEN);
    let small = Rect::from_center_size(full.center(), Vec2::new(100.0, 50.0));
    assert_eq!(top_layer_rect(&harness), small);
    paste_image(&mut harness, [1000, 1000], Color32::BLUE);
    let large = Rect::from_center_size(full.center(), Vec2::splat(400.0));
    assert_eq!(top_layer_rect(&harness), large);
    assert_eq!(canvas(&harness), full.size());
    assert_eq!(selected_name(&harness).as_deref(), Some("Image 3"));

    let document = harness.state().editor.document.as_ref().unwrap();
    let image = Snapshot::new(&harness.ctx, document).render().unwrap();
    assert_eq!(image.dimensions(), (800, 400));
    assert_eq!(image.get_pixel(10, 10).0, [255, 0, 0]);
    assert_eq!(image.get_pixel(400, 200).0, [0, 0, 255]);
}

#[test]
fn deleting_the_last_layer_starts_over() {
    let mut harness = app(false);
    paste_image(&mut harness, [800, 400], Color32::RED);
    harness.key_press(Key::Delete);
    harness.run();
    assert!(harness.state().editor.document.is_none());
    paste_image(&mut harness, [30, 60], Color32::RED);
    let document = harness.state().editor.document.as_ref().unwrap();
    assert_eq!(document.size, Vec2::new(30.0, 60.0));

    // Undo goes back through the empty canvas to the first image, and before it.
    let mut sizes = Vec::new();
    while harness.state().editor.can_undo() {
        undo(&mut harness);
        let document = harness.state().editor.document.as_ref();
        sizes.push(document.map(|document| document.size));
    }
    assert_eq!(sizes, [None, Some(Vec2::new(800.0, 400.0)), None]);
    assert_eq!(selected_name(&harness), None);
    redo(&mut harness);
    assert_eq!(selected_name(&harness).as_deref(), Some("Image"));
    assert!(harness.state().editor.can_redo());
}

#[test]
fn files_can_be_dropped_and_copied_files_pasted() {
    let folder = std::env::temp_dir().join(format!("castiel-drop-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let image = folder.join("cat.png");
    image::RgbImage::new(120, 80).save(&image).unwrap();
    let text = folder.join("notes.txt");
    std::fs::write(&text, "hello").unwrap();

    // Also while the other page is open.
    let mut harness = app(false);
    harness.get_by_label("Browse").click();
    harness.run();
    let files = [&image, &text, &image].map(|path| TestFile(path.clone()));
    for file in files {
        let dropped = &mut harness.input_mut().dropped_files;
        dropped.push(std::sync::Arc::new(file));
    }
    wait_until(&mut harness, |harness| layer_count(harness) == 2);
    let error = "Couldn't add notes.txt: it isn't an image Castiel can open";
    wait_until(&mut harness, |harness| shows(harness, error));
    let document = harness.state().editor.document.as_ref().unwrap();
    assert_eq!(document.size, Vec2::new(120.0, 80.0));

    harness.event(Event::Paste(image.to_str().unwrap().to_owned()));
    wait_until(&mut harness, |harness| layer_count(harness) == 3);
    assert!(!shows(&harness, error));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn clicking_the_empty_canvas_asks_for_an_image() {
    struct State {
        editor: Editor,
        actions: Vec<EditorAction>,
    }
    let mut harness = Harness::builder()
        .with_size(castiel::app::WINDOW_SIZE)
        .with_max_steps(20)
        .with_context_setup(|ctx| drop(App::new(ctx, false)))
        .build_ui_state(
            |ui, state: &mut State| {
                let area = ui.ctx().content_rect().shrink(20.0);
                let font = FontChoice::BuiltIn;
                state
                    .actions
                    .extend(state.editor.show(ui, area, font, true));
            },
            State {
                editor: Editor::default(),
                actions: Vec::new(),
            },
        );
    let mut click = |pos: Pos2| {
        harness.hover_at(pos);
        harness.step();
        harness.drag_at(pos);
        harness.step();
        harness.drop_at(pos);
        harness.run();
        std::mem::take(&mut harness.state_mut().actions)
    };
    // Next to the text, on it, and in a corner.
    for pos in [pos2(150.0, 150.0), pos2(205.0, 237.0), pos2(25.0, 25.0)] {
        assert_eq!(click(pos), [EditorAction::PickImage], "{pos:?}");
    }
    // The tools and layers panels are not part of the canvas.
    for pos in [pos2(24.0, 250.0), pos2(420.0, 250.0)] {
        assert_eq!(click(pos), [], "{pos:?}");
    }
    harness.state_mut().editor = Editor::demo();
    harness.run();
    harness.hover_at(pos2(205.0, 237.0));
    harness.drag_at(pos2(205.0, 237.0));
    harness.step();
    harness.drop_at(pos2(205.0, 237.0));
    harness.run();
    assert!(harness.state().actions.is_empty());
}

fn pick_from_menu(harness: &mut AppHarness, menu: &str, entry: &str) {
    harness.get_by_label(menu).click();
    harness.run();
    harness.get_by_label(entry).click();
    harness.run_steps(4);
}

#[test]
fn the_edit_menu_changes_the_layers() {
    let mut harness = app(true);
    let before = document(&harness);
    pick_from_menu(&mut harness, "Edit menu", "Delete");
    assert_eq!(layer_count(&harness), 2);
    // Nothing is selected now, so this does nothing.
    pick_from_menu(&mut harness, "Edit menu", "Delete");
    assert_eq!(layer_count(&harness), 2);
    harness.key_press(Key::Escape);
    harness.run();
    // One step for each click.
    pick_from_menu(&mut harness, "Edit menu", "Undo");
    assert_eq!(document(&harness), before);
    pick_from_menu(&mut harness, "Edit menu", "Redo");
    assert_eq!(layer_count(&harness), 2);
}

fn type_text(harness: &mut AppHarness, text: &str) {
    harness.event(Event::Text(text.to_owned()));
    harness.run_steps(4);
}

#[test]
fn the_canvas_size_can_be_changed_and_undone() {
    let mut harness = app(true);
    let before = document(&harness);
    pick_from_menu(&mut harness, "Edit menu", "Canvas size");
    // The width has the focus and is selected, so typing replaces it. The height follows.
    type_text(&mut harness, "540");
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    assert!(harness.query_by_label("Set").is_none());
    let after = document(&harness);
    assert_eq!(after.size, Vec2::new(540.0, 600.0));
    let moved = after.layers()[0].rect.min - before.layers()[0].rect.min;
    assert_eq!(moved, Vec2::new(135.0, 150.0));

    undo(&mut harness);
    assert_eq!(document(&harness), before);
    redo(&mut harness);
    assert_eq!(document(&harness), after);
}

#[test]
fn unlinked_sides_change_on_their_own() {
    let mut harness = app(true);
    pick_from_menu(&mut harness, "Edit menu", "Canvas size");
    harness.get_by_label("Keep proportions").click();
    harness.run_steps(4);
    harness.get_by_label("Height").focus();
    harness.run_steps(4);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.run_steps(4);
    type_text(&mut harness, "400");
    harness.get_by_label("Set").click();
    harness.run_steps(4);
    assert_eq!(document(&harness).size, Vec2::new(270.0, 400.0));
}

#[test]
fn the_canvas_size_dialog_can_be_left_and_keeps_its_keys() {
    let mut harness = app(false);
    // Without an image there is no canvas, so this does nothing.
    pick_from_menu(&mut harness, "Edit menu", "Canvas size");
    assert!(harness.query_by_label("Set").is_none());

    let mut harness = app(true);
    let before = document(&harness);
    pick_from_menu(&mut harness, "Edit menu", "Canvas size");
    type_text(&mut harness, "0");
    // Zero can't be set, and Delete doesn't reach the selected layer.
    harness.key_press(Key::Enter);
    harness.key_press(Key::Delete);
    harness.run_steps(4);
    assert!(harness.query_by_label("Set").is_some());
    harness.key_press(Key::Escape);
    harness.run_steps(4);
    assert!(harness.query_by_label("Set").is_none());

    pick_from_menu(&mut harness, "Edit menu", "Canvas size");
    type_text(&mut harness, "50");
    harness.get_by_label("Cancel").click();
    harness.run_steps(4);
    assert!(harness.query_by_label("Set").is_none());
    assert_eq!(document(&harness), before);
}

#[test]
fn new_starts_over_and_can_be_undone() {
    let mut harness = app(true);
    let before = document(&harness);
    pick_from_menu(&mut harness, "File menu", "New");
    assert!(harness.state().editor.document.is_none());
    undo(&mut harness);
    assert_eq!(document(&harness), before);

    // The keys also work on the other page, and go back to the editor.
    harness.get_by_label("Browse").click();
    harness.run();
    assert!(shows(&harness, "Not available yet"));
    harness.key_press_modifiers(Modifiers::COMMAND, Key::N);
    harness.run();
    assert!(harness.state().editor.document.is_none());
    assert!(!shows(&harness, "Not available yet"));
}

#[test]
fn an_open_menu_follows_the_pointer_and_keeps_the_arrow_keys() {
    let mut harness = app(true);
    harness.get_by_label("File menu").hover();
    harness.run();
    assert!(harness.query_by_label("Exit").is_none());
    harness.get_by_label("File menu").click();
    harness.run();
    harness.get_by_label("Exit");
    let help = harness.get_by_label("Help menu").rect().center();
    harness.hover_at(help);
    harness.run();
    assert!(harness.query_by_label("Exit").is_none());
    harness.get_by_label("About");

    let position = top_layer_position(&harness);
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(top_layer_position(&harness), position);
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_label("About").is_none());
}

#[test]
fn menus_do_not_hide_the_window_but_exit_closes_the_app() {
    let mut harness = floating_app();
    harness.get_by_label("File menu").click();
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!harness.state().is_hidden());

    harness.event(Event::Key {
        key: Key::Q,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    });
    harness.step();
    let window = &harness.output().viewport_output[&ViewportId::ROOT];
    assert!(window.commands.contains(&ViewportCommand::Close));
    assert!(!harness.state().is_hidden());
}

#[test]
fn layers_can_be_cut_copied_and_pasted() {
    use eframe::egui::OutputCommand;
    let mut harness = app(true);
    let original = document(&harness).layers()[2].clone();
    harness.event(Event::Copy);
    harness.step();
    let text = "On the first try".to_owned();
    let commands = &harness.output().platform_output.commands;
    assert!(matches!(&commands[..], [OutputCommand::CopyText(it)] if *it == text));
    harness.event(Event::Paste(text.clone()));
    wait_until(&mut harness, |harness| layer_count(harness) == 4);
    let copy = document(&harness).layers()[3].clone();
    assert_eq!(copy.kind, original.kind);
    assert_eq!(
        copy.rect,
        original.rect.translate(Vec2::splat(10.0)),
        "next to the original"
    );
    assert_eq!(selected_name(&harness).as_deref(), Some("Text 2 copy"));

    // Cutting and pasting brings it back to the same place.
    harness.event(Event::Cut);
    harness.run();
    assert_eq!(layer_count(&harness), 3);
    harness.event(Event::Paste(text));
    wait_until(&mut harness, |harness| layer_count(harness) == 4);
    assert_eq!(top_layer_rect(&harness), copy.rect);

    // An image keeps its size and place on the canvas, unless another one was copied since.
    paste_image(&mut harness, [100, 50], Color32::GREEN);
    harness.key_press(Key::ArrowLeft);
    harness.run();
    let moved = top_layer_rect(&harness);
    harness.event(Event::Copy);
    harness.step();
    let commands = &harness.output().platform_output.commands;
    assert!(matches!(&commands[..], [OutputCommand::CopyImage(_)]));
    paste_image(&mut harness, [100, 50], Color32::GREEN);
    let next = moved.translate(Vec2::splat(10.0));
    assert_eq!(top_layer_rect(&harness), next);
    paste_image(&mut harness, [100, 50], Color32::RED);
    assert_eq!(
        top_layer_rect(&harness).center(),
        document(&harness).size.to_pos2() / 2.0
    );
}

#[test]
fn the_help_menu_opens_the_shortcuts_and_the_about_window() {
    let mut harness = app(false);
    pick_from_menu(&mut harness, "Help menu", "Keyboard shortcuts");
    harness.run_steps(30);
    // The setting is scrolled into view, so it can be used at once.
    harness.get_by_label("Shortcuts").click();
    harness.run();
    harness.get_by_label("Save").click();
    harness.run();
    assert!(harness.state().settings.shortcuts.enabled);

    pick_from_menu(&mut harness, "Help menu", "About");
    for (link, url) in [
        ("@ArikAhnaf1", "https://x.com/ArikAhnaf1"),
        ("Arik-Ahnaf/Castiel", env!("CARGO_PKG_REPOSITORY")),
    ] {
        use eframe::egui::OutputCommand;
        let row = harness.get_by_label(link).rect().center();
        harness.hover_at(row);
        harness.step();
        harness.drag_at(row);
        harness.step();
        harness.event(Event::PointerButton {
            pos: row,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        });
        harness.step();
        let commands = &harness.output().platform_output.commands;
        let opens = |it: &OutputCommand| matches!(it, OutputCommand::OpenUrl(it) if it.url == url);
        assert!(commands.iter().any(opens), "{link}: {commands:?}");
    }
    harness.key_press(Key::Escape);
    harness.run();
    assert!(harness.query_by_label("@ArikAhnaf1").is_none());
}

/// Whether `text` was painted in the last frame.
fn shows(harness: &AppHarness, text: &str) -> bool {
    harness.output().shapes.iter().any(|clipped| {
        matches!(&clipped.shape, eframe::egui::Shape::Text(shape) if shape.galley.text() == text)
    })
}

/// Compares the preview, drawn by the graphics card, with the exported image.
#[test]
#[ignore = "needs a graphics driver"]
fn the_exported_image_matches_the_preview() {
    let mut harness = app(true);
    let editor = &mut harness.state_mut().editor;
    editor.selected = None;
    let document = editor.document.as_mut().unwrap();
    // See-through, turned shapes at the bottom.
    for (kind, left) in [
        (ShapeKind::Circle, 10.0),
        (ShapeKind::Rectangle, 70.0),
        (ShapeKind::Triangle, 130.0),
        (ShapeKind::Star, 190.0),
    ] {
        let style = ShapeStyle {
            kind,
            ..Default::default()
        };
        let rect = Rect::from_min_size(pos2(left, 240.0), Vec2::new(60.0, 45.0));
        let id = document.add_shape(style, rect);
        let layer = document.layer_mut(id).unwrap();
        layer.rotation = 20.0;
        layer.opacity = 70.0;
    }
    let ids: Vec<_> = document.layers().iter().map(|layer| layer.id).collect();
    // A see-through, turned and flipped image over the first caption.
    let copy = document.apply(ids[0], castiel::editor::LayerAction::Duplicate);
    let copy = copy.unwrap();
    document.apply(copy, castiel::editor::LayerAction::PushForward);
    let layer = document.layer_mut(copy).unwrap();
    layer.rect = Rect::from_min_size(pos2(120.0, 10.0), Vec2::new(135.0, 150.0));
    layer.rotation = 25.0;
    layer.opacity = 60.0;
    let LayerKind::Image(image) = &mut layer.kind else {
        panic!("expected an image");
    };
    image.flip_vertical = true;
    // A turned caption of several lines, with a thick outline.
    let layer = document.layer_mut(ids[2]).unwrap();
    layer.rotation = -12.0;
    layer.rect = layer.rect.translate(Vec2::new(0.0, -90.0));
    let LayerKind::Text(text) = &mut layer.kind else {
        panic!("expected text");
    };
    text.text = "When it works on the very first try today".to_owned();
    text.align = TextAlign::Justify;
    text.bold = true;
    text.outline_width = 5.0;
    harness.run();
    harness.remove_cursor();
    harness.run();

    let preview = harness.render().unwrap();
    let document = harness.state().editor.document.as_ref().unwrap();
    let exported = Snapshot::new(&harness.ctx, document).render().unwrap();
    std::fs::create_dir_all("target/screens").unwrap();
    exported.save("target/screens/exported.png").unwrap();
    // The demo canvas is shown at full size, with its corner at (70, 110).
    let preview = image::imageops::crop_imm(&preview, 70, 110, 270, 300).to_image();
    preview.save("target/screens/exported-preview.png").unwrap();

    let different = exported
        .enumerate_pixels()
        .filter(|(x, y, pixel)| {
            let shown = preview.get_pixel(*x, *y);
            (0..3).any(|i| pixel.0[i].abs_diff(shown.0[i]) > 3)
        })
        .count();
    // The graphics card may round differently along the edges.
    assert!(different < 150, "{different} pixels are different");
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
    let mut harness = app(false);
    harness.get_by_label("Hide layers").click();
    harness.run();
    harness.remove_cursor();
    harness.run();
    save(&mut harness, "editor-empty-minimized");

    let mut harness = app(false);
    harness.state_mut().updater.demo();
    harness.run();
    save(&mut harness, "update");

    for (menu, first, name) in [
        ("File menu", "New", "menu-file"),
        ("Edit menu", "Canvas size", "menu-edit"),
        ("Help menu", "Keyboard shortcuts", "menu-help"),
    ] {
        let mut harness = app(true);
        harness.get_by_label(menu).click();
        harness.run();
        harness.get_by_label(first).hover();
        harness.run();
        save(&mut harness, name);
    }

    let mut harness = app(true);
    pick_from_menu(&mut harness, "Edit menu", "Canvas size");
    harness.remove_cursor();
    harness.run_steps(4);
    save(&mut harness, "canvas-size");
    harness.get_by_label("Keep proportions").click();
    harness.run_steps(4);
    harness.remove_cursor();
    harness.run_steps(4);
    save(&mut harness, "canvas-size-unlinked");

    let mut harness = app(true);
    save(&mut harness, "editor-text");
    harness.get_by_label("Pin window").click();
    harness.run();
    harness.remove_cursor();
    harness.run();
    save(&mut harness, "editor-pinned");
    right_click(&mut harness, pos2(185.0, 148.0));
    save(&mut harness, "editor-menu");

    for (label, name) in [
        ("More text alignments", "editor-text-align"),
        ("More alignments", "editor-layer-align"),
    ] {
        let mut harness = app(true);
        harness.get_by_label(label).click();
        harness.run();
        harness.remove_cursor();
        harness.run();
        save(&mut harness, name);
    }

    // Text of more than one line, in each alignment.
    for align in [
        TextAlign::Left,
        TextAlign::Center,
        TextAlign::Right,
        TextAlign::Justify,
    ] {
        let mut harness = app(true);
        let document = harness.state_mut().editor.document.as_mut().unwrap();
        let id = document.layers().last().unwrap().id;
        if let LayerKind::Text(text) = &mut document.layer_mut(id).unwrap().kind {
            text.text = "When it works on the very first try today".to_owned();
            text.align = align;
        }
        document.nudge(id, Vec2::new(0.0, -120.0));
        harness.run();
        save(&mut harness, &format!("text-{align:?}").to_lowercase());
    }

    // The box grows while typing, too.
    let mut harness = app(true);
    harness.key_press(Key::T);
    harness.run();
    click(&mut harness, pos2(205.0, 220.0));
    harness.event(Event::Text(" on\nthree or\nmore lines".to_owned()));
    harness.run_steps(4);
    save(&mut harness, "text-typing");

    let mut harness = app(true);
    open_outline_picker(&mut harness);
    harness.remove_cursor();
    harness.run();
    save(&mut harness, "editor-color-picker");
    harness.get_by_label("Show values from 0 to 1").click();
    harness.run();
    harness.remove_cursor();
    harness.run();
    save(&mut harness, "editor-color-picker-float");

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
    harness.run();
    click(&mut harness, pos2(505.0, 380.0));
    save(&mut harness, "editor-large");

    let mut harness = app(true);
    harness.key_press(Key::T);
    harness.hover_at(pos2(180.0, 220.0));
    harness.run_steps(3);
    save(&mut harness, "editor-text-tool");

    for (theme, name) in [(ThemeChoice::Pastel, "pastel"), (ThemeChoice::Dark, "dark")] {
        let mut harness = app(true);
        theme.theme().apply(&harness.ctx);
        harness.run();
        save(&mut harness, &format!("editor-{name}"));
        open_outline_picker(&mut harness);
        harness.remove_cursor();
        harness.run();
        save(&mut harness, &format!("editor-{name}-color-picker"));

        let mut harness = Harness::builder()
            .with_size(AboutWindow::SIZE)
            .with_max_steps(20)
            .with_context_setup(|ctx| drop(App::new(ctx, false)))
            .build_ui_state(
                |ui, window: &mut AboutWindow| {
                    let builder = UiBuilder::new().max_rect(ui.ctx().content_rect());
                    ui.scope_builder(builder, |ui| window.show(ui));
                },
                AboutWindow::default(),
            );
        theme.theme().apply(&harness.ctx);
        harness.run();
        save(&mut harness, &format!("about-{name}"));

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
        harness.get_by_label("Editor").click();
        harness.run_steps(30);
        save(&mut harness, &format!("settings-{name}-editor"));
        harness.get_by_label("Shortcuts").click();
        harness.run_steps(20);
        harness.remove_cursor();
        harness.run_steps(2);
        save(&mut harness, &format!("settings-{name}-shortcut"));
        harness.get_by_label("Record shortcut").click();
        harness.run_steps(5);
        save(&mut harness, &format!("settings-{name}-recording"));
        harness.key_press_modifiers(
            Modifiers::CTRL | Modifiers::ALT | Modifiers::SHIFT,
            Key::PageDown,
        );
        harness.run_steps(5);
        save(&mut harness, &format!("settings-{name}-recorded"));
        harness.get_by_label("Advanced").click();
        harness.run();
        harness.remove_cursor();
        harness.run();
        save(&mut harness, &format!("settings-{name}-advanced"));
    }
}

#[test]
fn every_font_in_the_menu_changes_the_text() {
    let mut harness = app(true);
    let mut images = Vec::new();
    for (font, name) in FontChoice::ALL {
        harness.get_by_label("Font").click();
        harness.run();
        harness.get_by_label(name).click();
        harness.run();
        let editor = &harness.state().editor;
        let document = editor.document.as_ref().unwrap();
        let layer = document.layer(editor.selected.unwrap()).unwrap();
        let LayerKind::Text(text) = &layer.kind else {
            panic!("expected text");
        };
        assert_eq!(text.font, font);
        // Without Lovelo on the system, it looks like the built-in font.
        if font != FontChoice::Lovelo {
            images.push(Snapshot::new(&harness.ctx, document).render().unwrap());
        }
    }
    for (index, image) in images.iter().enumerate() {
        assert!(!images[..index].contains(image), "font {index}");
    }
}

/// Turns the mouse wheel by some notches. Up is positive.
fn scroll(harness: &mut AppHarness, pointer: Pos2, notches: f32) {
    harness.hover_at(pointer);
    harness.step();
    harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: Vec2::new(0.0, notches),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(60);
}

/// Where the canvas is shown, from its white background.
fn shown_canvas(harness: &AppHarness) -> Rect {
    let shapes = harness.output().shapes.iter();
    let mut rects = shapes.filter_map(|clipped| match &clipped.shape {
        eframe::egui::Shape::Rect(rect) if rect.fill == Color32::WHITE => Some(rect.rect),
        _ => None,
    });
    rects
        .find(|rect| (rect.aspect_ratio() - 0.9).abs() < 0.001)
        .unwrap()
}

#[test]
fn scrolling_zooms_the_view_at_the_pointer() {
    let mut harness = app(true);
    let before = document(&harness);
    let fit = shown_canvas(&harness);
    assert_eq!(fit.min, pos2(70.0, 110.0));

    // The point below the pointer stays where it is.
    let pointer = pos2(120.0, 180.0);
    scroll(&mut harness, pointer, 5.0);
    let zoomed = shown_canvas(&harness);
    let zoom = zoomed.width() / fit.width();
    assert!((zoom - std::f32::consts::E).abs() < 0.05, "{zoom}");
    let expected = pointer + (fit.min - pointer) * zoom;
    assert!(zoomed.min.distance(expected) < 1.0, "{zoomed:?}");

    // The pointer moves layers by what it covers on the canvas.
    let to = pos2(120.0, 210.0);
    harness.state_mut().editor.selected = None;
    drag(&mut harness, pos2(120.0, 180.0), to);
    let layer = harness.state().editor.selected.unwrap();
    let find = |document: &Document| document.layer(layer).unwrap().rect.min;
    let moved = find(&document(&harness)) - find(&before);
    assert!(
        (moved - Vec2::new(0.0, 30.0 / zoom)).length() < 0.5,
        "{moved:?}"
    );
    undo(&mut harness);
    assert_eq!(document(&harness), before);

    // Neither end can be passed, and all the way out is the whole canvas again.
    scroll(&mut harness, pointer, 50.0);
    let largest = shown_canvas(&harness).width() / fit.width();
    assert!((largest - 8.0).abs() < 0.01, "{largest}");
    scroll(&mut harness, pointer, -50.0);
    assert_eq!(shown_canvas(&harness), fit);

    // Zooming is nothing to undo.
    assert_eq!(document(&harness), before);
    assert!(!harness.state().editor.can_undo());
}

#[test]
fn the_middle_mouse_button_moves_the_zoomed_view() {
    let mut harness = app(true);
    let before = document(&harness);
    let fit = shown_canvas(&harness);
    let middle_drag = |harness: &mut AppHarness, from: Pos2, to: Pos2| {
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Middle,
            pressed,
            modifiers: Modifiers::NONE,
        };
        harness.hover_at(from);
        harness.step();
        harness.event(button(from, true));
        harness.step();
        harness.hover_at(from.lerp(to, 0.5));
        harness.step();
        harness.hover_at(to);
        harness.step();
        harness.event(button(to, false));
        harness.run_steps(4);
    };
    // The whole canvas has nowhere to go.
    middle_drag(&mut harness, pos2(200.0, 250.0), pos2(180.0, 220.0));
    assert_eq!(shown_canvas(&harness), fit);

    scroll(&mut harness, fit.center(), 5.0);
    let zoomed = shown_canvas(&harness);
    middle_drag(&mut harness, pos2(200.0, 250.0), pos2(180.0, 220.0));
    let moved = shown_canvas(&harness).min - zoomed.min;
    assert!(
        (moved - Vec2::new(-20.0, -30.0)).length() < 0.5,
        "{moved:?}"
    );
    assert_eq!(document(&harness), before);
}

#[test]
fn scrolling_over_the_panels_does_not_zoom_but_over_typed_text_does() {
    let mut harness = app(true);
    let fit = shown_canvas(&harness);
    let panel = harness.get_by_label("Hide Text 1").rect().center();
    scroll(&mut harness, panel, 5.0);
    assert_eq!(shown_canvas(&harness), fit);

    let text = pos2(205.0, 250.0);
    harness.key_press(Key::T);
    harness.run_steps(2);
    click(&mut harness, text);
    assert!(harness.ctx.text_edit_focused());
    scroll(&mut harness, text, 5.0);
    assert!(shown_canvas(&harness).width() > 2.0 * fit.width());
    assert!(harness.ctx.text_edit_focused());
}

#[test]
fn another_canvas_is_shown_as_a_whole() {
    let mut harness = app(true);
    let fit = shown_canvas(&harness);
    scroll(&mut harness, fit.center(), 5.0);
    pick_from_menu(&mut harness, "File menu", "New");
    undo(&mut harness);
    assert_eq!(shown_canvas(&harness), fit);
}

/// Writes zoomed screens to `target/screens`, to check that text and images stay sharp.
#[test]
#[ignore = "needs a graphics driver"]
fn render_zoomed_screens() {
    std::fs::create_dir_all("target/screens").unwrap();
    let mut harness = app(true);
    for (notches, name) in [(3.0, "zoomed"), (50.0, "zoomed-most")] {
        scroll(&mut harness, pos2(205.0, 377.0), notches);
        let image = harness.render().unwrap();
        image.save(format!("target/screens/{name}.png")).unwrap();
    }
}

/// Writes text boxes that were pulled and rotated to `target/screens`.
#[test]
#[ignore = "needs a graphics driver"]
fn render_text_boxes() {
    fn save(harness: &mut AppHarness, name: &str) {
        let image = harness.render().unwrap();
        image.save(format!("target/screens/{name}.png")).unwrap();
    }
    std::fs::create_dir_all("target/screens").unwrap();
    let mut harness = app(true);
    harness.state_mut().editor = Editor::demo();
    harness.run();
    save(&mut harness, "text-fits");
    harness.key_press(Key::T);
    harness.run();
    click(&mut harness, pos2(205.0, 220.0));
    save(&mut harness, "text-new");
    harness.key_press(Key::Escape);
    harness.run_steps(4);
    let corner = pos2(70.0, 110.0) + top_layer_rect(&harness).max.to_vec2();
    drag(&mut harness, corner, corner + Vec2::new(30.0, 40.0));
    let id = top_text(&harness).id;
    let document = harness.state_mut().editor.document.as_mut().unwrap();
    document.layer_mut(id).unwrap().rotation = 30.0;
    scroll(&mut harness, pos2(205.0, 220.0), 2.0);
    save(&mut harness, "text-pulled");
    let center = shown_canvas(&harness);
    let center = center.min + top_layer_rect(&harness).center().to_vec2() * center.width() / 270.0;
    double_click(&mut harness, center);
    save(&mut harness, "text-pulled-typing");
}
