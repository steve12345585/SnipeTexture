//! Export textures › SETTINGS (snipetexture #671): the reference's lists, menus and tooltips, and
//! Cancel going back to the settings the window opened with.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use snipetexture_ui_egui::SnipeTextureApp;

/// The Export textures window open on SETTINGS
fn harness() -> Harness<'static, SnipeTextureApp> {
    let session = snipetexture_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|cc| SnipeTextureApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    h
}

/// Hover the newest node labelled `label` until its tooltip shows
fn hover(h: &mut Harness<'_, SnipeTextureApp>, label: &str) {
    let center = h.get_all_by_label(label).last().unwrap_or_else(|| panic!("no {label}")).rect().center();
    h.hover_at(center);
    h.run_steps(30);
}

/// Open the dropdown showing `value`
fn open_combo(h: &mut Harness<'_, SnipeTextureApp>, value: &str) {
    h.get_all_by_role(egui::Role::ComboBox).find(|c| c.value().as_deref() == Some(value)).unwrap_or_else(|| panic!("no dropdown at {value}")).click();
    h.run_steps(4);
}

fn click(h: &mut Harness<'_, SnipeTextureApp>, label: &str) {
    h.get_all_by_label(label).last().unwrap_or_else(|| panic!("no {label}")).click();
    h.run_steps(4);
}

/// The list whose field shows `value`
fn list_showing<'a>(h: &'a Harness<'_, SnipeTextureApp>, value: &str) -> egui_kittest::Node<'a> {
    h.get_all_by_role(egui::Role::ComboBox).find(|list| list.value().as_deref() == Some(value)).unwrap_or_else(|| panic!("no list at {value}"))
}

/// The list named `label`
fn list_named<'a>(h: &'a Harness<'_, SnipeTextureApp>, label: &str) -> egui_kittest::Node<'a> {
    h.get_all_by_role(egui::Role::ComboBox).find(|list| list.accesskit_node().label().as_deref() == Some(label)).unwrap_or_else(|| panic!("no {label} list"))
}

/// Open the list whose field shows `value`
fn open_list(h: &mut Harness<'_, SnipeTextureApp>, value: &str) {
    list_showing(h, value).click();
    h.run_steps(4);
}

/// How many nodes are labelled `label`
fn shown(h: &Harness<'_, SnipeTextureApp>, label: &str) -> usize {
    h.query_all_by_label(label).count()
}

#[test]
fn cancel_undoes_the_changes_and_the_window_reopens_on_settings() {
    let mut h = harness();
    let before = h.state().ui.export.clone();
    let e = &mut h.state_mut().ui.export;
    e.size = 512;
    e.padding = "dilation".into();
    e.skip = vec![0];
    e.tab = 2;
    h.run_steps(3);
    click(&mut h, "Cancel");
    let app = h.state();
    assert!(!app.ui.windows.export);
    assert_eq!((app.ui.export.size, app.ui.export.padding.as_str(), app.ui.export.skip.as_slice()), (before.size, before.padding.as_str(), &[][..]));

    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    assert_eq!(h.state().ui.export.tab, 0, "the window reopens on SETTINGS");

    // Save settings keeps them
    h.state_mut().ui.export.size = 1024;
    h.run_steps(3);
    click(&mut h, "Save settings");
    assert!(!h.state().ui.windows.export);
    assert_eq!(h.state().ui.export.size, 1024);
}

#[test]
fn closing_the_window_keeps_the_output_folder_and_cancels_other_edits() {
    let mut h = harness();
    let folder = std::path::PathBuf::from(r"\\studio\projects\textures");
    let selected = folder.clone();
    h.state_mut().file_dialogs.set_override(Some(Box::new(move |_| snipetexture_ui_egui::file_dialogs::Answer::Paths(vec![selected.clone()]))));

        h.state_mut().ui.export.size = 2048;
        h.run_steps(3);
        if escape {
            h.key_press(egui::Key::Escape);
        } else {
            h.get_by_role_and_label(egui::Role::Button, "Close").click();
        }
        h.run_steps(4);

        assert!(!h.state().ui.windows.export, "escape: {escape}");
        assert_eq!(h.state().ui.export.size, 0, "the opening settings are back (escape: {escape})");

        h.state_mut().ui.windows.export = true;
        h.run_steps(4);
        assert_eq!(h.state().ui.export.dir, folder.to_string_lossy(), "the chosen folder stays (escape: {escape})");
    }
    assert!(h.query_by_label("tga").is_none());
    h.key_press(egui::Key::Escape);
    h.run_steps(3);

    open_combo(&mut h, "Based on each Texture Set's size");
    for item in ["Maximum size for all Texture Sets", "128", "256", "8192"] {
        assert!(h.query_by_label(item).is_some(), "size {item}");
    }
    click(&mut h, "Maximum size for all Texture Sets");
    assert_eq!(h.state().ui.export.size, snipetexture_ui_egui::state::SIZE_OF_LARGEST_SET);

    open_combo(&mut h, "Document channels + Normal + AO (No Alpha)");
    for item in ["2D View", "Document channels + Normal + AO (With Alpha)", "Sketchfab", "glTF PBR Metal Roughness", "Unreal Engine (Packed)"] {
        assert!(h.query_by_label(item).is_some(), "template {item}");
    }
    h.key_press(egui::Key::Escape);
    h.run_steps(3);

    open_combo(&mut h, "Dilation infinite");
    let order: Vec<String> = ["No padding (passthrough)", "Dilation infinite", "Dilation + transparent", "Dilation + default background color"]
        .iter()
        .map(|l| format!("{:.0}", h.get_all_by_label(l).last().unwrap().rect().top()))
        .collect();
    let mut sorted = order.clone();
    sorted.sort_by_key(|y| y.parse::<i32>().unwrap());
    assert_eq!(order, sorted, "paddings in the reference order");
}

