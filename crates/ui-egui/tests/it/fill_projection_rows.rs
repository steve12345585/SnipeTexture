//! A fill's Fill section shows the rows its projection has, keeps the tiling of an axis a size edit leaves alone, and its resets put back what each covers

use egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use snipetexture_engine::core::{Fill, LayerId, Projection, ShapeCrop};
use snipetexture_ui_egui::SnipeTextureApp;

use crate::fill_support::{click_label, click_node, fill_app, fill_of};
use crate::filter_support::click_at;
use crate::{PROPERTIES_WINDOW, SETTLE_FRAMES};

/// The app with a new fill layer (projected as `projection`) selected in Properties, and its layer id
fn app_with_fill(projection: &str) -> (Harness<'static, SnipeTextureApp>, u64) {
    let (harness, LayerId(layer)) = fill_app(json!({}), Some(projection), None, PROPERTIES_WINDOW);
    (harness, layer)
}

/// The fill layer's projection as the document holds it
fn projection(harness: &Harness<'_, SnipeTextureApp>, layer: u64) -> Projection {
    fill(harness, layer).projection
}

/// The fill layer as the document holds it
fn fill(harness: &Harness<'_, SnipeTextureApp>, layer: u64) -> Fill {
    fill_of(harness, LayerId(layer))
}

/// Whether the `role` named `label` shows
fn shows(harness: &Harness<'_, TextureCraftApp>, role: Role, label: &str) -> bool {
    harness.query_by_role_and_label(role, label).is_some()
}

#[test]
fn each_projection_shows_its_own_rows() {
    let shows = |harness: &Harness<'_, SnipeTextureApp>, label: &str| harness.query_by_label(label).is_some();

    let (harness, _) = app_with_fill("planar");
    let planar = [
        (Role::Switch, "Depth culling"),
        (Role::Switch, "Backface culling"),
        (Role::Slider, "Angle"),
        (Role::ComboBox, "Shape crop"),
        (Role::SpinButton, "Offset X"),
        (Role::SpinButton, "Rotation Y"),
        (Role::SpinButton, "Scale Z"),
    ];
    for (role, label) in planar {
        assert!(shows(&harness, role, label), "planar: {label}");
    }

    assert!(!shows(&harness, Role::Button, "Reset frame"), "planar has no frame to reset");

    let (harness, _) = app_with_fill("warp");

    // A warp's 3D projection settings are its frame's: where its centre is, its turn and its size
    let warp = [
        (Role::Slider, "Depth"),
        (Role::Button, "Reset frame"),
        (Role::Switch, "Depth culling"),
        (Role::SpinButton, "Offset X"),
        (Role::SpinButton, "Rotation X"),
        (Role::SpinButton, "Scale X"),
    ];
    for (role, label) in warp {
        assert!(shows(&harness, role, label), "warp: {label}");
    }

    assert!(!shows(&harness, Role::Switch, "Backface culling"), "a warp has no backface culling");

    let (harness, _) = app_with_fill("cylindrical");
    let cylindrical = [(Role::Slider, "Angle"), (Role::Switch, "Backface culling"), (Role::ComboBox, "Shape crop"), (Role::SpinButton, "Offset X")];
    for (role, label) in cylindrical {
        assert!(shows(&harness, role, label), "cylindrical: {label}");
    }

    assert!(!shows(&harness, Role::Switch, "Depth culling"));

    let (harness, _) = app_with_fill("triplanar");
    assert!(shows(&harness, Role::Slider, "Hardness"), "tri-planar blends its sides by Hardness");
    assert!(!shows(&harness, Role::ComboBox, "UV Wrap"), "tri-planar has no tile to repeat");
    assert!(!shows(&harness, Role::Switch, "Backface culling"));

    let (mut harness, layer) = app_with_fill("uvTile");
    let picked = harness.get_by_role_and_label(Role::ComboBox, "Projection").accesskit_node().value();
    assert_eq!(picked.as_deref(), Some("Fill (Match per UV Tile)"));
    assert!(!shows(&harness, Role::Slider, "Rotation"), "per UV tile there is nothing to place");
    assert!(shows(&harness, Role::ComboBox, "Filtering"), "its images are still filtered");

    click_node(&mut harness, Role::ComboBox, "Filtering");
    click_node(&mut harness, Role::ListBoxOption, "Nearest");

    assert_eq!(fill(&harness, layer).sampling.filtering, snipetexture_engine::core::Filtering::Nearest);
}

