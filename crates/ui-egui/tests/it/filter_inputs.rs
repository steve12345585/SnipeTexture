//! Filter image inputs in Properties: Warp's Custom Noise slot shows only in its source mode and sets the input it reads

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use snipetexture_engine::core::{LayerId, ProceduralKind, Source};
use snipetexture_ui_egui::SnipeTextureApp;

use crate::filter_support::{WINDOW_HEIGHT, along, app_with, click_at, lowest, pick};

/// The source effect `effect` holds in its input `id`
fn input(harness: &Harness<'_, SnipeTextureApp>, effect: LayerId, id: &str) -> Option<Source> {
    harness.state().session.doc.project.effect(effect).unwrap().1.inputs.get(id).cloned()
}

/// A click on the control of `role` named `label` (the lowest, where a list above shows the same name)
fn click(harness: &mut Harness<'_, SnipeTextureApp>, role: Role, label: &str) {
    let at = lowest(harness, role, label).center();
    click_at(harness, at);
}

/// Warp's Custom Noise slot is absent until Source Mode is Custom Noise; its gray ramp then sets the input, and a picked pattern's Scale sets the pattern
#[test]
fn the_custom_noise_slot_follows_the_source_mode() {
    let (mut harness, effect) = app_with("warp", "mask", WINDOW_HEIGHT);
    assert!(harness.query_by_role_and_label(Role::ComboBox, "Custom Noise").is_none(), "no slot in the default mode");

    pick(&mut harness, "Default Noise", "Custom Noise");

    let ramp = harness.get_by_role_and_label(Role::Slider, "Custom Noise").rect();
    click_at(&mut harness, along(ramp, 0.25));

    let Some(Source::Uniform([gray, ..])) = input(&harness, effect, "customNoise") else { panic!("expected a uniform input") };
    assert!((gray - 0.25).abs() < 0.05, "{gray}");

    let slot = lowest(&harness, Role::ComboBox, "Custom Noise");
    click_at(&mut harness, slot.center());
    click_lowest(&mut harness, "Clouds");

    let Some(Source::Procedural { pattern, .. }) = input(&harness, effect, "customNoise") else { panic!("a procedural custom noise") };

    let scale = harness.get_by_role_and_label(Role::Slider, "Scale").rect();
    click_at(&mut harness, along(scale, 0.0));

    let Some(Source::Procedural { pattern: scaled, .. }) = input(&harness, effect, "customNoise") else { panic!("still a procedural") };
    assert!(scaled.scale < pattern.scale, "{} -> {}", pattern.scale, scaled.scale);
}

/// Attributes is closed at first; a click on the filter card's last row shows the filter's read-only rows in the card, above the input cards; another hides them
#[test]
fn the_attributes_row_opens_on_a_click() {
    let (mut harness, _) = app_with("bevelSmooth", "mask", WINDOW_HEIGHT);
    let category = "Category: Filter";
    assert!(harness.query_by_label(category).is_none(), "closed by default");

    let band = topmost(&harness, Role::Button, "Attributes");
    assert!(band.bottom() < lowest(&harness, Role::ComboBox, "Distance Map").top(), "above the input's card");

    click_at(&mut harness, band.center());

    assert!(harness.query_by_label(category).is_some());
    assert!(harness.query_by_label("Description: Draws a smooth ramp from the edge of the shapes.").is_some());
    assert!(harness.query_by_label("Tags: bevel, edge, ramp").is_some());
    assert!(harness.query_by_label("Size: 256 × 256").is_some(), "the texture set's size");
    assert!(harness.get_by_label(category).rect().top() > band.bottom(), "the rows hang under the row");
    assert!(harness.get_by_label(category).rect().bottom() < lowest(&harness, Role::ComboBox, "Distance Map").top(), "inside the filter card");

    click_at(&mut harness, band.center());

    assert!(harness.query_by_label(category).is_none());
}

/// An open section that makes the panel scroll keeps its rows in place from frame to frame (the scroll bar refits no row)
#[test]
fn the_sheet_keeps_its_layout_when_the_scroll_bar_comes_in() {
    let (mut harness, _) = app_with("bevelSmooth", "mask", WINDOW_HEIGHT);
    let attributes = topmost(&harness, Role::Button, "Attributes").center();
    click_at(&mut harness, attributes);
    let layout = |harness: &Harness<'_, SnipeTextureApp>| -> Vec<egui::Rect> {
        harness.query_all_by_role(Role::ComboBox).chain(harness.query_all_by_role(Role::Button)).map(|node| node.rect()).collect()
    };
    let first = layout(&harness);

    for frame in 0..3 {
        harness.run_steps(1);

        assert_eq!(layout(&harness), first, "frame {frame}");
    }
}
