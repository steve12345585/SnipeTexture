//! Display Settings > Environment: the environment picker with its drop slot, the slider ranges, the shadow gate, and the section greyed in mesh-map views.

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::json;
use snipetexture_engine::core::project::DisplaySettings;
use snipetexture_ui_egui::docking::Panel;
use snipetexture_ui_egui::shelf::{Asset, ShelfDrag};
use snipetexture_ui_egui::{SnipeTextureApp, menus};

const SETTLE: usize = 3;

fn app() -> Harness<'static, SnipeTextureApp> {
    let session = snipetexture_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 1400.0))
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|cc| SnipeTextureApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.run_steps(4);
    // Display Settings sits in the icon column: Window ▸ Views shows it in its flyout
    let ctx = h.ctx.clone();
    texturecraft_ui_egui::menus::invoke(h.state_mut(), &ctx, "ui.view.display");
    h.run_steps(4);
    h
}

fn display(h: &Harness<'_, SnipeTextureApp>) -> DisplaySettings {
    h.state().session.doc.project.display.clone()
}

/// Drags the slider labelled `label` from 60 pixels in to `x` pixels from its left end (past its right end: to the end, left of its left end: to the start)
fn drag(h: &mut Harness<'_, SnipeTextureApp>, label: &str, x: f32) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(SETTLE);
    h.get_by_role_and_label(Role::Slider, label).focus();
    h.run_steps(2);
    h.key_press(key);
    h.run_steps(SETTLE);
}

/// The value fields of the page, as shown
fn values(h: &Harness<'_, SnipeTextureApp>) -> Vec<String> {
    h.get_all_by_role(Role::TextInput).filter_map(|node| node.value()).collect()
}

#[test]
fn the_sliders_clamp_drags_to_their_supported_ranges() {
    let mut h = app();

    press(&mut h, "Environment Opacity", egui::Key::End);
    assert!(display(&h).env_opacity >= 1.0, "opacity ends at the top of its range");

    press(&mut h, "Environment Blur", egui::Key::End);
    assert!(display(&h).env_blur >= 1.0, "blur ends at the top of its range");

    press(&mut h, "Environment Exposure (EV)", egui::Key::End);
    let highest = display(&h).env_exposure;
    assert!(highest > 0.0, "exposure reaches its upper limit: {highest}");
    press(&mut h, "Environment Exposure (EV)", egui::Key::Home);
    let lowest = display(&h).env_exposure;
    assert!(lowest < 0.0 && lowest == -highest, "exposure reaches the opposite limit: {lowest} against {highest}");
}

#[test]
fn the_slot_shows_the_environment_name_and_the_picker_lists_thumbnails() {
    let mut h = app();
    slot(&h).scroll_to_me();
    h.run_steps(SETTLE);
    slot(&h).click();
    h.run_steps(SETTLE);

    assert!(h.get_all_by_role(Role::TextInput).any(|node| node.value().as_deref() == Some("environment ")), "the query starts as in the reference");
    h.get_by_label("reset query to default");
    for name in snipetexture_render::ibl::ENVIRONMENTS {
        assert!(h.query_all_by_label(name).next().is_some(), "{name} is offered");
    }
    h.get_by_label("Night").click();
    h.run_steps(SETTLE);
    assert_eq!(display(&h).environment, "Night");
    // The slot is a picker field: the environment it shows is the field's value
    assert_eq!(h.get_by_role_and_label(Role::ComboBox, "Environment Map").value().as_deref(), Some("Night"), "the slot now names it");
}

#[test]
fn an_image_dropped_on_the_slot_becomes_the_environment() {
    let mut h = app();
    let mut hdr = Vec::new();
    let img = image::Rgb32FImage::from_fn(8, 4, |_, y| image::Rgb([if y < 2 { 10.0 } else { 0.5 }; 3]));
    image::DynamicImage::ImageRgb32F(img).write_to(&mut std::io::Cursor::new(&mut hdr), image::ImageFormat::Hdr).unwrap();
    let name = h.state_mut().session.import_resource_bytes("sky.hdr", hdr).unwrap();
    h.run_steps(SETTLE);

    // A press in the Assets panel closes the flyout, as any press outside it does: the panel is dragged out by its
    // grip first, so it stays open beside the Assets panel through the drag
    let grip = h.get_by_role_and_label(Role::Tab, "Display Settings").rect().center();
    float_by_grip(&mut h, grip, egui::pos2(800.0, 500.0));
    assert!(h.state().ui.flyout.is_none() && h.state().ui.dock.is_visible(Panel::Display), "Display Settings floats");

    slot(&h).scroll_to_me();
    h.run_steps(SETTLE);
    let at = slot(&h).rect().center();
    crate::shelf_drop::drop_asset(&mut h, Asset::Texture(name.clone()), at);
    h.run_steps(SETTLE);

    assert_eq!(display(&h).environment, format!("resource:{name}"));
    assert_eq!(h.get_by_role_and_label(Role::ComboBox, "Environment Map").value().as_deref(), Some(name.as_str()), "the slot names the image");
}

