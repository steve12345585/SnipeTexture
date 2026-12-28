//! The rail's side panels: the flyout's float and its saved state, the Export panel's mesh options, the Log's channel
//! tabs and the Shader Settings edit that marks the project modified

use egui::{Pos2, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use snipetexture_ui_egui::SnipeTextureApp;
use snipetexture_ui_egui::docking::Panel;
use snipetexture_ui_egui::file_dialogs::Answer;
use snipetexture_ui_egui::state::UiState;
use snipetexture_ui_egui::unavailable::NOT_AVAILABLE;

const WINDOW_SIZE: egui::Vec2 = egui::vec2(1600.0, 960.0);

/// Frames for the first layout and fonts to settle, and for a click to land
const STARTUP_FRAMES: usize = 4;
const SETTLE_FRAMES: usize = 3;

/// Frames for a tooltip to appear under a resting pointer
const TOOLTIP_FRAMES: usize = 30;

fn app() -> Harness<'static, SnipeTextureApp> {
    let session = snipetexture_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW_SIZE)
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|cc| SnipeTextureApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    harness
}

/// The rail icon of the panel named `name`
fn rail_icon<'h>(harness: &'h Harness<'_, SnipeTextureApp>, name: &str) -> Option<egui_kittest::Node<'h>> {
    let is_panel = |label: &str| label == name || label.starts_with(&format!("{name} ("));
    harness
        .get_all_by_role(Role::Button)
        .find(|button| button.rect().min.x >= RAIL_LEFT_EDGE && button.accesskit_node().label().is_some_and(|label| is_panel(&label)))
}

fn click_rail(harness: &mut Harness<'_, SnipeTextureApp>, name: &str) {
    rail_icon(harness, name).expect("the panel's icon on the rail").click();
    harness.run_steps(SETTLE_FRAMES);
}

/// The button labelled `label` left of the rail (the rail has its own Export icon)
fn button_left_of_rail<'h>(harness: &'h Harness<'_, SnipeTextureApp>, label: &str) -> egui_kittest::Node<'h> {
    harness
        .get_all_by_role(Role::Button)
        .find(|button| button.rect().max.x < RAIL_LEFT_EDGE && button.accesskit_node().label().as_deref() == Some(label))
        .unwrap_or_else(|| panic!("the {label} button"))
}

fn is_floating(harness: &Harness<'_, SnipeTextureApp>, panel: Panel) -> bool {
    harness.state().ui.dock.workspace().layout().floating.iter().any(|window| window.contains(&panel))
}

/// Hover the control labelled `label` until its tooltip shows, and tell whether that says it is not available yet
fn says_not_available(harness: &mut Harness<'_, SnipeTextureApp>, label: &str) -> bool {
    let at = harness.get_all_by_label(label).next().unwrap_or_else(|| panic!("{label}")).rect().center();
    harness.hover_at(at);
    harness.run_steps(TOOLTIP_FRAMES);
    let node = harness.get_all_by_label(label).next().unwrap_or_else(|| panic!("{label}"));
    disabled && node.accesskit_node().description().is_some_and(|hint| !hint.is_empty())
}

/// Whether the Mesh Export Options dialog is open
fn mesh_options_open(harness: &Harness<'_, TextureCraftApp>) -> bool {
    harness.query_all_by_role_and_label(Role::Dialog, "Mesh Export Options").next().is_some()
}

