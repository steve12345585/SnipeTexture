//! Height To Normal's whole-centimetre Surface Size in Properties

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use snipetexture_engine::core::{
    AnisotropicKuwahara, ColorMatch, Filter, HeightToNormal, LayerId, PbrValidate, SourceColorMode, TargetColorMode, ValidationMode,
};
use snipetexture_ui_egui::SnipeTextureApp;

use crate::filter_support::{WINDOW_HEIGHT, along, app_with, click_at, filter_of, undo_depth};

/// Where along Surface Size's track the click lands: away from the default and between whole centimetres, so rounding shows
const OFF_DEFAULT_SHARE: f32 = 0.37;

/// A click on Surface Size that rounds to the centimetres it holds changes nothing, so it adds no undo step
#[test]
fn height_to_normal_click_rounding_to_the_stored_size_adds_no_step() {
    let (mut harness, effect) = app_with("heightToNormal", "mask", WINDOW_HEIGHT);
    let size = harness.get_by_role_and_label(Role::Slider, "Surface Size (cm)").rect();
    click_at(&mut harness, along(size, OFF_DEFAULT_SHARE));
    let (depth, after_first) = (undo_depth(&harness), filter_of(&harness, effect));

    click_at(&mut harness, along(size, OFF_DEFAULT_SHARE));

    assert_eq!(filter_of(&harness, effect), after_first);
    assert_eq!(undo_depth(&harness), depth, "the same whole centimetres again: no new step");
}

/// Height To Normal: its two switches, then whole Surface Size (cm) and Height Depth (cm), or Normal Intensity without world units
#[test]
fn height_to_normal_rows() {
    let (mut harness, effect) = app_with("heightToNormal", "mask", WINDOW_HEIGHT);
    let rows = [
        (Role::CheckBox, "Overwrite Existing Normal"),
        (Role::CheckBox, "Use World Units"),
        (Role::Slider, "Surface Size (cm)"),
        (Role::Slider, "Height Depth (cm)"),
    ]
    .map(|(role, label)| harness.get_by_role_and_label(role, label).rect().center().y);
    assert!(rows.windows(2).all(|pair| pair[0] < pair[1]), "the reference's order: {rows:?}");

    // A click on Surface Size's track sets whole centimetres
    let size = harness.get_by_role_and_label(Role::Slider, "Surface Size (cm)").rect();
    click_at(&mut harness, along(size, OFF_DEFAULT_SHARE));

    let Filter::HeightToNormal(filter) = filter_of(&harness, effect) else { panic!("still Height To Normal") };
    assert!(filter.surface_size != 300.0 && filter.surface_size.fract() == 0.0, "{}", filter.surface_size);
    assert!(harness.query_by_role_and_label(Role::Slider, "Normal Intensity").is_none());

    let overwrite = harness.get_by_role_and_label(Role::CheckBox, "Overwrite Existing Normal").rect();
    click_at(&mut harness, overwrite.center());
    let world = harness.get_by_role_and_label(Role::CheckBox, "Use World Units").rect();
    click_at(&mut harness, world.center());

    let Filter::HeightToNormal(filter) = filter_of(&harness, effect) else { panic!("still Height To Normal") };
    assert_eq!((filter.overwrite, filter.world_units, filter.intensity), (false, false, HeightToNormal::LIBRARY.intensity));
    assert!(harness.query_by_role_and_label(Role::Slider, "Surface Size (cm)").is_none());

    // A click at the left end of Normal Intensity's track reaches 0
    let intensity = harness.get_by_role_and_label(Role::Slider, "Normal Intensity").rect();
    click_at(&mut harness, along(intensity, 0.0));

    let Filter::HeightToNormal(filter) = filter_of(&harness, effect) else { panic!("still Height To Normal") };
    assert!(filter.intensity < 0.5, "{}", filter.intensity);
}

/// The Color Match settings effect `effect` holds now
fn color_match_of(harness: &Harness<'_, SnipeTextureApp>, effect: LayerId) -> ColorMatch {
    let Filter::ColorMatch(matcher) = filter_of(harness, effect) else { panic!("still Color Match") };
    matcher
}

/// Color Match: Source Color Mode (a list: its three words don't fit a switch), Target Color Mode (a switch, a list where its words don't fit), Target Color, Custom Color Variation and its Color Variation card; each mode's color or image slot right under it, clicked through the pointer
#[test]
fn color_match_rows() {
    let (mut harness, effect) = app_with("colorMatch", "content", TALL_WINDOW_HEIGHT);

    // Target Color Mode's control: its switch's segment, or its list where the words don't fit
    let target_mode = |harness: &Harness<'_, SnipeTextureApp>, shown: &str| {
        harness
            .query_all_by(|node| matches!(node.role(), Role::RadioButton | Role::ComboBox) && node.label().as_deref() == Some(shown))
            .map(|node| node.rect())
            .min_by(|a, b| a.top().total_cmp(&b.top()))
            .unwrap()
    };
    let rows = [
        harness.get_by_role_and_label(Role::ComboBox, "Average").rect(),
        target_mode(&harness, "Parameter"),
        harness.get_by_role_and_label(Role::Button, "Target Color").rect(),
        harness.get_by_role_and_label(Role::CheckBox, "Custom Color Variation").rect(),
        harness.get_by_role_and_label(Role::Slider, "Hue").rect(),
        harness.get_by_role_and_label(Role::Slider, "Chroma").rect(),
        harness.get_by_role_and_label(Role::Slider, "Luma").rect(),
    ]
    .map(|rect| rect.center().y);
    assert!(rows.windows(2).all(|pair| pair[0] < pair[1]), "the reference's order: {rows:?}");
    assert!(harness.query_by_role_and_label(Role::Button, "Source Color").is_none(), "Average shows no Source Color");

    pick(&mut harness, "Parameter", "Image Input");

    assert_eq!(color_match_of(&harness, effect).target_mode, TargetColorMode::ImageInput);
    assert!(harness.query_by_role_and_label(Role::Button, "Target Color").is_none(), "the Image Input slot replaces Target Color");

    let shown = harness.query_all_by_label("Image Input").count();
    assert!(shown >= 2, "the mode and its slot: {shown}");

    // The source list's own Parameter row (not a control showing Parameter)
    let list = harness.get_by_role_and_label(Role::ComboBox, "Average").rect();
    click_at(&mut harness, list.center());
    let row = harness
        .query_all_by(|node| !matches!(node.role(), Role::RadioButton | Role::ComboBox) && node.label().as_deref() == Some("Parameter"))
        .map(|node| node.rect())
        .find(|rect| rect.top() >= list.bottom() - 1.0)
        .unwrap();
    click_at(&mut harness, row.center());

    assert_eq!(color_match_of(&harness, effect).source_mode, SourceColorMode::Parameter);

    let source = harness.get_by_role_and_label(Role::Button, "Source Color").rect();
    assert!(source.center().y < target_mode(&harness, "Image Input").center().y, "Source Color right under its mode");

    let luma = harness.get_by_role_and_label(Role::Slider, "Luma").rect();
    click_at(&mut harness, along(luma, 1.0));

    assert!(color_match_of(&harness, effect).luma > 0.95, "{}", color_match_of(&harness, effect).luma);

    let custom = harness.get_by_role_and_label(Role::CheckBox, "Custom Color Variation").rect();
    click_at(&mut harness, custom.center());

    assert!(!color_match_of(&harness, effect).custom_variation);
    assert!(harness.query_by_role_and_label(Role::Slider, "Hue").is_none(), "the Color Variation card goes with its switch");
}
