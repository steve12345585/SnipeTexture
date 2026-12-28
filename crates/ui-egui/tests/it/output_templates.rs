//! Export textures › OUTPUT TEMPLATES (snipetexture #674): the reference's layout, names and the
//! preset list's right-click menu and F2.

use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::json;
use snipetexture_engine::core::Channel;
use snipetexture_engine::formats::{Dest, SourceRef};
use snipetexture_ui_egui::SnipeTextureApp;
use snipetexture_ui_egui::file_dialogs::Answer;
use snipetexture_ui_egui::state::{MapExport, SetExport};

#[path = "output_template/template_library.rs"]
mod template_library;

use template_library::TemplateLibrary;

/// A file name the template editor keeps in its draft but never saves
const INVALID_FILE: &str = r"a\b";

/// OUTPUT TEMPLATES with the user template "Mine" selected
fn harness(library: &TemplateLibrary) -> Harness<'static, SnipeTextureApp> {
    harness_at(library, egui::vec2(1600.0, 960.0))
}

fn harness_at(library: &TemplateLibrary, size: egui::Vec2) -> Harness<'static, SnipeTextureApp> {
    let session = snipetexture_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(size)
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|cc| SnipeTextureApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);
    h.state_mut().session.load_export_presets(library.0.clone());
    let base = snipetexture_engine::formats::builtin_preset("Unreal Engine (Packed)").unwrap();
    let mine = snipetexture_engine::formats::ExportPreset { name: "Mine".into(), ..base };
    h.state_mut().run("export.preset.save", json!({ "preset": mine })).unwrap();
    let ui = &mut h.state_mut().ui;
    ui.windows.export = true;
    ui.export.tab = 1;
    ui.export.preset = "Mine".into();
    h.run_steps(4);
    h
}

/// Left edge of the right rail in the 1600 point wide harness
const RAIL_LEFT_EDGE: f32 = 1560.0;

fn click(h: &mut Harness<'_, SnipeTextureApp>, label: &str) {
    h.get_all_by_label(label).last().unwrap_or_else(|| panic!("no {label}")).click();
    h.run_steps(4);
}

/// Right-click the grip of output map `index` and pick `item` ("Move up" or "Move down")
fn move_map(h: &mut Harness<'_, SnipeTextureApp>, index: usize, item: &str) {
    h.get_all_by_label("Reorder").nth(index).unwrap_or_else(|| panic!("no grip {index}")).click_secondary();
    h.run_steps(4);
    h.get_by_label(item).click();
    h.run_steps(4);
}

/// The file name field of output map `index`: the text field on its grip's row
fn name_field(h: &Harness<'_, SnipeTextureApp>, index: usize) -> egui::Rect {
    let grip = h.get_all_by_label("Reorder").nth(index).unwrap_or_else(|| panic!("no grip {index}")).rect();
    h.get_all_by_role(egui::Role::TextInput)
        .map(|field| field.rect())
        .find(|field| (field.center().y - grip.center().y).abs() < 6.0 && field.left() > grip.right())
        .unwrap_or_else(|| panic!("no file name field on row {index}"))
}

/// Hover the file name field of output map `index` until its tooltip shows
fn hover_name_field(h: &mut Harness<'_, SnipeTextureApp>, index: usize) {
    let field = name_field(h, index);
    h.hover_at(field.center());
    h.run_steps(30);
}

/// The last button labelled `label` in the window (the newest output map's swatch)
fn last_window_button<'h>(h: &'h Harness<'_, SnipeTextureApp>, label: &str) -> egui_kittest::Node<'h> {
    h.get_all_by_role(egui::Role::Button)
        .rfind(|button| button.rect().max.x < RAIL_LEFT_EDGE && button.accesskit_node().label().as_deref() == Some(label))
        .unwrap_or_else(|| panic!("no {label} button"))
}

/// Drop `source` on the point `at`, as a drag from the map lists ends there
fn drop_on(h: &mut Harness<'_, SnipeTextureApp>, source: SourceRef, at: egui::Pos2) {
    egui::DragAndDrop::set_payload(&h.ctx, source);
    h.hover_at(at);
    h.run_steps(2);
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(4);
}

/// Right-click the Presets list's `label` (listed before the selected one's name in the middle)
fn right_click(h: &mut Harness<'_, SnipeTextureApp>, label: &str) {
    // The list holds more templates than it shows
    h.get_all_by_label(label).next().unwrap_or_else(|| panic!("no {label}")).scroll_to_me();
    h.run_steps(4);
    h.get_all_by_label(label).next().unwrap_or_else(|| panic!("no {label}")).click_secondary();
    h.run_steps(4);
}

/// Press `key` with no pointer event
fn press(h: &mut Harness<'_, SnipeTextureApp>, key: egui::Key) {
    h.key_press(key);
    h.run_steps(4);
}