#[test]
fn changing_one_physical_size_preserves_the_other_axes_tiling() {
    let (mut harness, layer) = app_with_fill("planar");
    let tiling = [1.23456, 2.34567];
    harness.state_mut().run("layer.fill.projection", json!({"layer": layer, "tiling": tiling}));
    harness.run_steps(SETTLE_FRAMES);
    click_label(&mut harness, "Physical size");

    // Unequal tiling starts unlinked, so the first size field moves alone
    click_node(&mut harness, Role::SpinButton, "Size (cm) 1");
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    harness.event(egui::Event::Text("50".into()));
    harness.run_steps(1);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(SETTLE_FRAMES);

    let Projection::Planar { uv, .. } = projection(&harness, layer) else { panic!("still planar") };

    assert_ne!(uv.tiling[0], tiling[0]);
    assert_eq!(uv.tiling[1], tiling[1]);
}

#[test]
fn culling_toggles_change_the_projection() {
    let (mut harness, layer) = app_with_fill("planar");
    click_label(&mut harness, "Depth culling");
    click_label(&mut harness, "Backface culling");
    let Projection::Planar { projector, .. } = projection(&harness, layer) else { panic!("still planar") };

    assert!(!projector.depth.on, "a new planar starts depth culled; the toggle turns it off");
    assert!(projector.backface.on);
}

/// What the Depth culling row's i says on hover
const DEPTH_CULLING_TIP: &str = "Paints only the surface the projector sees first; parts hidden behind it stay unpainted.";

/// What the Backface culling row's i says on hover
const BACKFACE_CULLING_TIP: &str = "Leaves out faces turned away from the projector, so the fill doesn't run onto their back.";

/// A point away from the Properties panel, where the pointer leaves no tooltip
const AWAY_FROM_PANEL: egui::Pos2 = egui::pos2(800.0, 500.0);

/// Frames for the pointer to rest long enough for a tooltip
const TOOLTIP_FRAMES: usize = 60;

/// Room the i's tooltip leaves at the panel's right edge for the values
const TIP_VALUE_ROOM: f32 = 70.0;

#[test]
fn the_culling_rows_i_explains_the_row_on_hover_without_covering_its_values() {
    let (mut harness, layer) = app_with_fill("planar");

    // The i ends on the panel's right edge, where the values end
    let panel_right = harness.get_by_label(DEPTH_CULLING_TIP).rect().right();
    for (tip, row) in [(DEPTH_CULLING_TIP, "Depth culling"), (BACKFACE_CULLING_TIP, "Backface culling")] {
        let info = harness.get_by_label(tip).rect();
        let switch = harness.get_by_label(row).rect();

        assert!(info.left() >= switch.right() && (info.center().y - switch.center().y).abs() < 1.0, "{row}: the i sits at its row's end");
        assert_eq!(info.right(), panel_right, "{row}: on the panel's right edge");
        assert_eq!(harness.query_all_by_label(tip).count(), 1, "{row}: no tooltip before the hover");

        harness.hover_at(info.center());
        harness.run_steps(TOOLTIP_FRAMES);
        let shown = harness.query_all_by_label(tip).map(|node| node.rect()).find(|rect| *rect != info);
        let Some(shown) = shown else { panic!("{row}: hovering the i shows its tooltip") };
        assert!(shown.top() >= info.bottom() - 2.0, "{row}: the tooltip hangs under the row");
        assert!(shown.right() <= panel_right - TIP_VALUE_ROOM, "{row}: the tooltip ends before the value column");

        harness.hover_at(AWAY_FROM_PANEL);
        harness.run_steps(SETTLE_FRAMES);
    }

    // The i only explains: a click on it changes nothing
    let before = projection(&harness, layer);
    let info = harness.get_by_label(DEPTH_CULLING_TIP).rect().center();
    click_at(&mut harness, info);

    assert_eq!(projection(&harness, layer), before);
}

