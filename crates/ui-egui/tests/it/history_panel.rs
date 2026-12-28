//! The History panel: a click on a step goes back or forward to it, the current step is marked and kept in view

use egui::{Event, Key, Modifiers, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use snipetexture_engine::geom::glam::Vec3;
use snipetexture_engine::{Session, execute};
use snipetexture_ui_egui::SnipeTextureApp;
use snipetexture_ui_egui::docking::{Dock, Panel, permissions};

/// Show document history so row clicks exercise the same command dispatch as the application
fn history_harness(session: Session) -> Harness<'static, SnipeTextureApp> {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|context| SnipeTextureApp::new(context, session));
    harness.state_mut().ui.dock.focus(Panel::History);
    harness.run_steps(4);
    crate::show_rail_panel(&mut harness, "ui.view.history", Panel::History);
    harness
}

/// Undo or redo one step from the keyboard, as the Edit menu's shortcuts do
fn press(harness: &mut Harness<'_, SnipeTextureApp>, key: Key) {
    harness.key_press_modifiers(Modifiers::COMMAND, key);
    harness.run_steps(3);
}

/// The labels and bounds of the rows marked as current
fn current_rows(harness: &Harness<'_, SnipeTextureApp>) -> Vec<(String, Rect)> {
    let session = &harness.state().session;
    let undone = session.redo_labels().into_iter().map(|label| format!("{label} (undone)"));
    let names: Vec<String> = session.history_labels().into_iter().chain(undone).chain(["Project opened".to_owned()]).collect();
    harness
        .get_all_by_role(egui::accesskit::Role::ListItem)
        .filter_map(|node| Some((node.accesskit_node().label()?, node.rect(), node.accesskit_node().is_selected() == Some(true))))
        .filter(|(name, _, _)| names.contains(name))
        .collect()
}

/// The labels and shown bounds of the rows the list shows as selected
fn current_rows(harness: &Harness<'_, SnipeTextureApp>) -> Vec<(String, Rect)> {
    history_rows(harness).into_iter().filter(|(_, _, selected)| *selected).map(|(name, rect, _)| (name, rect)).collect()
}

/// Three document rows provide an intermediate target that detects both short and excessive jumps
fn renamed_session() -> Session {
    let mut session = snipetexture_engine::sample_session(256, 64).unwrap();
    for name in ["Step A", "Step B", "Step C"] {
        execute(&mut session, "layer.rename", &json!({"name": name})).unwrap();
    }
    session
}

/// Canceling a preview can be its own undo or part of undoing the first placed point
#[test]
fn history_jump_accounts_for_drafts_with_and_without_an_empty_checkpoint() {
    for placed in [false, true] {
        let mut session = renamed_session();
        let layer = session.selected_layer().unwrap();
        let effect_count = session.doc.project.layer(layer).unwrap().content_effects.len();
        if placed {
            execute(&mut session, "tool.select", &json!({"tool": "path"})).unwrap();
            for point in [Vec3::new(0.2, 0.5, 0.0), Vec3::new(0.5, 0.3, 0.0), Vec3::new(0.8, 0.5, 0.0)] {
                session.append_path_point(point, true);
                session.path_live().unwrap();
            }
        } else {
            execute(&mut session, "tool.path", &json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]]})).unwrap();
            session.move_path_point(0, Vec3::new(0.2, 0.3, 0.0), true);
            session.path_live().unwrap();
        }
        session.path_checkpoint();
        let mut harness = history_harness(session);

        // The list runs oldest first, so the first "Rename layer" row is the oldest step
        harness.get_all_by_label("Rename layer").next().unwrap().click();
        harness.run_steps(3);

        assert_eq!(harness.state().session.doc.project.layer(layer).unwrap().name, "Step A");
        assert_eq!(harness.state().session.history_labels().len(), 1);
        assert_eq!(harness.state().session.redo_labels().len(), 2);
        assert!(harness.state().session.tool.path.points.is_empty());
        assert_eq!(harness.state().session.doc.project.layer(layer).unwrap().content_effects.len(), effect_count);
    }
}