/// Click the Presets list's row `label`
fn select_preset(h: &mut Harness<'_, SnipeTextureApp>, label: &str) {
    h.get_all_by_label(label).next().unwrap_or_else(|| panic!("no {label}")).scroll_to_me();
    h.run_steps(4);
    h.get_all_by_label(label).next().unwrap_or_else(|| panic!("no {label}")).click();
    h.run_steps(4);
}

/// The text field whose value is `text`: a preset row's rename editor or an output map's file name field
fn field_with<'h>(h: &'h Harness<'_, SnipeTextureApp>, text: &str) -> Option<egui_kittest::Node<'h>> {
    h.query_all_by_role(egui::Role::TextInput).find(|field| field.value().as_deref() == Some(text))
}

/// The output map row named after the file `file` it writes
fn map_row<'h>(h: &'h Harness<'_, SnipeTextureApp>, file: &'h str) -> egui_kittest::Node<'h> {
    h.get_all_by_label(file).find(|node| node.accesskit_node().role() != egui::Role::TextInput).unwrap_or_else(|| panic!("no output map row {file}"))
}

/// Focus the output map row `file` and move it with Alt and `key`, the list's reorder keys
fn reorder(h: &mut Harness<'_, SnipeTextureApp>, file: &str, key: Key) {
    map_row(h, file).focus();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::ALT, key);
    h.run_steps(4);
}

/// The file names of the saved template "Mine", in its order
fn files(h: &Harness<'_, SnipeTextureApp>) -> Vec<String> {
    h.state().session.export_preset("Mine").unwrap().maps.iter().map(|map| map.file.clone()).collect()
}

/// The Presets section's header menu button, named after the section.
fn presets_menu<'h>(h: &'h Harness<'_, SnipeTextureApp>) -> egui_kittest::Node<'h> {
    h.get_by_role_and_label(egui::Role::Button, "Presets menu")
}

/// Answer the file pick that is waiting with `path`
fn pick(h: &mut Harness<'_, SnipeTextureApp>, path: &std::path::Path) {
    let ctx = h.ctx.clone();
    snipetexture_ui_egui::control::handle(h.state_mut(), &ctx, "ui.pick", &json!({ "files": [path.to_string_lossy()] }));
    h.run_steps(4);
}

#[test]
fn the_presets_list_holds_the_sorted_templates_without_the_first_group() {
    let library = TemplateLibrary::new("list");
    let h = harness(&library);
    assert!(h.query_by_label("glTF PBR Metal Roughness").is_none());
    assert!(h.query_by_label("Document channels + Normal + AO (No Alpha)").is_none());
    let names = ["Blender (Principled BSDF)", "Mine", "Unreal Engine (Packed)"];
    let tops: Vec<f32> = names.iter().map(|n| h.get_all_by_label(n).next().unwrap().rect().top()).collect();
    assert!(tops.windows(2).all(|w| w[0] < w[1]), "sorted by name: {tops:?}");
}

#[test]
fn new_and_duplicate_use_the_reference_names() {
    let library = TemplateLibrary::new("names");
    let mut h = harness(&library);
    click(&mut h, "New template");
    assert_eq!(h.state().ui.export.preset, "new_export_preset");
    right_click(&mut h, "Mine");
    click(&mut h, "Duplicate");
    assert_eq!(h.state().ui.export.preset, "Mine_copy");
    assert!(h.state().session.export_preset("Mine_copy").is_some());
}

#[test]
fn the_right_click_menu_renames_and_removes_user_templates_only() {
    let library = TemplateLibrary::new("menu");
    let mut h = harness(&library);
    right_click(&mut h, "Mine");
    for item in ["Rename", "Duplicate", "Remove"] {
        assert!(!h.get_by_label(item).accesskit_node().is_disabled(), "{item}");
    }
    assert!(field_with(&h, "Mine").is_none(), "no editor before Rename");
    click(&mut h, "Rename");

    assert!(field_with(&h, "Mine").is_some(), "Rename opens the row's editor on the template's name");
    press(&mut h, Key::Escape);

    right_click(&mut h, "Mine");
    click(&mut h, "Remove");

    assert!(matches!(&h.state().ui.export.ask, Some(snipetexture_ui_egui::export_templates::Ask::Delete(n)) if n == "Mine"));
    h.state_mut().ui.export.ask = None;
    h.run_steps(2);

    right_click(&mut h, "Unreal Engine (Packed)");
    assert!(h.get_by_label("Rename").accesskit_node().is_disabled(), "built-in templates are read-only");
    assert!(h.get_by_label("Remove").accesskit_node().is_disabled());
    assert!(!h.get_by_label("Duplicate").accesskit_node().is_disabled());
}