fn is_on(node: &egui_kittest::Node<'_>) -> bool {
    node.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

/// Press at `from`, move to `to` in steps and release: a drag the way a pointer makes it
fn drag(harness: &mut Harness<'_, TextureCraftApp>, from: Pos2, to: Pos2) {
    harness.hover_at(from);
    harness.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    harness.run_steps(1);
    for step in 1..=SETTLE_FRAMES {
        let at = from + (to - from) * (step as f32 / SETTLE_FRAMES as f32);
        harness.event(egui::Event::PointerMoved(at));
        harness.run_steps(1);
    }
    harness.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    harness.run_steps(SETTLE_FRAMES);
}

#[test]
fn dragging_a_flyout_out_floats_the_panel_and_the_float_persists() {
    let mut harness = app();
    click_rail(&mut harness, "History");
    assert_eq!(harness.state().ui.flyout, Some(Panel::History), "the rail icon opens the flyout");

    // PLAN: assumed chrome-w8's flyout grip is the tab named after the panel
    let grip = harness.get_by_role_and_label(Role::Tab, "History").rect().center();
    drag(&mut harness, grip, Pos2::new(WINDOW_SIZE.x / 2.0, WINDOW_SIZE.y / 2.0));

    assert!(harness.state().ui.dock.is_visible(Panel::History) && is_floating(&harness, Panel::History), "History floats on its own");
    assert!(harness.state().ui.flyout.is_none(), "the flyout closed");
    assert!(rail_icon(&harness, "History").is_none(), "a floating panel leaves the rail");

    // The floating window is part of the saved interface state
    let saved = serde_json::to_value(&harness.state().ui).unwrap();
    let restored: UiState = serde_json::from_value(saved).unwrap();
    assert_eq!(restored.dock, harness.state().ui.dock);
    assert!(restored.dock.workspace().layout().floating.iter().any(|window| window.contains(&Panel::History)));
}

#[test]
fn mesh_export_options_close_on_project_replacement() {
    let mut harness = app();
    let context = harness.ctx.clone();
    snipetexture_ui_egui::menus::invoke(harness.state_mut(), &context, "file.exportMesh");
    harness.run_steps(SETTLE_FRAMES);
    assert!(mesh_options_open(&harness));

    harness.state_mut().run("project.sample", serde_json::json!({})).unwrap();
    harness.run_steps(SETTLE_FRAMES);

    assert!(!mesh_options_open(&harness));
}

#[test]
fn export_mesh_asks_the_options_then_the_file() {
    let mut harness = app();
    let dir = std::env::temp_dir().join(format!("snipetexture-side-panels-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("mesh.obj");
    let _ = std::fs::remove_file(&file);

    let ctx = harness.ctx.clone();
    snipetexture_ui_egui::menus::invoke(harness.state_mut(), &ctx, "file.exportMesh");
    harness.run_steps(SETTLE_FRAMES);

    assert!(mesh_options_open(&harness));
    let inspected = texturecraft_ui_egui::control::handle(harness.state_mut(), &ctx, "ui.inspect", &serde_json::json!({}));
    assert!(inspected["pick"].is_null(), "no file is asked for before the options");
    for label in ["Without displacement/tessellation", "With displacement/tessellation", "Apply triangulation", "Recompute vertex normals"] {
        assert!(harness.query_by_label(label).is_some(), "{label}");
    }
    assert!(says_not_available(&mut harness, "With displacement/tessellation"));

    // The file is asked for once the options are confirmed; `ui.pick` answers that next pick
    let picked = texturecraft_ui_egui::control::handle(harness.state_mut(), &ctx, "ui.pick", &serde_json::json!({"save": file.to_string_lossy()}));
    assert!(picked.get("error").is_none(), "{picked}");
    button_named(&harness, "Export").click();
    harness.run_steps(SETTLE_FRAMES * 3);

    assert!(!mesh_options_open(&harness), "Export closes the options");
    assert!(file.exists(), "the mesh went to the picked file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn recompute_normals_is_an_enabled_keyboard_operable_checkbox() {
    let mut harness = app();
    let context = harness.ctx.clone();
    snipetexture_ui_egui::menus::invoke(harness.state_mut(), &context, "file.exportMesh");
    harness.run_steps(SETTLE_FRAMES);
    let checkbox = harness.get_by_role_and_label(Role::CheckBox, "Recompute vertex normals");
    assert!(!checkbox.accesskit_node().is_disabled(), "the option is really available");
    assert!(!is_on(&checkbox), "stored normals are kept until the user opts in");
    assert!(!harness.state().ui.mesh_recompute_normals);

    checkbox.focus();
    harness.key_press(egui::Key::Space);
    harness.run_steps(SETTLE_FRAMES);
    assert!(harness.state().ui.mesh_recompute_normals, "Space changes the setting used by export");
    let checkbox = harness.get_by_role_and_label(Role::CheckBox, "Recompute vertex normals");
    assert!(is_on(&checkbox), "the accessibility tree reports the checked state");
    assert_eq!(checkbox.accesskit_node().label().as_deref(), Some("Recompute vertex normals"));

    checkbox.click();
    harness.run_steps(SETTLE_FRAMES);
    assert!(!harness.state().ui.mesh_recompute_normals, "a pointer click turns it back off");
    assert!(!is_on(&harness.get_by_role_and_label(Role::CheckBox, "Recompute vertex normals")));
}

/// Whether the Log lists `line` (the status bar under it repeats the last message)
fn log_lists(harness: &Harness<'_, SnipeTextureApp>, line: &str) -> bool {
    harness.query_all_by_label(line).any(|node| node.rect().bottom() < STATUS_BAR_TOP)
}

#[test]
fn the_log_tabs_show_one_channel_each() {
    let mut harness = app();
    harness.state_mut().session.log.info("Project", "Saved /somewhere/project.tcraft");
    harness.state_mut().session.log.error("Library agent", "resource stone.png: not an image");
    click_rail(&mut harness, "Log");

    assert!(harness.query_by_label("GENERAL").is_some());
    assert!(log_lists(&harness, "[Project] Saved /somewhere/project.tcraft"));
    assert!(!log_lists(&harness, "[Library agent] resource stone.png: not an image"), "asset messages wait under ASSETS");

    // The Log's own ASSETS tab
    harness.get_by_role_and_label(Role::Tab, "ASSETS").click();
    harness.run_steps(SETTLE_FRAMES);

    assert!(log_lists(&harness, "[Library agent] resource stone.png: not an image"));
    assert!(!log_lists(&harness, "[Project] Saved /somewhere/project.tcraft"));
}

#[test]
fn display_settings_show_the_reference_rows() {
    let mut harness = app();
    harness.state_mut().ui.dock.focus(Panel::Display);
    harness.run_steps(STARTUP_FRAMES);

    for label in [
        "View mode",
        "ENVIRONMENT SETTINGS",
        "Environment",
        "Environment Map",
        "Override environment map color space",
        "Environment Opacity",
        "Environment Exposure (EV)",
        "Environment Blur",
        "Environment Rotation",
        "Environment Alignment",
        "Cast shadows",
        "Computation mode",
        "Shadows opacity",
        "CAMERA SETTINGS",
        "Preset",
        "Restore",
    ] {
        assert!(harness.query_all_by_label(label).next().is_some(), "{label}");
    }

    let combo_value = |harness: &Harness<'_, SnipeTextureApp>, value: &str| {
        harness.get_all_by_role(Role::ComboBox).any(|combo| combo.accesskit_node().value().as_deref() == Some(value))
    };
    for value in ["Auto", "World", "Lightweight", "Default camera"] {
        assert!(combo_value(&harness, value), "a dropdown shows {value}");
    }
    assert!(!harness.state().session.doc.project.display.shadows, "shadows start off");
    assert!(says_not_available(&mut harness, "Override environment map color space"));
}

#[test]
fn shader_settings_show_the_reference_rows_and_the_shader_choice() {
    let mut harness = app();
    harness.state_mut().ui.dock.focus(Panel::Shader);
    harness.run_steps(STARTUP_FRAMES);

    for label in [
        "Undo",
        "Redo",
        "open-pbr",
        "Instance name",
        "SHADER PARAMETERS",
        "Base Surface",
        "AO Intensity",
        "Specular",
        "Enable anisotropy",
        "Index of refraction",
        "Enable specular color",
        "Transmission",
        "Enable transmission",
        "Subsurface",
        "Subsurface radius",
        "Subsurface scatter anisotropy",
        "Use thickness map",
    ] {
        assert!(harness.query_all_by_label(label).next().is_some(), "{label}");
    }
    assert_eq!(harness.state().session.doc.project.display.ior, 1.5, "the reference's index of refraction");
    assert!(says_not_available(&mut harness, "Enable anisotropy"));

    harness.get_by_role_and_label(Role::Button, "open-pbr").click();
    harness.run_steps(SETTLE_FRAMES);

    let tiles: Vec<String> =
        snipetexture_ui_egui::shader_settings::SHADER_TYPES.iter().map(|name| format!("{}\n{name}", egui_phosphor::regular::SPHERE)).collect();
    for name in &tiles {
        assert!(harness.query_all_by_label(name).next().is_some(), "{name:?} is listed");
    }
    assert_eq!(harness.query_all_by_label(&tiles[7]).count(), 6, "six entries read pbr-m...");
    let query = harness
        .get_all_by_role(Role::TextInput)
        .any(|field| field.accesskit_node().value().as_deref() == Some(snipetexture_ui_egui::shader_settings::SHADER_QUERY));
    assert!(query, "the search starts at shaders");
    let open_pbr = harness.get_by_label(&tiles[4]);
    assert!(!open_pbr.accesskit_node().is_disabled() && is_on(&open_pbr), "open-pbr is the current shader");
    assert!(harness.get_by_label(&tiles[1]).accesskit_node().is_disabled(), "the others are not available yet");
}

#[test]
fn the_unchecked_ior_control_is_visible_at_each_brightness() {
    use craft_theme::{Contrast, Rgba, contrast_ratio, non_text_contrast_min};
    use snipetexture_ui_egui::theme::{Brightness, Tokens};

    let mut harness = app();
    click_rail(&mut harness, "Shader Settings");
    let minimum_contrast = non_text_contrast_min(Contrast::Standard);

    for brightness in Brightness::ALL {
        harness.state_mut().ui.prefs.brightness = brightness;
        harness.run_steps(SETTLE_FRAMES);

        let checkbox = harness.get_by_role_and_label(Role::CheckBox, "Use IOR for specular reflection");
        let bounds = checkbox.rect();
        let panel = Tokens::get(&harness.ctx).panel;
        let indicator = harness
            .output()
            .shapes
            .iter()
            .filter_map(|painted| match &painted.shape {
                egui::Shape::Rect(frame) if painted.clip_rect.contains_rect(frame.rect) && bounds.contains_rect(frame.rect) => Some(frame),
                _ => None,
            })
            .find(|frame| frame.fill.a() > 0 || !frame.stroke.is_empty())
            .expect("the unchecked indicator is painted inside its accessibility bounds");
        let fill = panel.blend(indicator.fill);
        let outline = if indicator.stroke.width > 0.0 { fill.blend(indicator.stroke.color) } else { fill };
        let contrast = |color: egui::Color32| contrast_ratio(Rgba(color.to_array()), Rgba(panel.to_array()));
        let ratio = contrast(fill).max(contrast(outline));

        assert!(ratio >= minimum_contrast, "{brightness:?}: the unchecked box has {ratio:.2}:1 contrast against the panel");
    }
}

#[test]
fn keyboard_toggles_ior_reflectance_only_in_metallic_roughness() {
    let mut harness = app();
    let label = "Use IOR for specular reflection";
    harness.state_mut().ui.dock.focus(Panel::Shader);
    harness.state_mut().session.modified = false;
    harness.run_steps(SETTLE_FRAMES);
    let checkbox = harness.get_by_role_and_label(Role::CheckBox, label);
    assert_eq!(checkbox.accesskit_node().toggled(), Some(egui::accesskit::Toggled::False));
    checkbox.focus();
    harness.run_steps(SETTLE_FRAMES);

    harness.key_press(egui::Key::Space);
    harness.run_steps(SETTLE_FRAMES);

    let checkbox = harness.get_by_role_and_label(Role::CheckBox, label);
    assert!(checkbox.is_focused());
    assert!(is_on(&checkbox));
    assert!(harness.state().session.doc.project.display.ior_specular);
    assert!(harness.state().session.modified);

    harness.state_mut().run("display.set", serde_json::json!({"specGloss": true})).unwrap();
    harness.run_steps(SETTLE_FRAMES);

    let checkbox = harness.get_by_role_and_label(Role::CheckBox, label);
    assert!(checkbox.accesskit_node().is_disabled());
    assert!(is_on(&checkbox), "the current preference is retained");
}

#[test]
fn a_shader_edit_marks_the_project_modified() {
    let mut harness = app();
    harness.state_mut().session.modified = false;
    click_rail(&mut harness, "Shader Settings");
    harness.get_by_role_and_label(Role::Tab, "Displacement & tessellation").click();
    harness.run_steps(SETTLE_FRAMES);
    assert!(!harness.state().session.doc.project.display.parallax);

    harness.get_by_role_and_label(Role::CheckBox, "Parallax occlusion (height channel)").click();
    harness.run_steps(SETTLE_FRAMES);

    assert!(harness.state().session.doc.project.display.parallax);
    assert!(is_on(&harness.get_by_role_and_label(Role::CheckBox, "Parallax occlusion (height channel)")));
    assert!(harness.state().session.modified);
}

#[test]
fn scrolling_highlights_the_section_tab_and_a_tab_jumps_to_its_section() {
    let mut harness = app();
    click_rail(&mut harness, "Display Settings");
    let tab = |harness: &Harness<'_, SnipeTextureApp>, name: &str| is_on(&harness.get_by_role_and_label(Role::Button, name));

    assert!(tab(&harness, "Environment settings"), "the first section is highlighted at the top");

    harness.get_by_role_and_label(Role::Button, "Visualization settings").click();
    harness.run_steps(SETTLE_FRAMES);

    assert!(tab(&harness, "Visualization settings") && !tab(&harness, "Environment settings"), "the clicked tab is highlighted");
    let heading = harness.get_by_label("VISUALIZATION SETTINGS").rect();
    assert!(harness.ctx.content_rect().contains_rect(heading), "the page scrolled to Visualization settings");

    // Scroll back up a little: the Camera or Post effects heading is the one passed last
    let over_page = heading.center();
    harness.hover_at(over_page);
    for _ in 0..40 {
        harness.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, 60.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        harness.run_steps(1);
    }
    harness.run_steps(12);

    assert!(tab(&harness, "Environment settings"), "back at the top, Environment settings is highlighted again");
    assert!(!tab(&harness, "Visualization settings"));
}