/// A row jump traverses point history, while Ctrl+Z and Ctrl+Y still take one point step
#[test]
fn history_jump_accounts_for_stored_point_edits_without_changing_single_steps() {
    let mut session = renamed_session();
    let layer = session.selected_layer().unwrap();
    let report = execute(&mut session, "tool.path", &json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]], "commit": true})).unwrap();
    execute(&mut session, "path.edit", &json!({"effect": report["committed"]["effect"], "index": 0})).unwrap();
    let original = session.tool.path.points.clone();
    session.move_path_point(0, Vec3::new(0.2, 0.3, 0.0), true);
    session.path_live().unwrap();
    let moved = session.tool.path.points.clone();
    session.move_path_point(0, original[0], true);
    session.path_live().unwrap();
    session.path_checkpoint();
    let done = session.history_labels().len();
    let mut harness = history_harness(session);

    press(&mut harness, Key::Z);
    assert_eq!(harness.state().session.tool.path.points, moved);
    assert_eq!(harness.state().session.history_labels().len(), done);
    press(&mut harness, Key::Y);
    assert_eq!(harness.state().session.tool.path.points, original);
    assert_eq!(harness.state().session.history_labels().len(), done);

    harness.get_by_label("Edit path 1").click();
    harness.run_steps(3);
    assert_eq!(harness.state().session.tool.path.points, original);
    assert_eq!(harness.state().session.history_labels().len(), done);

    // The list runs oldest first, so the first "Rename layer" row is the oldest step
    harness.get_all_by_label("Rename layer").next().unwrap().click();
    harness.run_steps(3);

    assert_eq!(harness.state().session.doc.project.layer(layer).unwrap().name, "Step A");
    assert_eq!(harness.state().session.history_labels().len(), 1);
    assert_eq!(harness.state().session.redo_labels().len(), done - 1);
    assert!(harness.state().session.tool.path.points.is_empty());
}

/// Incomplete filled curves keep point redo separate from the document redo rows
#[test]
fn history_redo_jump_accounts_for_point_steps_without_changing_single_steps() {
    let mut session = snipetexture_engine::sample_session(256, 64).unwrap();
    let layer = session.selected_layer().unwrap();
    let report =
        execute(&mut session, "tool.path", &json!({"uvPoints": [[0.2, 0.5], [0.5, 0.3], [0.8, 0.5]], "closed": true, "fill": true, "commit": true})).unwrap();
    for name in ["Step A", "Step B", "Step C"] {
        execute(&mut session, "layer.rename", &json!({"name": name})).unwrap();
    }
    let done = session.history_labels().len();
    execute(&mut session, "edit.undo", &json!({"steps": 3})).unwrap();
    execute(&mut session, "path.edit", &json!({"effect": report["committed"]["effect"], "index": 0})).unwrap();
    let original = session.tool.path.points.clone();

    // Partial filled shapes do not repaint; their undo/redo leaves document redo available
    for points in [json!([[0.2, 0.5], [0.8, 0.5]]), json!([[0.2, 0.5]]), json!([[0.2, 0.5], [0.8, 0.5]])] {
        session.path_checkpoint();
        execute(&mut session, "tool.path", &json!({"uvPoints": points})).unwrap();
    }
    for _ in 0..3 {
        session.undo().unwrap();
    }
    assert_eq!(session.redo_labels().len(), 3);
    let mut harness = history_harness(session);

    press(&mut harness, Key::Y);
    assert_eq!(harness.state().session.tool.path.points.len(), 2);
    assert_eq!(harness.state().session.history_labels().len(), done - 3);
    press(&mut harness, Key::Z);
    assert_eq!(harness.state().session.tool.path.points, original);
    assert_eq!(harness.state().session.history_labels().len(), done - 3);

    // The last undone row is the newest step, so clicking it redoes up to the end
    harness.get_all_by_label("Rename layer (undone)").last().unwrap().click();
    harness.run_steps(3);

    assert_eq!(harness.state().session.doc.project.layer(layer).unwrap().name, "Step C");
    assert_eq!(harness.state().session.history_labels().len(), done);
    assert!(harness.state().session.redo_labels().is_empty());
    assert!(harness.state().session.tool.path.points.is_empty());
}