#[test]
fn a_saved_legacy_preset_name_resolves_to_its_current_name() {
    let mut h = harness();
    h.state_mut().ui.export.preset = "Document channels + Normal + AO".into();
    h.run_steps(3);
    assert_eq!(h.state().ui.export.preset, "Document channels + Normal + AO (No Alpha)");
}

#[test]
fn the_resets_put_the_parameters_back() {
    // (button, whether it also clears the texture set ticks)
    for (button, clears_ticks) in [("Restore the default export parameters", false), ("Reset all", true)] {
        let mut h = harness();
        let e = &mut h.state_mut().ui.export;
        e.size = 4096;
        e.padding = "none".into();
        e.dilation = 4;
        e.usd_asset = true;
        e.materialx = true;
        e.shader_parameters = true;
        e.skip = vec![0];
        h.run_steps(3);
        click(&mut h, button);

        let defaults = ExportUi::default();
        let e = &h.state().ui.export;
        assert_eq!(e.size, defaults.size, "{button}: size");
        assert_eq!(e.padding, defaults.padding, "{button}: padding");
        assert_eq!(e.dilation, defaults.dilation, "{button}: dilation");
        assert!(!e.usd_asset && !e.materialx && !e.shader_parameters, "{button}: the extra files are unticked");
        if clears_ticks {
            assert!(e.skip.is_empty(), "{button}: the ticks are cleared");
            assert!(e.opened_with.is_some(), "{button}: Cancel still has the opening settings");
        } else {
            assert_eq!(e.skip, vec![0], "{button}: the texture set ticks are not parameters of the page");
        }
    }
}

#[test]
fn escape_in_an_open_list_closes_only_the_list() {
    let mut h = harness();
    let closed = shown(&h, "png");
    open_list(&mut h, "Based on output template");
    assert!(shown(&h, "png") > closed, "the file type list is open");

    h.key_press(egui::Key::Escape);
    h.run_steps(4);

    assert_eq!(shown(&h, "png"), closed, "the list closed");
    assert!(h.state().ui.windows.export, "the window stays open");
}

#[test]
fn the_set_list_menu_checks_unchecks_and_inverts() {
    let mut h = harness();
    let sets = h.state().session.set_count();
    assert!(sets >= 2, "the invert needs a texture set on each side");
    // The menu opens on one pass and its row is picked on a later one
    let pick = |h: &mut Harness<'_, SnipeTextureApp>, row: &str| {
        h.get_by_role_and_label(egui::Role::Button, "Texture set list menu").click();
        h.run_steps(4);
        h.get_by_role_and_label(egui::Role::MenuItem, row).click();
        h.run_steps(4);
    };

    pick(&mut h, "Uncheck all");
    assert_eq!(h.state().ui.export.skip.len(), sets, "every texture set is left out");

    pick(&mut h, "Invert all");
    assert!(h.state().ui.export.skip.is_empty(), "inverting none ticked ticks every set");

    h.state_mut().ui.export.skip = vec![0];
    h.run_steps(3);
    pick(&mut h, "Invert all");
    let skip = h.state().ui.export.skip.clone();
    assert!(!skip.contains(&0) && skip.len() == sets - 1, "the invert leaves out the others: {skip:?}");

    pick(&mut h, "Check all");
    assert!(h.state().ui.export.skip.is_empty(), "every texture set is ticked");
}

#[test]
fn on_a_short_narrow_screen_the_settings_scroll_and_the_footer_stays_in_view() {
    let screen = egui::vec2(800.0, 480.0);
    let session = snipetexture_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(screen)
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|cc| SnipeTextureApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);
    h.state_mut().ui.windows.export = true;
    h.run_steps(4);
    let room = egui::Rect::from_min_size(egui::Pos2::ZERO, screen);
    let button = |h: &Harness<'_, SnipeTextureApp>, label: &str| {
        h.get_all_by_role(egui::Role::Button)
            .filter(|button| button.accesskit_node().label().as_deref() == Some(label))
            .map(|button| button.rect())
            .next_back()
            .unwrap_or_else(|| panic!("no {label} button"))
    };
    for label in ["Cancel", "Export"] {
        assert!(room.contains_rect(button(&h, label)), "{label} is in view");
    }

    // The last setting and the right end of the Size list scroll into the window, above the footer
    list_named(&h, "Color space").scroll_to_me();
    h.run_steps(4);
    let color_space = list_named(&h, "Color space").rect();
    let export = button(&h, "Export");
    assert!(room.contains_rect(export), "the footer stays in view: {export:?}");
    assert!(color_space.max.y <= export.min.y, "Color space {color_space:?} is above the footer {export:?}");

    list_showing(&h, "Based on each Texture Set's size").scroll_to_me();
    h.run_steps(4);
    let size = list_showing(&h, "Based on each Texture Set's size").rect();
    assert!(size.max.x <= room.max.x, "the Size list's right end is in the window: {size:?}");
}
