//! The docked Properties panel keeps its scroll place per layer: selecting another layer and coming back lands where
//! it was, and a layer never shown starts at the top

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use snipetexture_engine::{Tool, execute};
use snipetexture_ui_egui::SnipeTextureApp;

use crate::{BAKE_RESOLUTION, REDRAW_FRAMES, STARTUP_FRAMES, TEXTURE_RESOLUTION, click_at, click_widget};

/// Short enough that a fill's Properties scrolls
const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 1000.0);

/// Tall enough that a fill's three sections fit in the list without scrolling
const TALL_WINDOW: egui::Vec2 = egui::vec2(1600.0, 2400.0);

/// Short enough that a fill's MATERIAL section alone is taller than the list
const SHORT_WINDOW: egui::Vec2 = egui::vec2(1600.0, 600.0);

/// Wheel steps, in points, and how many reach the end of any fill's list
const WHEEL_NOTCH: f32 = 120.0;
const WHEEL_NOTCHES_TO_END: usize = 40;

/// Frames for the wheel's smoothed scroll to settle
const WHEEL_SETTLE_FRAMES: usize = 30;

/// A row's height and the air under the last one: the most a list scrolled to its rows' end shows below them
const ROW_AND_AIR: f32 = 40.0;

/// From the tab strip down into the list, where the wheel is turned
const INTO_LIST: f32 = 100.0;

/// How far a hairline may sit from the list's top: it snaps to whole pixels, the list's top need not (the old jump was 4 px low)
const HAIRLINE_SNAP: f32 = 1.0;

/// The app with two UV fills ("Fill A", "Fill B") and a folder ("Folder", a short panel), Fill A selected
fn harness() -> Harness<'static, SnipeTextureApp> {
    harness_sized(WINDOW_SIZE)
}

/// [`harness`] in a window of `size`
fn harness_sized(size: egui::Vec2) -> Harness<'static, SnipeTextureApp> {
    let mut session = snipetexture_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    execute(&mut session, "layer.add.group", &json!({"name": "Folder"})).unwrap();
    for name in ["Fill B", "Fill A"] {
        let layer = execute(&mut session, "layer.add.fill", &json!({})).unwrap()["layer"].as_u64().unwrap();
        execute(&mut session, "layer.rename", &json!({"layer": layer, "name": name})).unwrap();
        execute(&mut session, "layer.fill.projection", &json!({"layer": layer, "projection": "uv"})).unwrap();
    }

    let mut harness = Harness::builder()
        .with_size(size)
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|cc| SnipeTextureApp::new(cc, session));

    // The labels below are English; a first run would speak the system's language
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    harness
}

/// Selects the Layers panel row labelled `name` by clicking it
fn select_row(harness: &mut Harness<'_, SnipeTextureApp>, name: &str) {
    let at = harness.get_by_label(name).rect().center();
    click_at(harness, at);
    harness.run_steps(REDRAW_FRAMES);
}

/// Whether the docked jump tab `name` is the lit one, i.e. its section is in view
fn tab_lit(harness: &Harness<'_, SnipeTextureApp>, name: &str) -> bool {
    harness.get_by_role_and_label(Role::Tab, name).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

#[test]
fn coming_back_to_a_layer_lands_where_its_properties_were_scrolled() {
    lands_where_each_layer_was_scrolled(harness());
}

/// Polygon fill cannot fill a fill layer, so the layer's own sheet shows, and it keeps its own place as with any tool
#[test]
fn a_greyed_polygon_fill_tool_keeps_each_layers_own_place() {
    let mut harness = harness();
    harness.state_mut().session.tool.tool = Tool::PolygonFill;
    harness.run_steps(REDRAW_FRAMES);
    lands_where_each_layer_was_scrolled(harness);
}

/// Scrolls Fill A down to MATERIAL, then checks a folder in between keeps it there and Fill B keeps its own place, the top
fn lands_where_each_layer_was_scrolled(mut harness: Harness<'_, SnipeTextureApp>) {
    select_row(&mut harness, "Fill A");
    assert!(tab_lit(&harness, "Fill"), "a fill never shown starts at the top");

    click_widget(&mut harness, Role::Tab, "Material");
    harness.run_steps(REDRAW_FRAMES);
    assert!(tab_lit(&harness, "Material"), "the jump scrolled down to MATERIAL");
    assert!(!tab_lit(&harness, "Fill"));

    select_row(&mut harness, "Group C");
    assert!(harness.query_by_role_and_label(Role::Tab, "Material").is_none(), "a folder shows no fill tabs");

    select_row(&mut harness, "Fill A");
    assert!(tab_lit(&harness, "Material"), "Fill A is back where it was scrolled");
    assert!(!tab_lit(&harness, "Fill"));

    select_row(&mut harness, "Fill B");
    assert!(tab_lit(&harness, "Fill"), "another fill keeps its own place: the top");
    assert!(!tab_lit(&harness, "Material"));
}

/// Turns the wheel down over the docked list until it can scroll no further
fn wheel_to_end(harness: &mut Harness<'_, SnipeTextureApp>) {
    let strip = harness.get_by_role_and_label(Role::Tab, "Fill").rect();
    harness.hover_at(strip.center_bottom() + egui::vec2(0.0, INTO_LIST));
    for _ in 0..WHEEL_NOTCHES_TO_END {
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -WHEEL_NOTCH),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    }
    harness.run_steps(WHEEL_SETTLE_FRAMES);
}

