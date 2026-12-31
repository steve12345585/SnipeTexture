//! A paint tool's Properties: one page of sections under jump tabs, Brush · Alpha · (Stencil) · Material

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use snipetexture_engine::execute;
use snipetexture_ui_egui::SnipeTextureApp;

use crate::{BAKE_RESOLUTION, FRAME_SECONDS, STARTUP_FRAMES, TEXTURE_RESOLUTION};

/// A desktop window, with room for the Properties panel and its tabs
const WINDOW: egui::Vec2 = egui::vec2(1400.0, 800.0);

fn paint_harness(tool: &str) -> Harness<'static, SnipeTextureApp> {
    let mut session = snipetexture_engine::sample_session(TEXTURE_RESOLUTION, BAKE_RESOLUTION).unwrap();
    execute(&mut session, "tool.select", &json!({"tool": tool})).unwrap();
    let mut harness = Harness::builder()
        .with_size(WINDOW)
        .with_step_dt(FRAME_SECONDS)
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|cc| SnipeTextureApp::new(cc, session));
    harness.state_mut().ui.prefs.language = "en".into();
    harness.run_steps(STARTUP_FRAMES);
    harness
}

#[test]
fn every_brush_tool_has_a_stencil_tab_and_polygon_fill_none() {
    for tool in ["paint", "eraser", "projection", "smudge", "clone"] {
        let harness = paint_harness(tool);

        assert!(harness.query_by_role_and_label(Role::Tab, "Stencil").is_some(), "{tool}");
    }

    let harness = paint_harness("polygonFill");
    assert!(harness.query_by_role_and_label(Role::Tab, "Stencil").is_none(), "polygon fill paints no strokes");
}
