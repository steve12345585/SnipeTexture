//! New project ▸ Import baked maps: added files are listed once, Create imports them, a failed import offers them
//! again in the next form.

use std::path::{Path, PathBuf};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use snipetexture_engine::core::{BakedMap, NormalFormat};
use snipetexture_ui_egui::SnipeTextureApp;
use snipetexture_ui_egui::new_project_advanced::add_baked_map_files;

use super::notices;
use super::temp_dir::TempDir;

/// Two quads with the materials Ball and Base, like the sample's texture sets
const TWO_MATERIALS: &str = "v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nv 0 0 1\nv 1 0 1\nv 1 1 1\nv 0 1 1\nvt 0 0\nvt 1 0\nvt 1 1\nvt 0 1\n\
usemtl Ball\nf 1/1 2/2 3/3 4/4\nusemtl Base\nf 5/1 6/2 7/3 8/4\n";

/// The New project window with `test`'s mesh file (materials Ball and Base) selected
fn harness_for(dir: &Path) -> Harness<'static, SnipeTextureApp> {
    let mesh = dir.join("Ball.obj");
    std::fs::write(&mesh, TWO_MATERIALS).unwrap();
    let session = snipetexture_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|cc| SnipeTextureApp::new(cc, session));
    h.state_mut().ui.windows.new_project = true;
    h.state_mut().ui.new_project.resolution = 256;
    h.state_mut().ui.new_project.file = Some(mesh.display().to_string());
    h.run_steps(3);
    h
}

/// Click Create (fixed below the form)
fn create(h: &mut Harness<'_, SnipeTextureApp>) {
    h.get_by_label("Create").click();
    h.run_steps(3);
    super::project_loading::settle(h);
}

/// 4×4 PNGs named `files` in a fresh folder, as their full paths; green 0.2 shows which way a normal map was read
fn bake_files(dir: &Path, files: &[&str]) -> Vec<String> {
    files
        .iter()
        .map(|file| {
            let path: PathBuf = dir.join(file);
            image::RgbaImage::from_pixel(4, 4, image::Rgba([128, 51, 255, 255])).save(&path).unwrap();
            path.display().to_string()
        })
        .collect()
}

#[test]
fn added_files_are_listed_once() {
    let paths: Vec<String> = ["Ball_normal.png", "Base_ao.png", "Ball_notes.png"].iter().map(|name| format!("/maps/{name}")).collect();
    let mut form = NewProject::default();

    add_baked_map_files(&mut form, paths.clone());
    add_baked_map_files(&mut form, paths.clone());

    assert_eq!(form.baked_maps, paths, "each file once, in the order added");
}

#[test]
fn create_imports_the_listed_maps_in_the_chosen_normal_format() {
    let dir = TempDir::new("new-project-baked-maps-create");
    let mut h = harness_for(&dir);
    let paths = bake_files(&dir, &["Ball_normal.png", "Base_ao.png", "Ball_notes.png"]);
    set(&mut h, json!([{"field": "bakedMaps", "value": paths}, {"field": "normalFormat", "value": "directX"}]));

    create(&mut h);

    assert!(form(&mut h).is_none(), "the dialog closes");
    let state = h.state();
    let project = &state.session.doc.project;
    assert_eq!(project.normal_format, NormalFormat::DirectX);
    let baked = |ts: usize, map: BakedMap| state.session.doc.baked.get(&ts).is_some_and(|baked| baked.maps.contains_key(&map));
    assert!(baked(0, BakedMap::Normal) && baked(1, BakedMap::AmbientOcclusion));
    let normal_green = state.session.doc.baked[&0].maps[&BakedMap::Normal][1];
    assert!(normal_green > 0.75, "the normal map is read as DirectX (green flipped): {normal_green}");
    assert_eq!(state.session.doc.resources.len(), 2, "the file naming no map is not imported");
    assert_eq!(state.session.undo_label(), Some("Import baked maps"));
    let shown = notices(&h);
    assert!(
        shown.iter().any(|(text, _)| text.contains("Baked maps imported: 2") && text.contains("Ball_notes.png")),
        "the outcome names the count and the file not imported: {shown:?}"
    );

    new_project(&mut h);
    assert_eq!(form(&mut h).unwrap()["bakedMaps"], json!([]), "the next new project starts with no files");
}

#[test]
fn creation_imports_submitted_maps_even_if_the_draft_is_reset() {
    let dir = TempDir::new("new-project-baked-maps-reset");
    let mut h = harness_for(&dir);
    let paths = bake_files(&dir, &["Ball_normal.png"]);
    set(&mut h, json!([{"field": "bakedMaps", "value": paths}]));

    h.get_by_role_and_label(egui::Role::Button, "Create").click();
    super::project_loading::step_until_submitted(&mut h);
    assert!(h.state().loading());

    // Reset UI while the mesh is read: the app's own form state goes back to its defaults
    h.state_mut().ui.adopt_layout(texturecraft_ui_egui::UiState::default());
    super::project_loading::settle(&mut h);

    let session = &h.state().session;
    assert_eq!(session.doc.project.name, "Ball");
    assert!(session.doc.baked.get(&0).is_some_and(|baked| baked.maps.contains_key(&BakedMap::Normal)));
}