/// Returning to the current document row cancels a draft without undoing a document step
#[test]
fn clicking_the_current_history_row_cancels_a_draft() {
    let mut session = snipetexture_engine::sample_session(256, 64).unwrap();
    let layer = session.selected_layer().unwrap();
    let effect_count = session.doc.project.layer(layer).unwrap().content_effects.len();
    execute(&mut session, "tool.path", &json!({"uvPoints": [[0.2, 0.5], [0.8, 0.5]]})).unwrap();
    let mut harness = history_harness(session);

    harness.get_by_label("Project opened").click();
    harness.run_steps(3);

    assert!(harness.state().session.tool.path.points.is_empty());
    assert!(harness.state().session.history_labels().is_empty());
    assert!(harness.state().session.redo_labels().is_empty());
    assert_eq!(harness.state().session.doc.project.layer(layer).unwrap().content_effects.len(), effect_count);
}

#[test]
fn clicking_a_history_step_returns_to_it() {
    let mut session = snipetexture_engine::sample_session(256, 64).unwrap();
    let layer = session.selected_layer().unwrap();
    for name in ["Step A", "Step B", "Step C"] {
        snipetexture_engine::execute(&mut session, "layer.rename", &json!({"layer": layer.0, "name": name})).unwrap();
    }
    let done = session.history_labels().len();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|cc| SnipeTextureApp::new(cc, session));
    h.state_mut().ui.dock.focus(Panel::History);
    h.run_steps(4);
    let name = |h: &Harness<'_, SnipeTextureApp>| h.state().session.doc.project.layers[&layer].name.clone();
    // The first state: everything undone, and listed as undone.
    h.get_by_label("Project opened").click();
    h.run_steps(3);
    assert!(!h.state().session.can_undo());
    assert_eq!(h.state().session.redo_labels().len(), done);
    // The first undone row is the next step: one redo.
    h.get_all_by_label("Rename layer (undone)").next().unwrap().click();
    h.run_steps(3);
    assert_eq!(h.state().session.history_labels().len(), 1);
    assert_eq!(h.state().session.redo_labels().len(), done - 1);
    // The last undone row: all the way forward again.
    h.get_all_by_label("Rename layer (undone)").last().unwrap().click();
    h.run_steps(3);
    assert_eq!(name(&h), "Step C");
    assert!(!h.state().session.can_redo());
}

/// A session `steps` renames long, so its History list is taller than the panel
fn long_session(steps: usize) -> Session {
    let mut session = snipetexture_engine::sample_session(256, 64).unwrap();
    for step in 0..steps {
        execute(&mut session, "layer.rename", &json!({"name": format!("Step {step}")})).unwrap();
    }
    session
}

/// Whether the entire current row is within the History list's viewport
fn current_shown(harness: &Harness<'_, SnipeTextureApp>, name: &str) -> bool {
    let track = harness.get_by_role_and_label(egui::accesskit::Role::ScrollBar, "History scrollbar").rect();

    current_rows(harness)
        .iter()
        .any(|(label, row)| label == name && row.height() > 0.0 && row.height() >= whole && viewport.top() <= row.top() && row.bottom() <= viewport.bottom())
}

/// Scroll the History list back to its first rows with the mouse wheel
fn scroll_to_top(harness: &mut Harness<'_, SnipeTextureApp>) {
    let (_, row) = current_rows(harness)[0];
    harness.hover_at(row.center());
    harness.event(Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, 100_000.0),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(12);
}

/// Once the history is full, a new step keeps the step count and still comes into view
#[test]
fn the_newest_step_shows_past_the_history_cap() {
    let steps = snipetexture_engine::history_limit::DEFAULT_HISTORY_STEPS as usize + 60;
    let mut harness = history_harness(long_session(steps));
    let capped = harness.state().session.history_labels().len();
    assert!(capped < steps, "the history is full");
    scroll_to_top(&mut harness);
    assert!(!current_shown(&harness, "Rename layer"));

    execute(&mut harness.state_mut().session, "layer.add.paint", &json!({})).unwrap();
    harness.run_steps(4);

    let newest = harness.state().session.history_labels().last().cloned().unwrap();
    assert_eq!(harness.state().session.history_labels().len(), capped);
    assert!(current_shown(&harness, &newest));
}

