//! The Clone tool marks its source in the 2D view where the engine says it is, also on the texture's far edge, and
//! forgets it when another texture set becomes active.

use egui::Pos2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use snipetexture_engine::execute;
use snipetexture_ui_egui::SnipeTextureApp;
use snipetexture_ui_egui::state::ViewLayout;

/// The sample project's atlas side in texels: the 2D view's document units
const ATLAS: u32 = 256;

fn clone_app() -> Harness<'static, SnipeTextureApp> {
    let session = snipetexture_engine::sample_session(256, 64).unwrap();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|cc| SnipeTextureApp::new(cc, session));
    harness.state_mut().ui.layout = ViewLayout::Only2D;
    execute(&mut harness.state_mut().session, "tool.clone", &serde_json::Value::Null).unwrap();
    harness.run_steps(4);
    harness
}

fn set_source(harness: &mut Harness<'_, SnipeTextureApp>, uv: [f32; 2]) {
    execute(&mut harness.state_mut().session, "tool.cloneSource", &json!({ "uv": uv })).unwrap();
    harness.run_steps(3);
}

/// Centres of the crosshair circles in the last frame
fn markers(harness: &Harness<'_, SnipeTextureApp>) -> Vec<Pos2> {
    fn walk(shape: &Shape, out: &mut Vec<Pos2>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| walk(shape, out)),
            Shape::Circle(circle) if circle.radius == MARKER_RADIUS && (circle.stroke.width - MARKER_STROKE).abs() < 1e-3 => out.push(circle.center),
            _ => {}
        }
    }
    let mut out = Vec::new();
    harness.output().shapes.iter().for_each(|clipped| walk(&clipped.shape, &mut out));
    out
}

fn marker_at(harness: &Harness<'_, SnipeTextureApp>) -> Pos2 {
    let found = markers(harness);
    assert_eq!(found.len(), 1, "one crosshair: {found:?}");
    found[0]
}

/// The engine's marker point (texture coordinates) for the source set now, with no pointer over the view.
fn engine_marker(harness: &Harness<'_, TextureCraftApp>) -> [f32; 2] {
    let uv = harness.state().session.clone_source_marker_uv(None).expect("a source is set");
    [uv.x, uv.y]
}

/// Screen points per unit of texture coordinate in the 2D view as it is drawn now (it is not turned in these tests).
fn points_per_uv(harness: &Harness<'_, TextureCraftApp>) -> f32 {
    (crate::uv_view_on_screen(harness).zoom * f64::from(ATLAS)) as f32
}

#[test]
fn the_2d_view_draws_a_crosshair_at_the_clone_source() {
    let mut harness = clone_app();
    assert!(markers(&harness).is_empty(), "no source, no crosshair");
    set_source(&mut harness, [0.25, 0.5]);
    let (left, left_uv) = (marker_at(&harness), engine_marker(&harness));
    set_source(&mut harness, [0.5, 0.5]);
    let (middle, middle_uv) = (marker_at(&harness), engine_marker(&harness));
    set_source(&mut harness, [0.5, 0.25]);
    let (top, top_uv) = (marker_at(&harness), engine_marker(&harness));

    let scale = points_per_uv(&harness);
    let across = (middle.x - left.x, (middle_uv[0] - left_uv[0]) * scale);
    assert!((across.0 - across.1).abs() < 0.5 && across.0 > 0.0, "the crosshair sits at the engine's u through the view: {across:?}");
    assert!((left.y - middle.y).abs() < 0.5, "same texture row: {left:?} {middle:?}");
    let down = (middle.y - top.y, (middle_uv[1] - top_uv[1]) * scale);
    assert!((down.0 - down.1).abs() < 0.5 && down.0 > 0.0, "the crosshair sits at the engine's v through the view: {down:?}");
    assert!((top.x - middle.x).abs() < 0.5, "same texture column: {top:?} {middle:?}");
}

#[test]
fn the_2d_view_draws_the_crosshair_for_a_source_on_the_far_edge() {
    let mut harness = clone_app();
    set_source(&mut harness, [0.5, 0.5]);
    let (middle, middle_uv) = (marker_at(&harness), engine_marker(&harness));
    set_source(&mut harness, [1.0, 0.5]);
    let (edge, edge_uv) = (marker_at(&harness), engine_marker(&harness));
    set_source(&mut harness, [0.5, 1.0]);
    let (bottom, bottom_uv) = (marker_at(&harness), engine_marker(&harness));

    let scale = points_per_uv(&harness);
    assert!(edge.x > middle.x, "the edge source sits right of the middle, not wrapped to the left edge: {edge:?} {middle:?}");
    assert!(((edge.x - middle.x) - (edge_uv[0] - middle_uv[0]) * scale).abs() < 0.5, "at the engine's far-edge u: {edge:?} {middle:?}");
    assert!(bottom.y > middle.y, "v = 1.0 shows too, below the middle: {bottom:?} {middle:?}");
    assert!(((bottom.y - middle.y) - (bottom_uv[1] - middle_uv[1]) * scale).abs() < 0.5, "at the engine's far-edge v: {bottom:?} {middle:?}");
}

#[test]
fn switching_the_texture_set_removes_the_clone_source_and_its_crosshair() {
    let mut harness = clone_app();
    set_source(&mut harness, [0.5, 0.5]);
    assert_eq!(markers(&harness).len(), 1);
    let other = if harness.state().session.ts() == 0 { 1 } else { 0 };
    execute(&mut harness.state_mut().session, "textureSet.select", &json!({ "ts": other })).unwrap();
    harness.run_steps(3);
    assert!(harness.state().session.tool.clone_source.is_none());
    assert!(markers(&harness).is_empty(), "no crosshair for a source of the other set");
}