#[test]
fn f2_renames_the_selected_template_and_leaves_the_views_alone() {
    let library = TemplateLibrary::new("f2");
    let mut h = harness(&library);
    let layout = h.state().ui.layout;

    // A built-in template is read-only: F2 opens no editor on it
    select_preset(&mut h, "Unreal Engine (Packed)");
    let builtin = h.state().ui.export.preset.clone();
    press(&mut h, Key::F2);
    assert!(field_with(&h, &builtin).is_none(), "no editor on {builtin}");
    assert!(field_with(&h, "Unreal Engine (Packed)").is_none());

    select_preset(&mut h, "Mine");
    press(&mut h, Key::F2);

    assert!(field_with(&h, "Mine").is_some(), "F2 opens the rename editor of the selected user template");
    assert_eq!(h.state().ui.layout, layout, "F2 does not switch to the 3D view here");
}

#[test]
fn the_preview_ignores_a_texture_sets_output_map_settings() {
    let library = TemplateLibrary::new("preview");
    let mut h = harness(&library);

    // A two-map template on show, while the current texture set unticks map 2 of its own three-map template
    let mut two = h.state().session.export_preset("Mine").unwrap();
    two.name = "Two".into();
    two.maps.truncate(2);
    h.state_mut().run("export.preset.save", json!({ "preset": two })).unwrap();
    let own = "Unreal Engine (Packed)".to_string();
    let mut overrides = snipetexture_ui_egui::state::SetExport { preset: Some(own.clone()), maps_template: own, ..Default::default() };
    overrides.maps.insert(2, snipetexture_ui_egui::state::MapExport { enabled: false, file_type: None, size: None });
    let ts = h.state().session.ts();
    h.state_mut().ui.export.sets.insert(ts, overrides);
    h.state_mut().ui.export.preset = "Two".into();
    h.run_steps(4);

    assert!(h.query_by_label_contains("Not saved").is_none(), "the preview plans the template on show");
    let plan = h.state_mut().run("export.plan", json!({"preset": "Two", "ts": ts})).unwrap();
    for index in 0..2 {
        let file = plan.as_array().unwrap().iter().find(|f| f["map"] == index).unwrap()["file"].as_str().unwrap().to_string();
        hover_name_field(&mut h, index);
        let planned = format!("{} {file}", egui_phosphor::regular::ARROW_RIGHT);

        assert!(h.query_all_by_label(&planned).next().is_some(), "map {index} shows its own file {file}");
    }
}

#[test]
fn texture_set_overrides_follow_a_renamed_template_and_drop_a_removed_one() {
    let library = TemplateLibrary::new("follow");
    let mut h = harness(&library);
    let mut overrides = snipetexture_ui_egui::state::SetExport { preset: Some("Mine".into()), maps_template: "Mine".into(), ..Default::default() };
    overrides.maps.insert(1, snipetexture_ui_egui::state::MapExport { enabled: false, file_type: None, size: None });

    // The override is there when the window opens
    h.state_mut().ui.windows.export = false;
    h.run_steps(2);
    h.state_mut().ui.export.sets.insert(0, overrides);
    let ui = &mut h.state_mut().ui;
    ui.windows.export = true;
    ui.export.tab = 1;
    ui.export.preset = "Mine".into();
    h.run_steps(4);

    // F2, a new name in the row's editor, Enter
    press(&mut h, Key::F2);
    assert!(field_with(&h, "Mine").is_some(), "F2 opens the rename editor");
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(egui::Event::Text("Yours".into()));
    h.run_steps(2);
    press(&mut h, Key::Enter);

    assert!(h.state().session.export_preset("Yours").is_some(), "the template is saved under its new name");
    assert!(h.state().session.export_preset("Mine").is_none());
    assert_eq!(h.state().ui.export.preset, "Yours");
    let overrides = h.state().ui.export.sets[&0].clone();

    assert_eq!((overrides.preset.as_deref(), overrides.maps_template.as_str()), (Some("Yours"), "Yours"), "the set keeps its template and map ticks");
    assert_eq!(overrides.maps.len(), 1);

    right_click(&mut h, "Yours");
    click(&mut h, "Remove");
    click(&mut h, "Delete");

    assert!(h.state().session.export_preset("Yours").is_none());
    assert!(!h.state().ui.export.sets.contains_key(&0), "the set exports with the global settings again");

    // Cancel goes back to the settings the window opened with, minus the removed template
    click(&mut h, "Cancel");

    assert!(h.state().ui.export.sets.values().all(|overrides| overrides.preset.as_deref() != Some("Yours") && overrides.preset.as_deref() != Some("Mine")));
}

#[test]
fn per_map_settings_follow_their_map_when_the_template_reorders_it() {
    let library = TemplateLibrary::new("reorder");
    let mut h = harness(&library);

    // The first texture set leaves out the template's first map
    let off = MapExport { enabled: false, file_type: None, size: None };
    h.state_mut().ui.export.sets.insert(0, SetExport { maps_template: "Mine".into(), maps: [(0, off.clone())].into(), ..SetExport::default() });
    h.run_steps(2);
    let before = files(&h);
    reorder(&mut h, &before[0], Key::ArrowDown);

    let mut expected = before.clone();
    expected.swap(0, 1);
    assert_eq!(files(&h), expected, "Alt+Down moved the first map one place down and saved the template");
    let maps = h.state().ui.export.sets.get(&0).map(|o| o.maps.clone()).unwrap_or_default();

    assert_eq!(maps, [(1, off)].into(), "the setting moved with its map");
}

