//! Project templates: File > More Save Options (Save As Template, Save As Copy), the New project
//! list's reference names and the remembered template

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::cell::RefCell;
use std::rc::Rc;
use snipetexture_ui_egui::file_dialogs::{Answer, Request};
use snipetexture_ui_egui::unavailable::NOT_AVAILABLE;
use snipetexture_ui_egui::{SnipeTextureApp, menus};

use super::notices;
use super::temp_dir::TempDir;

fn app() -> Harness<'static, SnipeTextureApp> {
    let session = snipetexture_engine::sample_session(128, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 1200.0))
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|cc| SnipeTextureApp::new(cc, session));
    h.state_mut().ui.prefs.language = "en".into();
    h.state_mut().session.templates.dir = None;
    h.run_steps(4);
    h
}

fn open_more_save_options(h: &mut Harness<'_, SnipeTextureApp>) {
    h.get_by_label("File").click();
    h.run_steps(3);
    h.get_by_label("More Save Options").click();
    h.run_steps(3);
}

/// The `result` of an automation request
fn call(h: &mut Harness<'_, TextureCraftApp>, method: &str, params: Value) -> Value {
    let ctx = h.ctx.clone();
    let reply = texturecraft_ui_egui::control::handle(h.state_mut(), &ctx, method, &params);
    assert_eq!(reply["ok"], true, "{method}: {reply}");
    reply["result"].clone()
}

/// The open dialogs, the top one last
fn open_dialogs(h: &mut Harness<'_, TextureCraftApp>) -> Vec<Value> {
    let inspected = call(h, "ui.inspect", json!({}));
    inspected["dialogs"].as_array().cloned().unwrap_or_default()
}

/// The values of the top open dialog, `Null` when none is open
fn top_dialog_fields(h: &mut Harness<'_, TextureCraftApp>) -> Value {
    open_dialogs(h).last().map(|dialog| dialog["fields"].clone()).unwrap_or(Value::Null)
}

fn open_new_project(h: &mut Harness<'_, TextureCraftApp>) {
    call(h, "ui.menu.invoke", json!({"id": "ui.newProject"}));
    h.run_steps(4);
}

#[test]
fn save_as_template_asks_in_the_templates_folder_and_saves_without_a_message() {
    let dir = TempDir::new("save-template-destination");
    let mut h = app();
    let library = dir.join("templates");
    h.state_mut().session.templates.dir = Some(library.clone());
    let destination = dir.join("My starter v1.2.json");
    let chosen = dir.join("My starter v1.2");

    open_more_save_options(&mut h);
    h.get_by_label_contains("Save As Template").click();
    h.run_steps(4);

    let inspected = call(&mut h, "ui.inspect", json!({}));
    let pick = &inspected["pick"];
    assert!(pick.is_object(), "a file pick is pending: {inspected}");
    assert!(library.is_dir(), "the save picker can open a new library folder");
    assert_eq!(pick["directory"].as_str(), library.to_str());
    assert_eq!(pick["filters"].as_array().map(Vec::len), Some(1), "one file type");
    assert!(pick["file_name"].is_null(), "the name field starts empty");

    call(&mut h, "ui.pick", json!({"save": chosen.display().to_string()}));
    h.run_steps(4);

    assert!(h.state().session.templates.list.iter().any(|t| t.name == "My starter v1.2"), "the template is saved under the chosen file name");
    assert!(destination.is_file(), "the save dialog's chosen destination receives the template");
    assert!(notices(&h).is_empty(), "no confirmation message");
}

#[test]
fn reset_ui_and_loading_a_layout_keep_the_remembered_template() {
    let mut h = app();
    h.state_mut().ui.last_template = "Unlit - Emissive".into();
    h.state_mut().ui.adopt_layout(snipetexture_ui_egui::state::UiState::default());
    assert_eq!(h.state().ui.last_template, "Unlit - Emissive");
}

#[test]
fn a_saved_template_appears_in_new_project_with_the_your_assets_suffix() {
    let mut h = app();
    h.state_mut().run("project.template.save", json!({"name": "My starter"})).unwrap();
    open_new_project(&mut h);

    h.get_by_value("Default (OpenPBR)").click();
    h.run_steps(3);
    assert!(h.query_by_label("My starter (your_assets)").is_some());
    assert!(h.query_by_label("PBR - Specular Glossiness (starter_assets)").is_some());
}

#[test]
fn new_project_opens_on_the_template_of_the_last_project() {
    let dir = TempDir::new("last-template");
    let mesh = dir.join("quad.obj");
    std::fs::write(&mesh, "v 0 0 0\nv 1 0 0\nv 1 1 0\nf 1 2 3\n").unwrap();
    let mut h = app();
    h.state_mut().run("project.template.save", serde_json::json!({"name": "My starter"})).unwrap();
    let ctx = h.ctx.clone();
    snipetexture_ui_egui::menus::invoke(h.state_mut(), &ctx, "ui.newProject");
    h.run_steps(3);
    assert_eq!(h.state().ui.new_project.template, "PBR - Metallic Roughness", "nothing remembered yet: the default");
    h.state_mut().ui.new_project.template = "My starter".into();
    h.state_mut().ui.new_project.file = Some(mesh.display().to_string());
    h.state_mut().session.modified = false;
    h.run_steps(2);
    call(&mut h, "ui.dialog.confirm", json!({"dialog": "top"}));
    h.run_steps(4);
    super::project_loading::settle(&mut h);
    assert!(open_dialogs(&mut h).is_empty(), "the project was created and the dialog is gone");
    assert_eq!(h.state().ui.last_template, "My starter");

    snipetexture_ui_egui::menus::invoke(h.state_mut(), &ctx, "ui.newProject");
    h.run_steps(4);
    assert_eq!(h.state().ui.new_project.template, "My starter");
    assert!(h.query_by_value("My starter (your_assets)").is_some());
}