#[test]
fn the_environment_section_is_greyed_while_a_mesh_map_shows() {
    let mut h = app();
    slot(&h).scroll_to_me();
    h.run_steps(SETTLE);
    assert!(!slot(&h).accesskit_node().is_disabled());

    h.state_mut().run("viewport.view", json!({"mode": "map:ambientOcclusion"}));
    h.run_steps(SETTLE);
    assert!(slot(&h).accesskit_node().is_disabled(), "the slot is greyed in a mesh-map mode");
    assert!(h.get_by_role_and_label(Role::CheckBox, "Cast shadows").accesskit_node().is_disabled(), "so is the rest of the section");

    h.state_mut().run("viewport.view", json!({"mode": "material"}));
    h.run_steps(SETTLE);
    assert!(!h.get_by_role_and_label(Role::Button, "Studio Soft").accesskit_node().is_disabled());
}

#[test]
fn settings_general_has_a_working_background_color_with_two_eyedroppers() {
    let mut h = app();
    let ctx = h.ctx.clone();
    menus::invoke(h.state_mut(), &ctx, "ui.settings");
    h.run_steps(4);

    for side in ["Top background", "Bottom background"] {
        let label = format!("Pick the {side} Color from the Screen");
        let button = h.get_by_role_and_label(Role::Button, &label);
        assert!(!button.accesskit_node().is_disabled(), "the {side} eyedropper works");
        button.hover();
        h.run_steps(30);
        assert_eq!(h.query_all_by_label(&label).count(), 1, "the {side} eyedropper shows no tooltip, as in the reference");
    }
    let [top, bottom] = h.state().ui.prefs.background;
    let srgb = |linear: [f32; 3]| linear.map(|v| (snipetexture_engine::texel::linear_to_srgb(v) * 255.0 + 0.5) as u8);
    assert_eq!((srgb(top), srgb(bottom)), ([0x24, 0x24, 0x25], [0x24, 0x24, 0x25]), "the default is #242425");

    // A colour set in the window applies with OK
    h.state_mut().ui.windows.settings_draft.as_mut().unwrap().prefs.background[0] = [0.5, 0.2, 0.1];
    h.run_steps(2);
    h.get_by_label("OK").click();
    h.run_steps(4);
    assert_eq!(h.state().ui.prefs.background[0], [0.5, 0.2, 0.1]);
    assert_eq!(h.state().ui.prefs.background[1], bottom, "the bottom color is its own");
}

/// The dropdown that shows `value`
fn dropdown<'a>(h: &'a Harness<'_, SnipeTextureApp>, value: &str) -> egui_kittest::Node<'a> {
    h.get_all_by_role(Role::ComboBox).find(|node| node.value().as_deref() == Some(value)).unwrap_or_else(|| panic!("a dropdown showing {value}"))
}

#[test]
fn environment_alignment_offers_world_and_camera_and_applies() {
    let mut h = app();
    assert!(!dropdown(&h, "World").accesskit_node().is_disabled(), "the alignment works now");
    dropdown(&h, "World").scroll_to_me();
    h.run_steps(SETTLE);
    dropdown(&h, "World").click();
    h.run_steps(SETTLE);
    assert!(h.query_all_by_label("World").next().is_some() && h.query_all_by_label("Camera").next().is_some(), "both alignments are offered");
    h.get_by_label("Camera").click();
    h.run_steps(SETTLE);
    assert_eq!(display(&h).env_alignment, snipetexture_engine::core::project::EnvAlignment::Camera);
    dropdown(&h, "Camera");
}

#[test]
fn the_shadow_quality_rows_work_only_while_shadows_are_on() {
    use snipetexture_engine::core::project::ShadowMode;

    let mut h = app();
    assert!(!display(&h).shadows);
    h.get_by_role_and_label(Role::CheckBox, "Cast shadows").scroll_to_me();
    h.run_steps(SETTLE);
    assert!(h.get_by_role_and_label(Role::ComboBox, "Computation mode").accesskit_node().is_disabled(), "Computation mode waits for Shadows");
    assert!(h.get_by_role_and_label(Role::Slider, "Shadows opacity").accesskit_node().is_disabled(), "Shadows opacity waits for Shadows");

    h.get_by_role_and_label(Role::CheckBox, "Cast shadows").click();
    h.run_steps(SETTLE);
    assert!(display(&h).shadows);
    assert!(!h.get_by_role_and_label(Role::ComboBox, "Computation mode").accesskit_node().is_disabled());
    assert!(!h.get_by_role_and_label(Role::Slider, "Shadows opacity").accesskit_node().is_disabled());

    let before = display(&h).shadow_opacity;
    press(&mut h, "Shadows opacity", egui::Key::Home);
    assert!(display(&h).shadow_opacity < before, "the slider sets the opacity");
}