#[test]
fn a_draft_in_the_same_order_as_the_external_save_remaps_from_that_order() {
    let library = TemplateLibrary::new("stale");
    let mut h = harness(&library);
    let off = MapExport { enabled: false, file_type: None, size: None };
    h.state_mut().ui.export.sets.insert(0, SetExport { maps_template: "Mine".into(), maps: [(0, off.clone())].into(), ..SetExport::default() });
    h.run_steps(2);
    let saved = h.state().session.export_preset("Mine").unwrap();
    let last = saved.maps.len() - 1;

    // An unfinished edit (an invalid file name is not saved) moves the first map down
    h.state_mut().ui.export.draft.as_mut().unwrap().maps[last].file = INVALID_FILE.into();
    h.run_steps(2);
    reorder(&mut h, &saved.maps[0].file, Key::ArrowDown);
    assert_eq!(h.state().session.export_preset("Mine").unwrap(), saved, "the unfinished edit is not saved");

    // An agent saves the template in that order meanwhile: overrides now count from it
    let mut agent = saved.clone();
    agent.maps.swap(0, 1);
    h.state_mut().run("export.preset.save", json!({ "preset": agent })).unwrap();
    h.run_steps(2);

    h.state_mut().ui.export.draft.as_mut().unwrap().maps[last].file = saved.maps[last].file.clone();
    h.run_steps(2);

    // The draft's first map is the saved second one now
    reorder(&mut h, &saved.maps[1].file, Key::ArrowDown);
    let now = h.state().session.export_preset("Mine").unwrap();

    assert_eq!(now.maps[1].file, saved.maps[1].file, "{:?}", now.maps.iter().map(|m| &m.file).collect::<Vec<_>>());
    let maps = h.state().ui.export.sets.get(&0).map(|o| o.maps.clone()).unwrap_or_default();

    assert_eq!(maps, [(1, off)].into(), "counted from the agent's order, not the edit's old base");
}

#[test]
fn a_retained_draft_keeps_overrides_with_maps_after_an_external_reorder() {
    let library = TemplateLibrary::new("different-external-order");
    let mut harness = harness(&library);
    let saved = harness.state().session.export_preset("Mine").unwrap();
    harness.state_mut().ui.export.draft.as_mut().unwrap().maps[0].file = INVALID_FILE.into();

    let mut external = saved.clone();
    external.maps.swap(0, 1);
    harness.state_mut().run("export.preset.save", json!({"preset": external})).unwrap();
    let disabled = MapExport { enabled: false, file_type: None, size: None };
    harness.state_mut().ui.export.sets.insert(0, SetExport { maps_template: "Mine".into(), maps: [(0, disabled.clone())].into(), ..SetExport::default() });
    harness.run_steps(3);

    // Repair the invalid first filename through the editor so the draft commits on that frame
    field_with(&harness, INVALID_FILE).unwrap_or_else(|| panic!("no file name field holding the invalid name")).set_text_value_accesskit(&saved.maps[0].file);
    harness.run_steps(4);

    let current = harness.state().session.export_preset("Mine").unwrap();

    assert_eq!(current, saved, "the corrected draft was saved in its own order");
    assert_eq!(harness.state().ui.export.sets[&0].maps, [(1, disabled)].into());
}

#[test]
fn the_tab_row_holds_the_naming_pattern_and_the_bottom_bar_has_no_count_or_reset() {
    let library = TemplateLibrary::new("bottom-bar");
    let h = harness(&library);

    let naming = h.get_by_label("Naming pattern").rect();
    let tabs = h.get_by_role_and_label(egui::Role::Tab, "Output templates").rect();
    let presets = h.get_by_label("Presets").rect();

    assert!(naming.center().y < presets.top() && (naming.center().y - tabs.center().y).abs() < tabs.height(), "on the tab row: {naming:?}");
    assert!(naming.left() > presets.right(), "at the right end");
    for absent in ["Include all", "Reset all"] {
        assert!(h.query_by_label(absent).is_none(), "{absent}");
    }
    assert!(h.query_by_label_contains("textures selected for export").is_none());
    for active in ["Save settings", "Export", "Cancel"] {
        // The rail at the right edge has an Export button of its own
        let button =
            h.get_all_by_role(egui::Role::Button).rfind(|b| b.rect().max.x < RAIL_LEFT_EDGE && b.accesskit_node().label().as_deref() == Some(active)).unwrap();

        assert!(!button.accesskit_node().is_disabled(), "{active}");
    }
}