/// A full history with a new step named like the newest one keeps its counts and names, and still comes into view
#[test]
fn a_repeated_step_shows_past_the_history_cap() {
    let mut harness = history_harness(long_session(snipetexture_engine::history_limit::DEFAULT_HISTORY_STEPS as usize));
    let capped = harness.state().session.history_labels();
    scroll_to_top(&mut harness);
    assert!(!current_shown(&harness, "Rename layer"));

    execute(&mut harness.state_mut().session, "layer.rename", &json!({"name": "Once more"})).unwrap();
    harness.run_steps(4);

    assert_eq!(harness.state().session.history_labels(), capped);
    assert!(current_shown(&harness, "Rename layer"));
}

/// A History window short enough to cut many rows off the list
const SHORT_HEIGHT: f32 = 220.0;

/// Show History in a floating window `height` points tall, as dragging its bottom edge does
fn set_history_height(harness: &mut Harness<'_, SnipeTextureApp>, height: f32) {
    let rect = Rect::from_min_size(pos2(960.0, 190.0), vec2(300.0, height));
    let mut workspace = harness.state().ui.dock.workspace().clone();
    workspace.apply_all([Action::float(Panel::History, rect)], false, permissions).unwrap();
    harness.state_mut().ui.dock = Dock::from_value(serde_json::to_value(workspace).unwrap());
}

/// A list shortened on every frame, as a resize by dragging does, keeps the current step on screen without a new step
#[test]
fn a_history_shortened_over_several_frames_keeps_the_current_step_on_screen() {
    let mut harness = history_harness(long_session(STEPS_PAST_THE_PANEL));

    // Each height is more than a row shorter than the one before, from the 380 points the window opens at
    for height in [340.0, 300.0, 260.0, SHORT_HEIGHT] {
        set_history_height(&mut harness, height);
        harness.step();
    }
    harness.run_steps(4);

    assert!(current_shown(&harness, "Rename layer"));
}

/// A list the user scrolled away from the current step stays there when it is made shorter
#[test]
fn shortening_a_scrolled_up_history_keeps_the_scroll() {
    let mut harness = history_harness(long_session(STEPS_PAST_THE_PANEL));
    scroll_to_top(&mut harness);

    set_history_height(&mut harness, SHORT_HEIGHT);
    harness.run_steps(4);

    assert!(!current_shown(&harness, "Rename layer"));
    assert!(harness.query_by_label("Project opened").is_some());
}

/// A History list that moves to another container (rail popup to floating window) still shows the current step
#[test]
fn an_undocked_history_shows_the_newest_step() {
    let session = long_session(STEPS_PAST_THE_PANEL);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|context| SnipeTextureApp::new(context, session));
    harness.run_steps(4);
    let icon = harness.get_all_by_role(egui::accesskit::Role::Button).find(|button| {
        let label = button.accesskit_node().label().unwrap_or_default();
        label == "History" || label.starts_with("History (")
    });
    icon.expect("the History icon on the rail").click();
    harness.run_steps(4);
    assert!(current_shown(&harness, "Rename layer"));

    harness.get_by_label("Undock").click();
    harness.run_steps(4);

    assert!(current_shown(&harness, "Rename layer"));
}

/// Shift+Tab walks from the current step up to the first row, past the rows on screen when the panel opened
#[test]
fn the_keyboard_reaches_rows_scrolled_out_of_view() {
    let mut harness = history_harness(long_session(STEPS_PAST_THE_PANEL));
    let (_, row) = current_rows(&harness)[0];
    harness.get_all_by_label("Rename layer").find(|node| node.rect() == row).unwrap().focus();
    harness.run_steps(2);

    let first_row_focused = |harness: &Harness<'_, SnipeTextureApp>| {
        let screen = harness.ctx.content_rect();
        harness.query_by_label("Project opened").is_some_and(|row| row.accesskit_node().is_focused() && screen.y_range().contains(row.rect().top()))
    };
    // One press per step is enough to reach the first row
    for _ in 0..harness.state().session.history_labels().len() + 1 {
        if first_row_focused(&harness) {
            break;
        }

        harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
        harness.run_steps(2);
    }

    assert!(first_row_focused(&harness));
}