/// Top of the docked list's `label` combo box (a fill's first row)
fn combo_top(harness: &Harness<'_, SnipeTextureApp>, label: &str) -> f32 {
    harness.get_by_role_and_label(Role::ComboBox, label).rect().top()
}

/// Bottom of a new fill's last row: the Height source card's slider
fn last_row_bottom(harness: &Harness<'_, SnipeTextureApp>) -> f32 {
    harness.get_by_role_and_label(Role::Slider, "Height").rect().bottom()
}

/// A layer's content and the fill on its mask are two selections of one layer, and each keeps its own place: scrolling
/// one never moves the other, and coming back to either lands where it was left (main's
/// `offsets_follow_live_selections_and_clear_on_project_replacement` and
/// `instance_offsets_survive_selection_changes_until_the_source_targets_are_removed`, through the real panel)
#[test]
fn a_layers_content_and_its_mask_fill_each_keep_their_own_place() {
    let mut harness = harness();
    let layer = harness.state().session.selected_layer().expect("Fill A is selected").0;
    run(&mut harness, "mask.add.white", json!({"layer": layer}));
    let effect = run(&mut harness, "effect.add.fill", json!({"layer": layer, "projection": "uv"}))["effect"].as_u64().expect("the mask fill's id");

    run(&mut harness, "layer.select", json!({"layer": layer, "target": "content"}));
    assert!(tab_lit(&harness, "Fill"), "the content starts at the top");
    click_widget(&mut harness, Role::Tab, "Material");
    harness.run_steps(REDRAW_FRAMES);
    assert!(tab_lit(&harness, "Material"), "the jump scrolled the content down to MATERIAL");

    run(&mut harness, "layer.select", json!({"layer": layer, "target": effect}));
    assert!(harness.query_by_role_and_label(Role::Tab, "Grayscale").is_some(), "the mask fill shows its own jump tabs");
    assert!(tab_lit(&harness, "Fill"), "the mask fill of the same layer keeps its own place: the top");
    assert!(!tab_lit(&harness, "Grayscale"));
    click_widget(&mut harness, Role::Tab, "Grayscale");
    harness.run_steps(REDRAW_FRAMES);
    assert!(tab_lit(&harness, "Grayscale"), "the jump scrolled the mask fill down to GRAYSCALE");

    run(&mut harness, "layer.select", json!({"layer": layer, "target": "content"}));
    assert!(tab_lit(&harness, "Material"), "the content is back where it was scrolled");
    assert!(!tab_lit(&harness, "Fill"));

    run(&mut harness, "layer.select", json!({"layer": layer, "target": effect}));
    assert!(tab_lit(&harness, "Grayscale"), "the mask fill is back where it was scrolled");
    assert!(!tab_lit(&harness, "Fill"));
}

/// Layer ids restart in each project, so a scroll place belongs to its project: after Fill A is scrolled down and the
/// saved project opens again, its Fill A (the same layer id) starts at the top (main's
/// `offsets_follow_live_selections_and_clear_on_project_replacement`, L-152)
#[test]
fn a_reopened_project_starts_each_layer_at_the_top() {
    let mut harness = harness();
    let dir = tempfile::tempdir().expect("a temporary folder");
    let file = dir.path().join("scrolled.tcraft").display().to_string();

    select_row(&mut harness, "Fill A");
    let layer = harness.state().session.selected_layer().expect("Fill A is selected");
    click_widget(&mut harness, Role::Tab, "Material");
    harness.run_steps(REDRAW_FRAMES);
    assert!(tab_lit(&harness, "Material"), "the jump scrolled Fill A down to MATERIAL");

    let project_before = harness.state().session.project_id;
    run(&mut harness, "file.saveAs", json!({"path": file}));
    run(&mut harness, "file.open", json!({"path": file}));
    assert_ne!(harness.state().session.project_id, project_before, "the open replaced the project");

    select_row(&mut harness, "Fill A");
    assert_eq!(harness.state().session.selected_layer(), Some(layer), "the reopened Fill A has the same layer id");
    assert!(tab_lit(&harness, "Fill"), "the reopened project's Fill A starts at the top, not at the old project's place");
    assert!(!tab_lit(&harness, "Material"));
}