/// What a warp's Depth row says on its i
const WARP_DEPTH_TIP: &str = "How far the warp projection reaches into the mesh, in front of and behind its frame, in lengths of the frame's longer side. It bounds the fill only when cropped to its shape.";

#[test]
fn shape_crop_sits_beside_its_label_and_a_warps_depth_explains_itself() {
    let (harness, _) = app_with_fill("warp");

    // Beside its label like Filtering, not under a stacked label at the panel's full width
    let crop = harness.get_by_label("Extends Outside Shape").rect();
    let filtering = harness.get_by_label("Bilinear | HQ").rect();

    assert!((crop.left() - filtering.left()).abs() < 0.5, "Shape crop's list starts on the controls column: {crop:?} vs {filtering:?}");
    assert!((crop.width() - filtering.width()).abs() < 0.5, "and is as wide as Filtering's");

    // Depth, not "Projection Depth": its i, on its row, tells it apart from Depth culling
    let info = harness.get_by_label(WARP_DEPTH_TIP).rect();
    let depth = harness.get_by_label("Depth").rect();
    assert!((info.center().y - depth.center().y).abs() < 1.0 && info.right() <= depth.left() + 1.0, "the i sits left of Depth");
    assert!(harness.query_by_label("Projection Depth").is_none());
}

#[test]
fn shape_crop_is_picked_from_its_list() {
    // Tri-planar's Shape crop sits highest in the panel, in view
    let (mut harness, layer) = app_with_fill("triplanar");
    click_label(&mut harness, "Extends Outside Shape");
    click_label(&mut harness, "Cropped to Shape");
    let Projection::Triplanar { projector, .. } = projection(&harness, layer) else { panic!("still tri-planar") };

    assert_eq!(projector.crop, ShapeCrop::Cropped);
}

#[test]
fn triplanar_hardness_runs_from_soft_to_the_hardest_blend() {
    let (mut harness, layer) = app_with_fill("triplanar");
    let track = harness.get_by_label("Hardness").rect();
    click_at(&mut harness, egui::pos2(track.right() - 1.0, track.center().y));
    let Projection::Triplanar { sharpness, .. } = projection(&harness, layer) else { panic!("still tri-planar") };

    assert!(sharpness > 48.0, "Hardness 1 is the hardest blend, 64: {sharpness}");

    click_at(&mut harness, egui::pos2(track.left() + 1.0, track.center().y));
    let Projection::Triplanar { sharpness, .. } = projection(&harness, layer) else { panic!("still tri-planar") };
    assert!(sharpness < 1.5, "Hardness 0 is the softest, 1: {sharpness}");
}

#[test]
fn reset_frame_puts_a_warps_corners_back() {
    let (mut harness, layer) = app_with_fill("warp");
    let pulled = json!({"layer": layer, "warpCorners": [[-0.7, 0.6], [0.5, 0.5], [0.5, -0.5], [-0.5, -0.5]]});
    snipetexture_engine::execute(&mut harness.state_mut().session, "layer.fill.projection", &pulled).unwrap();
    harness.run_steps(SETTLE_FRAMES);

    click_label(&mut harness, "Reset frame");
    let Projection::Warp { corners, .. } = projection(&harness, layer) else { panic!("still a warp") };

    assert_eq!(corners, Projection::FRAME_CORNERS);
}

#[test]
fn the_3d_projection_settings_fold_away() {
    let (mut harness, _) = app_with_fill("spherical");

    assert!(harness.query_by_label("Scale X").is_some(), "the band starts open");

    click_label(&mut harness, "3D projection settings");

    assert!(harness.query_by_label("Scale X").is_none());
    assert!(harness.query_by_label("Spherical projection").is_some(), "the rows above it stay");
}