#[test]
fn a_failed_import_keeps_the_file_list_and_created_project() {
    let dir = TempDir::new("new-project-baked-maps-failure");
    let mut h = harness_for(&dir);
    let paths = bake_files(&dir, &["Ball_normal.png", "Base_ao.png"]);
    std::fs::write(&paths[1], b"not an image").unwrap();
    set(&mut h, json!([{"field": "bakedMaps", "value": paths}]));

    create(&mut h);

    assert!(form(&mut h).is_none(), "the dialog closes");
    let app = h.state();
    assert_eq!(app.session.doc.project.name, "Ball", "the project is named after the mesh file");
    assert!(app.session.doc.resources.is_empty() && app.session.images.is_empty());
    assert!(app.session.doc.baked.values().all(|baked| baked.maps.is_empty()));
    let shown = notices(&h);
    assert!(shown.iter().any(|(text, error)| *error && text.contains("Base_ao.png")), "an error names the file that failed: {shown:?}");

    h.state_mut().ui.adopt_layout(snipetexture_ui_egui::UiState::default());
    let ctx = h.ctx.clone();
    snipetexture_ui_egui::menus::invoke(h.state_mut(), &ctx, "ui.newProject");
    h.run_steps(3);

    assert_eq!(form(&mut h).unwrap()["bakedMaps"], json!(paths), "the next form offers the files again, through Reset UI");
    h.get_by_label("Ball_normal.png");
    h.get_by_label("Base_ao.png");
}

#[test]
#[ignore = "offscreen GPU snapshots; set TC_UI_SNAPSHOTS to an output directory"]
fn new_project_baked_maps_snapshots() {
    let output_dir = PathBuf::from(std::env::var_os("TC_UI_SNAPSHOTS").expect("set TC_UI_SNAPSHOTS"));
    std::fs::create_dir_all(&output_dir).unwrap();
    let session = snipetexture_engine::sample_session(256, 64).unwrap();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1600.0, 960.0))
        .with_pixels_per_point(1.0)
        .wgpu()
        .with_context_setup(snipetexture_ui_egui::framework::install_headless)
        .build_eframe(|cc| {
            let adapter = cc.wgpu_render_state.as_ref().unwrap().adapter.get_info();
            eprintln!("snapshot adapter: {adapter:?}");
            SnipeTextureApp::new(cc, session)
        });
    let dir = TempDir::new("new-project-baked-maps-snapshots");
    let mesh = dir.join("Ball.obj");
    std::fs::write(&mesh, TWO_MATERIALS).unwrap();
    h.state_mut().ui.windows.new_project = true;
    h.state_mut().ui.new_project.resolution = 256;
    h.state_mut().ui.new_project.file = Some(mesh.display().to_string());
    h.run_steps(6);
    let paths = bake_files(&dir, &["Ball_normal.png", "Base_ao.png", "Ball_notes.png"]);
    add_baked_map_files(&mut h.state_mut().ui.new_project, paths);
    h.state_mut().ui.new_project.normal_format = Some(NormalFormat::DirectX);
    h.run_steps(6);
    h.render().unwrap().save(output_dir.join("new-project-baked-maps.png")).unwrap();
    h.set_size(egui::vec2(1024.0, 768.0));
    h.run_steps(6);
    h.render().unwrap().save(output_dir.join("new-project-baked-maps-small.png")).unwrap();
    h.set_size(egui::vec2(1600.0, 960.0));
    h.run_steps(6);
    h.get_by_label("Create").click();
    h.run_steps(3);
    assert!(h.state().session.doc.baked[&0].maps.contains_key(&BakedMap::Normal));
    h.render().unwrap().save(output_dir.join("new-project-imported.png")).unwrap();

    let ctx = h.ctx.clone();
    snipetexture_ui_egui::menus::invoke(h.state_mut(), &ctx, "ui.newProject");
    let paths = bake_files(&dir, &["Ball_normal.png"]);
    add_baked_map_files(&mut h.state_mut().ui.new_project, paths);
    h.run_steps(6);
    h.get_by_label("Ball_normal.png");

    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert!(!h.state().ui.windows.new_project);
    snipetexture_ui_egui::menus::invoke(h.state_mut(), &ctx, "ui.newProject");
    h.run_steps(6);

    assert!(h.query_by_label("Ball_normal.png").is_none());
    h.render().unwrap().save(output_dir.join("new-project-after-cancel.png")).unwrap();
}

#[test]
fn normal_format_preview_uses_the_same_template_lookup_as_creation() {
    let dir = TempDir::new("new-project-baked-maps-template");
    let mut h = harness_for(&dir);
    h.state_mut().session.templates.dir = None;
    h.state_mut().run("textureSet.settings", json!({"normalFormat": "directX"})).unwrap();
    h.state_mut().run("project.template.save", json!({"name": "Custom DirectX"})).unwrap();
    h.run_steps(3);

    h.get_by_value("Default (OpenPBR)").click();
    h.run_steps(3);
    h.get_by_label("Custom DirectX (your_assets)").click();
    h.run_steps(3);

    h.get_by_value("DirectX");
    create(&mut h);
    assert_eq!(h.state().session.doc.project.normal_format, NormalFormat::DirectX);
}