#[test]
fn the_presets_row_holds_copy_minus_and_plus_without_tooltips() {
    let library = TemplateLibrary::new("preset-icons");
    let mut h = harness(&library);

    let presets = h.get_by_label("Presets").rect();
    let icons = ["Duplicate the selected template", "Delete the selected template", "New template"].map(|label| h.get_by_label(label).rect());

    assert!(icons.iter().all(|icon| (icon.center().y - presets.center().y).abs() < presets.height()), "on the Presets row: {icons:?}");
    assert!(icons.windows(2).all(|pair| pair[0].center().x < pair[1].center().x), "copy, minus, plus from left to right");
    h.hover_at(icons[2].center());
    h.run_steps(30);
    assert_eq!(h.query_all_by_label("New template").count(), 1, "no tooltip repeats the name");
    assert!(h.query_by_label("Import a template (.json)").is_none(), "no import button");

    right_click(&mut h, "Mine");
    assert!(h.query_by_label("Import a template (.json)").is_some(), "import and export stay in the right-click menu");
    assert!(h.query_by_label("Export the selected template (.json)").is_some());
}

/// Press `key` with no pointer event
fn press(h: &mut Harness<'_, SnipeTextureApp>, key: egui::Key) {
    h.key_press(key);
    h.run_steps(4);
}

#[test]
fn import_and_export_are_reachable_from_the_keyboard_alone() {
    let library = TemplateLibrary::new("keyboard-actions");
    let mut h = harness(&library);
    let file = library.0.join("exported_template.json");
    let templates_before = h.state().session.export_presets.list.len();

    // The actions menu is a named button the keyboard focus reaches
    presets_menu(&h).focus();
    h.run_steps(2);
    press(&mut h, Key::Enter);
    let import = h.get_by_label("Import a template (.json)");
    assert!(import.accesskit_node().is_focused(), "the menu opens with Import focused");

    // The menu's rows are one roving group: the arrows move between them
    press(&mut h, Key::ArrowDown);
    assert!(h.get_by_label("Export the selected template (.json)").accesskit_node().is_focused(), "Down moves on to Export");
    press(&mut h, Key::Enter);
    pick(&mut h, &file);
    assert!(std::fs::read_to_string(&file).unwrap().contains("\"Mine\""), "Export wrote the selected template");

    assert!(h.query_by_label("Import a template (.json)").is_none(), "the menu closes after the action");

    presets_menu(&h).focus();
    h.run_steps(2);
    press(&mut h, Key::Enter);
    press(&mut h, Key::Enter);
    pick(&mut h, &file);
    assert_eq!(h.state().session.export_presets.list.len(), templates_before + 1, "Import added the exported template");

    h.run_steps(1);
    assert!(super::notices(&h).iter().any(|(text, _)| text.starts_with("Imported template")));
}

#[test]
fn a_map_dropped_on_a_channel_asks_which_of_its_channels_to_use() {
    let library = TemplateLibrary::new("drop");
    let mut h = harness(&library);
    click(&mut h, "R+G+B+A");
    let last = h.state().session.export_preset("Mine").unwrap().maps.len() - 1;
    let before = h.state().session.export_preset("Mine").unwrap();

    let ctx = h.ctx.clone();
    let source = SourceRef::Channel { channel: Channel::BaseColor, component: 0 };

    let params = json!({
        "output": last,
        "channel": serde_json::to_value(Dest::G).unwrap(),
        "source": serde_json::to_value(&source).unwrap(),
    });
    snipetexture_ui_egui::control::handle(h.state_mut(), &ctx, "ui.export.drop", &params);
    h.run_steps(4);

    assert!(h.state().ui.export.pending_drop.is_some(), "the drop waits for a pick");
    assert_eq!(h.state().session.export_preset("Mine").unwrap(), before, "the drop alone assigns nothing");

    click(&mut h, "Blue channel");

    let map = h.state().session.export_preset("Mine").unwrap().maps[last].clone();
    assert!(map.channels.contains(&(Dest::G, SourceRef::Channel { channel: Channel::BaseColor, component: 2 })), "{:?}", map.channels);
    assert!(h.query_by_label("Which part of Base color?").is_none(), "the popup closed");
    assert!(h.query_all_by_label("G: Base color, blue channel").next().is_some(), "the swatch names its map and channel");
}