#[test]
fn the_fill_caption_resets_the_whole_fill_section_to_its_projections_defaults_in_one_undo_step() {
    use snipetexture_engine::core::{Filtering, Sampling};
    let (mut harness, layer) = app_with_fill("planar");
    harness.state_mut().run("layer.fill.projection", json!({"layer": layer, "tiling": 3, "filtering": "nearest", "shapeCrop": "cropped", "symmetry": true}));
    harness.run_steps(SETTLE_FRAMES);
    let changed = fill(&harness, layer);

    // The Filtering and edges reset puts back only that section's rows
    // The pointer rests on the section's header first, as a user's does on the way to its reset
    let header = harness.query_all_by_label("Filtering and edges").find_map(|node| node.accesskit_node().bounding_box());
    if let Some(header) = header {
        harness.hover_at(egui::pos2(((header.x0 + header.x1) / 2.0) as f32, ((header.y0 + header.y1) / 2.0) as f32));
        harness.run_steps(SETTLE_FRAMES);
    }
    click_node(&mut harness, Role::Button, "Reset Filtering and edges");
    let after_band = fill(&harness, layer);

    assert_eq!((after_band.sampling.filtering, crop(&after_band.projection)), (Filtering::default(), Some(ShapeCrop::default())));
    assert!(
        matches!(&after_band.projection, Projection::Planar { uv, .. } if uv.tiling == [3.0, 3.0]),
        "the projection stays planar with its tiling: {:?}",
        after_band.projection
    );
    assert!(harness.get_by_role_and_label(Role::Button, "Reset Filtering and edges").accesskit_node().is_disabled(), "at its defaults it is inert");

    // The Fill section's reset puts back the whole section
    click_node(&mut harness, Role::Button, "Reset Fill");
    let after = fill(&harness, layer);

    assert!(
        matches!(after.projection, Projection::Planar { scale, uv, placed: None, .. } if scale == 1.0 && uv == Default::default()),
        "still planar, at a new planar's defaults: {:?}",
        after.projection
    );
    assert_eq!(after.sampling, Sampling { symmetry: changed.sampling.symmetry, ..Sampling::default() }, "the symmetry stays");
    assert!(harness.get_by_role_and_label(Role::Button, "Reset Fill").accesskit_node().is_disabled(), "at the defaults it is inert");

    let reset = harness.get_by_role_and_label(Role::Button, "Reset Fill").rect().center();
    click_at(&mut harness, reset);
    harness.run_steps(SETTLE_FRAMES);

    assert_eq!(fill(&harness, layer), after, "a click at the defaults changes nothing");

    harness.state_mut().run("edit.undo", json!({}));

    assert_eq!(fill(&harness, layer), after_band, "one undo step brings the whole section back");
}

/// A click from one typed number field to the next types into the one clicked: the field after it keeps its own value
#[test]
fn a_click_from_one_typed_field_to_the_next_types_into_the_one_clicked() {
    let (mut harness, _) = app_with_fill("planar");
    let value = |harness: &Harness<'_, SnipeTextureApp>, label: &str| harness.get_by_label(label).accesskit_node().numeric_value().unwrap();
    let untouched = value(&harness, "Offset Z");

    click_label(&mut harness, "Offset X");
    harness.event(egui::Event::Text("0.1".into()));
    harness.run_steps(SETTLE_FRAMES);
    click_label(&mut harness, "Offset Y");
    harness.event(egui::Event::Text("0.2".into()));
    harness.run_steps(SETTLE_FRAMES);
    harness.key_press(egui::Key::Enter);
    harness.run_steps(SETTLE_FRAMES);

    assert!((value(&harness, "Offset X") - 0.1).abs() < 1e-4, "the first field took its value");
    assert!((value(&harness, "Offset Y") - 0.2).abs() < 1e-4, "the clicked field took the typing");
    assert_eq!(value(&harness, "Offset Z"), untouched, "the field after it kept its value");
}

/// A projection's Shape crop, if it has a projector
fn crop(projection: &Projection) -> Option<ShapeCrop> {
    match projection {
        Projection::Planar { projector, .. } | Projection::Triplanar { projector, .. } => Some(projector.crop),
        _ => None,
    }
}