#[test]
fn a_color_map_dropped_on_the_rgb_swatch_offers_rgb_channels() {
    let library = TemplateLibrary::new("drop-rgb");
    let mut h = harness(&library);
    click(&mut h, "RGB+A");
    let last = h.state().session.export_preset("Mine").unwrap().maps.len() - 1;

    let rgb = last_window_button(&h, "RGB: Empty (writes black)").rect().center();
    drop_on(&mut h, SourceRef::Channel { channel: Channel::BaseColor, component: 0 }, rgb);
    h.get_by_label("Red, green and blue").click();
    h.run_steps(4);

    let map = h.state().session.export_preset("Mine").unwrap().maps[last].clone();
    let spread: Vec<_> = (0..3).map(|component| SourceRef::Channel { channel: Channel::BaseColor, component }).collect();
    assert_eq!(map.channels.iter().take(3).map(|(_, source)| source.clone()).collect::<Vec<_>>(), spread);
    assert!(h.query_all_by_label("RGB: Base color, RGB").next().is_some());
}

#[test]
fn escape_in_a_file_name_field_leaves_the_field_and_keeps_the_window() {
    let library = TemplateLibrary::new("escape-in-a-field");
    let mut h = harness(&library);
    let field = name_field(&h, 0).center();
    h.hover_at(field);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: field, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.step();
    }
    h.run_steps(4);

    assert!(h.ctx.egui_wants_keyboard_input(), "the field has the keyboard");

    h.key_press(egui::Key::Escape);
    h.run_steps(4);

    assert!(h.state().ui.windows.export, "the window stays open");
    assert!(!h.ctx.egui_wants_keyboard_input(), "the field let go of the keyboard");
    h.key_press(egui::Key::Escape);
    h.run_steps(4);

    assert!(!h.state().ui.windows.export, "a second Escape is Cancel");
}

#[test]
fn escape_closes_the_from_popup_without_assigning() {
    let library = TemplateLibrary::new("drop-escape");
    let mut h = harness(&library);
    click(&mut h, "Gray");
    let before = h.state().session.export_preset("Mine").unwrap();

    let gray = last_window_button(&h, "Gr: Empty (writes black)").rect().center();
    drop_on(&mut h, SourceRef::Channel { channel: Channel::Metallic, component: 0 }, gray);
    assert!(h.query_by_label("Which part of Metallic?").is_some());
    assert!(!h.get_by_label("Gray value").accesskit_node().is_disabled());
    assert!(h.get_by_label("Alpha channel").accesskit_node().is_disabled());
    assert!(h.query_by_label("Red channel").is_none(), "a gray map has no R, G or B");

    h.key_press(egui::Key::Escape);
    h.run_steps(4);

    assert!(h.query_by_label("Which part of Metallic?").is_none(), "Escape closes the popup");
    assert!(h.state().ui.export.pending_drop.is_none());
    assert!(h.state().ui.windows.export, "the window stays open");
    assert_eq!(h.state().session.export_preset("Mine").unwrap(), before, "nothing was assigned");
}

#[test]
fn dragging_a_grip_onto_another_row_moves_that_map_there() {
    let library = TemplateLibrary::new("grip-drag");
    let mut h = harness(&library);
    let files = |h: &Harness<'_, SnipeTextureApp>| h.state().session.export_preset("Mine").unwrap().maps.iter().map(|m| m.file.clone()).collect::<Vec<_>>();
    let before = files(&h);

    let from = h.get_all_by_label("Reorder").last().unwrap().rect().center();
    let to = h.get_all_by_label("Reorder").next().unwrap().rect().center();
    h.hover_at(from);
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(2);
    for step in 1..=4 {
        h.hover_at(from + (to - from) * (step as f32 / 4.0));
        h.run_steps(1);
    }
    h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(4);

    let mut expected = before.clone();
    let moved = expected.pop().unwrap();
    expected.insert(0, moved);
    assert_eq!(files(&h), expected, "the last map is first now");
}

#[test]
fn a_click_on_a_channel_offers_clear_and_split_or_collapse_and_a_right_click_invert() {
    let library = TemplateLibrary::new("swatch-menu");
    let mut h = harness(&library);
    click(&mut h, "RGB");
    let last = h.state().session.export_preset("Mine").unwrap().maps.len() - 1;
    let file = &h.state().session.export_preset("Mine").unwrap().maps[last].file;
    assert!(file.ends_with("_RGB"), "a new RGB row is named after its layout: {file}");
    assert!(file.contains("$textureSet"), "each texture set writes a file of its own: {file}");

    last_window_button(&h, "RGB: Empty (writes black)").click();
    h.run_steps(4);
    assert!(h.query_by_label("Clear channel").is_some());
    h.get_by_label("Separate R, G and B").click();
    h.run_steps(4);
    assert_eq!(h.state().ui.export.draft_split.get(last), Some(&true), "R, G and B show apart");

    let green = last_window_button(&h, "G: Empty (writes black)");
    let at = green.rect().center();
    green.click_secondary();
    h.run_steps(4);

    // The properties panel has Invert controls of its own: take the menu's, next to the swatch
    let invert = h.get_all_by_label("Invert").min_by(|a, b| a.rect().center().distance(at).total_cmp(&b.rect().center().distance(at))).unwrap();
    invert.click();
    h.run_steps(4);
    assert_eq!(h.state().session.export_preset("Mine").unwrap().maps[last].inverted, vec![Dest::G]);
    assert!(h.query_all_by_label("G: Empty (writes white), inverted").next().is_some(), "the swatch says it is inverted");
}

#[test]
fn on_a_small_screen_an_rgba_row_keeps_its_controls_in_the_window() {
    let session = snipetexture_engine::sample_session(256, 64).unwrap();
    let library = TemplateLibrary::new("small-screen");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1000.0, 700.0))
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|cc| SnipeTextureApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);
    h.state_mut().session.load_export_presets(library.0.clone());
    let base = snipetexture_engine::formats::builtin_preset("Unreal Engine (Packed)").unwrap();
    h.state_mut().run("export.preset.save", json!({ "preset": snipetexture_engine::formats::ExportPreset { name: "Mine".into(), ..base } })).unwrap();
    let ui = &mut h.state_mut().ui;
    ui.windows.export = true;
    ui.export.tab = 1;
    ui.export.preset = "Mine".into();
    h.run_steps(4);
    click(&mut h, "R+G+B+A");

    let input_maps = h.get_by_label("Input maps").rect();
    let removes: Vec<egui::Rect> = h.get_all_by_label_contains("Remove output ").map(|node| node.rect()).collect();
    let alpha = last_window_button(&h, "A: Empty (writes white)").rect();

    assert!(!removes.is_empty());
    for remove in removes {
        assert!(remove.right() < input_maps.left(), "a row's × stays left of the Input maps pane: {remove:?} {input_maps:?}");
    }
    assert!(alpha.right() < input_maps.left(), "the last swatch too: {alpha:?}");

    // Each row stays one line: its controls do not wrap into a tall row
    let grips: Vec<egui::Rect> = h.get_all_by_label("Reorder").map(|grip| grip.rect()).collect();
    for pair in grips.windows(2) {
        assert!(pair[1].top() - pair[0].top() < 2.5 * pair[0].height(), "row height {pair:?}");
    }

    // The row's file format list starts right of its last swatch instead of covering it
    let format =
        h.get_all_by_role(egui::Role::Button).rfind(|button| button.accesskit_node().label().is_some_and(|label| label.starts_with("png"))).unwrap().rect();

    assert!(alpha.right() <= format.left(), "the swatches and the lists do not overlap: {alpha:?} {format:?}");

    // The panes stay inside the window: the side pane ends where the bottom bar's buttons end
    let cancel = h.get_all_by_label("Cancel").last().unwrap().rect();
    let export = last_window_button(&h, "Export").rect();
    let converted = h.get_by_label("Converted maps").rect();

    assert!(cancel.max.x <= 1000.0 && cancel.max.y <= 700.0, "{cancel:?}");
    assert!(converted.left() < export.right() && converted.right() <= export.right() + 1.0, "{converted:?} {export:?}");
}

#[test]
fn a_narrow_template_editor_keeps_the_alpha_swatch_clear_of_the_file_type_menu() {
    let library = TemplateLibrary::new("narrow-template-editor");
    let mut harness = harness_at(&library, egui::vec2(800.0, 480.0));
    let create = harness.get_by_role_and_label(egui::Role::Button, "R+G+B+A");
    create.scroll_to_me();
    harness.run_steps(4);

    click(&mut harness, "R+G+B+A");
    let alpha = last_window_button(&harness, "A: Empty (writes white)").rect();
    let format = harness
        .get_all_by_role(egui::Role::Button)
        .rfind(|button| button.accesskit_node().label().is_some_and(|label| label.starts_with("png")))
        .unwrap()
        .rect();

    assert!(alpha.right() <= format.left(), "alpha {alpha:?} overlaps format {format:?}");
}

#[test]
fn hovering_a_channel_swatch_shows_the_file_its_output_writes() {
    let library = TemplateLibrary::new("map-preview");
    let mut h = harness(&library);
    let swatch =
        h.get_all_by_role(egui::Role::ColorWell).find(|b| b.accesskit_node().label().is_some_and(|l| l.starts_with("B: Metallic"))).unwrap().rect().center();
    let pictures = h.query_all_by_role(egui::Role::Image).count();
    let roughness_lines = h.query_all_by_label("Roughness, gray value").count();
    let file_names = h.query_all_by_label_contains("OcclusionRoughnessMetallic.png").count();

    h.hover_at(swatch);
    h.run_steps(30);

    assert!(h.query_all_by_label_contains("OcclusionRoughnessMetallic.png").count() > file_names, "the file's name");
    assert!(h.query_all_by_role(egui::Role::Image).count() > pictures, "the file and its channels, small");
    assert!(h.query_all_by_label("Roughness, gray value").count() > roughness_lines, "another channel's source is named");
}

/// Each Create button adds one output map to the saved template, under a file name no other map has and that each
/// texture set fills in for itself; the "+A" layouts carry an alpha channel and the others none.
#[test]
fn each_create_button_adds_an_output_map_under_a_file_name_of_its_own() {
    let library = TemplateLibrary::new("create");
    let mut h = harness(&library);
    let previews = |h: &Harness<'_, SnipeTextureApp>| {
        h.ctx.tex_manager().read().allocated().filter(|(_, texture)| texture.name.starts_with("export_map_preview_")).count()
    };
    let hover_map = |h: &mut Harness<'_, SnipeTextureApp>, name: &str| {
        let swatch = h
            .get_all_by_role(egui::Role::Button)
            .find(|button| button.accesskit_node().label().is_some_and(|label| label.starts_with(name)))
            .unwrap_or_else(|| panic!("no swatch for {name}"))
            .rect();
        h.hover_at(swatch.center());
        h.run_steps(30);
    };

        let after = files(&h);
        assert_eq!(after.len(), before.len() + 1, "{label} adds one output map");
        let added = after.last().unwrap();
        assert!(!before.contains(added), "{label}: {added} is a file name no other map has");
        assert!(added.contains("$textureSet"), "{label}: each texture set writes a file of its own: {added}");
        let map = h.state().session.export_preset("Mine").unwrap().maps.last().unwrap().clone();
        let alpha = map.channels.iter().any(|(dest, _)| *dest == Dest::A);
        assert_eq!(alpha, label.ends_with("+A"), "{label}: {:?}", map.channels);
    }
}

/// Escape on the question a drop asks closes it and assigns nothing, and the export window stays open; the close
/// clears the waiting drop, so the question does not come back on a later frame.
#[test]
fn escape_closes_the_drop_question_without_assigning() {
    let library = TemplateLibrary::new("drop-escape");
    let mut h = harness(&library);
    h.get_all_by_role_and_label(egui::Role::Button, "Gray").next().unwrap_or_else(|| panic!("no Create button Gray")).click();
    h.run_steps(4);
    let last = files(&h).len() - 1;
    let before = h.state().session.export_preset("Mine").unwrap();
    let ctx = h.ctx.clone();
    let source = SourceRef::Channel { channel: Channel::Metallic, component: 0 };
    let params = json!({
        "output": last,
        "channel": serde_json::to_value(Dest::L).unwrap(),
        "source": serde_json::to_value(&source).unwrap(),
    });
    snipetexture_ui_egui::control::handle(h.state_mut(), &ctx, "ui.export.drop", &params);
    h.run_steps(4);
    let question = "Which part of Metallic?";
    assert!(h.query_all_by_label(question).next().is_some(), "the drop asks which part to read");

    press(&mut h, Key::Escape);

    assert!(h.query_all_by_label(question).next().is_none(), "Escape closes the question");
    assert!(h.state().ui.export.pending_drop.is_none(), "the waiting drop is cleared");
    assert!(h.state().ui.windows.export, "the export window stays open");
    assert_eq!(h.state().session.export_preset("Mine").unwrap(), before, "nothing was assigned");
    h.run_steps(4);
    assert!(h.query_all_by_label(question).next().is_none(), "the question does not come back");
}

/// Click into the file name field of the template's first output map, with a pointer press and release
fn click_first_file_name(h: &mut Harness<'_, SnipeTextureApp>) -> String {
    let first = files(h)[0].clone();
    let at = field_with(h, &first).unwrap_or_else(|| panic!("no file name field {first}")).rect().center();
    h.hover_at(at);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.step();
    }
    h.run_steps(4);
    first
}

/// Escape in a file name field leaves the field and keeps the export window open, with or without typing in it; the
/// typing stays, as every valid edit of the template is saved at once, and the next Escape is Cancel and closes the
/// window (L-152: one Escape, one step).
#[test]
fn escape_in_a_file_name_field_leaves_the_field_and_keeps_the_window() {
    for typing in ["", "_typed"] {
        let library = TemplateLibrary::new("escape-in-a-field");
        let mut h = harness(&library);
        let first = click_first_file_name(&mut h);
        assert!(h.ctx.egui_wants_keyboard_input(), "the field has the keyboard ({typing:?} typed)");
        if !typing.is_empty() {
            h.event(egui::Event::Text(typing.into()));
            h.run_steps(4);
        }

        press(&mut h, Key::Escape);

        let typed = format!("{first}{typing}");
        assert!(h.state().ui.windows.export, "the window stays open ({typing:?} typed)");
        assert!(!h.ctx.egui_wants_keyboard_input(), "the field let go of the keyboard ({typing:?} typed)");
        assert_eq!(files(&h)[0], typed, "the typing stays saved ({typing:?} typed)");
        assert!(field_with(&h, &typed).is_some(), "the field shows the typed name ({typing:?} typed)");

        press(&mut h, Key::Escape);

        assert!(!h.state().ui.windows.export, "a second Escape is Cancel ({typing:?} typed)");
    }
}
