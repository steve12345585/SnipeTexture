//! File > New project: a hosted form dialog with BASIC SETTINGS (mesh file, template, resolution) and ADVANCED
//! SETTINGS (normal map format, UV tiles, import settings, baked maps imported at creation, physical size, color
//! management). Create is a held OK: the app creates the project and answers it, so a failed creation keeps the
//! dialog open with its values.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};

use craft::behavior::keyed;
use craft::ui::buttons::Button;
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowCollection as _, ShowContainer as _};
use craft::ui::dialog::{DialogId, DialogResult, DialogStack, FieldRefusal, HeldAnswer, HeldOk, HoldsOk, StackDialog, dialog_id};
use craft::ui::display::{Elide, Shade, Text};
use craft::ui::form::{Field, Help};
use craft::ui::layout_components::Row;
use craft::ui::list::{List, ListRow};
use craft::ui::patterns::form_dialogs::FormDialog;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Label;
use craft::ui::runtime::requests::{PathKind, PathRequest};
use craft::ui::sections::{HeaderStrength, Section};
use egui::Ui;
use serde_json::{Value, json};
use snipetexture_engine::core::NormalFormat;
use snipetexture_engine::template_cmds::template_label;

use crate::SnipeTextureApp;
use crate::i18n::{tr, trf};
use crate::project_form::{COLOR_MANAGEMENT_IDS, color_management_section, physical_size_section, tangent_space_field, unavailable, uv_layout_radios};
use crate::state::{Mode, NewProject, Unsaved};

/// Each normal map format with its command id and label
const NORMAL_FORMATS: [(NormalFormat, &str, &str); 2] = [(NormalFormat::OpenGl, "openGl", "OpenGL"), (NormalFormat::DirectX, "directX", "DirectX")];

/// Document resolutions offered (texture sets range from 128 to 8192 px)
const RESOLUTIONS: [u32; 7] = [128, 256, 512, 1024, 2048, 4096, 8192];

/// Rows the baked map list keeps room for, so the form does not jump as files are added.
const BAKED_MAP_ROWS: u16 = 5;

/// The key of the path request "Select…" files for the mesh.
const MESH_KEY: &str = "mesh";

/// The key of the path request "Add" files for the baked maps.
const BAKED_MAPS_KEY: &str = "bakedMaps";

/// A project template the dialog offers.
#[derive(Clone, Debug, PartialEq)]
struct TemplateChoice {
    name: String,
    label: String,
    resolution: u32,
    normal_format: NormalFormat,
}

/// The New Project dialog on the app's dialog host: the form's values, its held Create, and what its body asked of
/// the app (a file pick) until `poll` takes it.
pub(crate) struct NewProjectDialog {
    value: NewProject,
    held: HeldAnswer<NewProject>,
    /// This opening; a file pick answered after the dialog closed or reopened is dropped by it.
    opening_id: u64,
    /// The built-in and user templates, as `poll` read them from the session this pass.
    templates: Vec<TemplateChoice>,
    /// The template name `poll` looked up and the normal map format the session's lookup gave it: the format the
    /// project is created with while none is chosen.
    template_format: (String, NormalFormat),
    path_request: Option<PathRequest>,
}

impl NewProjectDialog {
    /// This opening's id, which a file pick answered later checks before it writes into the dialog.
    pub(crate) fn opening_id(&self) -> u64 {
        self.opening_id
    }

/// File > New project...: start a fresh form, carrying over failed imports from a closed form.
pub(crate) fn open(app: &mut SnipeTextureApp) {
    let baked_maps = if app.ui.windows.new_project { Vec::new() } else { std::mem::take(&mut app.ui.new_project.baked_maps) };

    app.ui.new_project = NewProject { baked_maps, opening_id: next_request_id(), ..NewProject::default() };

    // The list opens on the template the last project was created from
    if let Some(template) = app.session.template(&app.ui.last_template)
        && template.name != snipetexture_engine::template_cmds::DEFAULT_TEMPLATE
    {
        value.template = template.name;
        value.resolution = template.resolution;
    }
    open_with(app, value);
}

/// Opens the form with `value` as a new opening.
fn open_with(app: &mut TextureCraftApp, value: NewProject) {
    let template_format = (value.template.clone(), session_template_format(app, &value.template));
    let dialog = NewProjectDialog {
        value,
        held: HeldAnswer::new(),
        opening_id: next_request_id(),
        templates: template_choices(app),
        template_format,
        path_request: None,
    };
    app.framework_dialogs.open(dialog);
}

fn next_request_id() -> u64 {
    static NEXT_REQUEST_ID: AtomicU64 = AtomicU64::new(1);
    NEXT_REQUEST_ID.fetch_add(1, Ordering::Relaxed)
}

fn close(app: &mut SnipeTextureApp) {
    app.ui.windows.new_project = false;
    app.ui.new_project.clear_mesh();
}

/// The New project dialog.
pub(crate) fn show(app: &mut SnipeTextureApp, ctx: &egui::Context) {
    if !app.ui.windows.new_project {
        return;
    }
    // Another prompt is open: this Create waits for nothing, so it is taken back.
    if app.ui.windows.unsaved.is_some() {
        if let Some(dialog) = dialog_mut(app) {
            dialog.held.withdraw();
        }
    } else if !crate::windows::ask_to_save(app, Unsaved::CreateProject(opening_id)) {
        finish_create(app, ctx, opening_id);
    }
}

pub(crate) fn finish_create(app: &mut SnipeTextureApp, opening_id: u64) -> bool {
    if !app.ui.windows.new_project || app.ui.new_project.opening_id != opening_id || !create_project(app) {
        return false;
    }

    #[cfg(target_arch = "wasm32")]
    {
        let _ = ctx;
        complete_create(app, project);
        if let Some(dialog) = dialog_mut(app).filter(|dialog| dialog.opening_id() == opening_id) {
            dialog.answer_ok(Ok(()));
        }
    }
    // The form goes now: the dialog host waits while the project loads, and the status bar's Cancel must be reachable
    #[cfg(not(target_arch = "wasm32"))]
    if app.framework_dialogs.get::<NewProjectDialog>().is_some_and(|dialog| dialog.opening_id() == opening_id) {
        app.framework_dialogs.cancel::<NewProjectDialog>(ctx);
    }
    true
}

/// The project made from the form `project` is open: the last template is remembered and the baked maps are
/// imported; a failed import keeps its files for the next form.
pub(crate) fn complete_create(app: &mut TextureCraftApp, mut project: NewProject) {
    app.ui.last_template = project.template.clone();
    app.ui.mode = Mode::Painting;
    apply_after_create(app, &mut project);
    app.ui.new_project_maps = std::mem::take(&mut project.baked_maps);
}

/// Brings the form back with the values `project` held when Create was pressed: its creation failed or was canceled
/// on the worker.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn reopen(app: &mut TextureCraftApp, project: NewProject) {
    open_with(app, project);
}

/// The `file.new` command for the form: the chosen mesh file with the settings the engine takes at
/// creation (the project is named after the file). None until a mesh file is chosen.
pub fn create_command(new_project: &NewProject) -> Option<Value> {
    let mesh = new_project.file.as_ref()?;
    Some(json!({
        "mesh": mesh,
        "resolution": new_project.resolution,
        "uvTiles": new_project.uv_tiles == Some(true),
        "template": new_project.template,
        "importCameras": new_project.import_cameras,
        "rebuildUvs": new_project.rebuild_uvs,
    }))
}

/// Start creating the project on a worker; false (with the error reported) when it did not start.
#[cfg(not(target_arch = "wasm32"))]
fn create_project(app: &mut SnipeTextureApp) -> bool {
    create_command(&app.ui.new_project).is_some_and(|params| app.run("file.new", params).is_some())
}

/// Create the project from the mesh file's bytes picked in the browser, as `file.new` does on the
/// desktop.
#[cfg(target_arch = "wasm32")]
fn create_project(app: &mut SnipeTextureApp) -> bool {
    let new_project = &app.ui.new_project;
    let (Some(name), Some(bytes)) = (new_project.file.as_deref(), new_project.file_bytes.as_deref()) else { return false };

    let stem = std::path::Path::new(name).file_stem().and_then(|stem| stem.to_str()).unwrap_or("Untitled").to_string();
    let template = app.session.template(&new_project.template);
    match snipetexture_engine::Session::from_mesh_bytes_with_uvs(
        name,
        bytes,
        new_project.resolution,
        &stem,
        Some(new_project.uv_tiles == Some(true)),
        new_project.rebuild_uvs,
    ) {
        Ok(mut next) => {
            if !new_project.import_cameras {
                next.doc.project.cameras.clear();
            }
            if let Some(template) = &template {
                next.apply_template(template);
            }
            app.session.switch_to(next);
            crate::pbr_import::discard(app);
            app.discard_resize();
            app.layers_view = Default::default();
            app.camera_glide = None;
            true
        }
        Err(error) => {
            app.toast(trf("Couldn't open {name}: {error}", &[("name", &name), ("error", &error)]), true);
            false
        }
    }
}

fn basic_settings(app: &mut SnipeTextureApp, ui: &mut Ui) {
    let tokens = Tokens::get(ui.ctx());
    ui.label(caption(&tr("Basic settings").to_uppercase()));
    let mut select = false;
    row(ui, tr("3D mesh"), Some(tr("The mesh file to paint. Create is available once one is selected.")), |ui| {
        select = ui.add(egui::Button::new(tr("Select...")).min_size(vec2(FILE_BUTTON_WIDTH_POINTS, 0.0))).clicked();
        match &app.ui.new_project.file {
            Some(path) => {
                ui.add(egui::Label::new(file_name(path)).truncate()).on_hover_text(path.as_str());
            }
            None => {
                ui.label(RichText::new(tr("No file selected")).italics().color(tokens.text_dim));
            }
        }
    });
    if select {
        ask_mesh_file(app, ui.ctx());
    }

    row(ui, tr("Project template"), Some(tr("Templates set the starting channels, resolution, normal map format and shader settings.")), |ui| {
        let new_project = &mut app.ui.new_project;
        let builtin = snipetexture_engine::template_cmds::builtin_templates();
        let user_templates = app.session.templates.list.iter();
        let listed: Vec<_> = builtin.iter().map(|template| (template, true)).chain(user_templates.map(|template| (template, false))).collect();
        let shown = listed
            .iter()
            .find(|(template, _)| template.name == new_project.template)
            .map_or_else(|| new_project.template.clone(), |(template, builtin)| template_label(&template.name, *builtin));
        egui::ComboBox::from_id_salt("np_template").width(FIELD_WIDTH_POINTS).selected_text(shown).show_ui(ui, |ui| {
            for (template, builtin) in listed {
                if ui.selectable_label(template.name == new_project.template, template_label(&template.name, builtin)).clicked() {
                    new_project.template = template.name.clone();
                    new_project.resolution = template.resolution;
                    new_project.normal_format = None;
                }
            }
        });
    });

    row(ui, tr("Document resolution (px)"), Some(tr("The texture size of every texture set. It can be changed later.")), |ui| {
        let resolution = &mut app.ui.new_project.resolution;
        egui::ComboBox::from_id_salt("np_res").width(FIELD_WIDTH_POINTS).selected_text(format!("{0} x {0}", *resolution)).show_ui(ui, |ui| {
            for size in RESOLUTIONS {
                ui.selectable_value(resolution, size, format!("{size} x {size}"));
            }
        });
    });
}

/// The collapsible ADVANCED SETTINGS section (open at first)
fn advanced_settings(app: &mut SnipeTextureApp, ui: &mut Ui) {
    collapsible(ui, "np_advanced_settings", &tr("Advanced settings").to_uppercase(), true, None, |ui| {
        row(
            ui,
            tr("Normal map format"),
            Some(tr("Green channel convention of normal maps: OpenGL (Y+) or DirectX (Y-). Imported and exported normal maps follow it.")),
            |ui| normal_format_combo(app, ui),
        );
        tangent_space_row(ui);

        ui.add_space(4.0);
        sub_title(ui, tr("UV Tile settings (UDIMs)"), Some(tr("Paint meshes whose UVs span several UV tiles (UDIMs)")));
        note(ui, tr("You can enable or disable UV tiles later in Texture Set Settings."));
        let new_project = &mut app.ui.new_project;
        let mut uv_tiles = new_project.uv_tiles == Some(true);
        if check_row(ui, None, |ui| ui.checkbox(&mut uv_tiles, tr("Use UV Tile workflow")), |_| {}).changed() {
            new_project.uv_tiles = Some(uv_tiles);
        }

        uv_tile_radios(ui, uv_tiles, tr("Tick Use UV Tile workflow first"));

        ui.add_space(4.0);
        sub_title(ui, tr("Import settings"), None);
        check_row(ui, Some(tr("Keep the cameras stored in the mesh file")), |ui| ui.checkbox(&mut new_project.import_cameras, tr("Import cameras")), |_| {});
        check_row(
            ui,
            Some(tr("Generate a fresh UV layout even when the mesh already has UVs. Meshes without UVs are always unwrapped.")),
            |ui| ui.checkbox(&mut new_project.rebuild_uvs, tr("Rebuild mesh UVs")),
            |_| {},
        );

        ui.add_space(4.0);
        collapsible(ui, "np_import_baked_maps", tr("Import baked maps"), true, None, |ui| {
            if baked_maps(&mut app.ui.new_project, ui) {
                ask_baked_map_files(app);
            }
        });
        physical_size(ui, "np_physical_size", true);
        color_management(ui, "np_color_management", &mut app.ui.new_project.color_management);
    });
}

fn normal_format_combo(app: &mut SnipeTextureApp, ui: &mut Ui) {
    let new_project = &mut app.ui.new_project;
    let template_format = app.session.template(&new_project.template).map(|template| template.normal_format).unwrap_or_default();
    let current = new_project.normal_format.unwrap_or(template_format);
    let current_label = NORMAL_FORMATS.iter().find(|(format, _, _)| *format == current).map_or("", |(_, _, label)| label);
    egui::ComboBox::from_id_salt("np_normal_format").width(FIELD_WIDTH_POINTS).selected_text(current_label).show_ui(ui, |ui| {
        for (format, _, label) in NORMAL_FORMATS {
            if ui.selectable_label(format == current, label).clicked() {
                new_project.normal_format = Some(format);
            }
        }
    });
}

/// The baked map hint, buttons, file list and naming scheme; true when Add was clicked.
fn baked_maps(new_project: &mut NewProject, ui: &mut Ui) -> bool {
    let tokens = Tokens::get(ui.ctx());
    let mut add = false;
    ui.horizontal(|ui| {
        ui.add_space(ROW_INDENT_POINTS);
        let buttons_width = 2.0 * FILE_BUTTON_WIDTH_POINTS + ui.spacing().item_spacing.x;
        let hint_width = (ui.available_width() - buttons_width - ui.spacing().item_spacing.x).max(0.0);
        ui.allocate_ui_with_layout(vec2(hint_width, 0.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(hint_width);
            ui.add(egui::Label::new(tr("Import mesh normal maps and baked maps for all materials.")).wrap());
        });
        let add_button = ui.add_enabled(file_dialogs_available(), egui::Button::new(tr("Add")).min_size(vec2(FILE_BUTTON_WIDTH_POINTS, 0.0)));
        add = unavailable(add_button).clicked();
        if ui.add_enabled(!new_project.baked_maps.is_empty(), egui::Button::new(tr("Clear")).min_size(vec2(FILE_BUTTON_WIDTH_POINTS, 0.0))).clicked() {
            new_project.baked_maps.clear();
        }
    });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(ROW_INDENT_POINTS);
        egui::Frame::new().fill(tokens.field).corner_radius(2.0).inner_margin(4.0).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("np_baked_map_list").max_height(FILE_LIST_HEIGHT_POINTS).auto_shrink([false, false]).show(ui, |ui| {
                ui.vertical(|ui| {
                    for path in &new_project.baked_maps {
                        ui.add(egui::Label::new(file_name(path)).truncate()).on_hover_text(path.as_str());
                    }
                });
            });
        });
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(ROW_INDENT_POINTS);
        ui.label(RichText::new(tr("Normal map filename: <texture set>_normal")).color(tokens.text_dim))
            .on_hover_text(tr("Name each file after its texture set, like Body_normal.png"));
    });
    add
}

/// List picked baked map files (files already listed are skipped)
pub fn add_baked_map_files(new_project: &mut NewProject, paths: Vec<String>) {
    for path in paths {
        if !new_project.baked_maps.contains(&path) {
            new_project.baked_maps.push(path);
        }
    }
}

/// After creation: set the normal format, import the listed baked maps (one undo step), toast the outcome; a failed import keeps the list
fn apply_after_create(app: &mut SnipeTextureApp) {
    let chosen_format = app.ui.new_project.normal_format.filter(|format| *format != app.session.doc.project.normal_format);
    if let Some((_, id, _)) = chosen_format.and_then(|chosen| NORMAL_FORMATS.iter().find(|(format, _, _)| *format == chosen)) {
        app.run("textureSet.settings", json!({ "normalFormat": id }));
    }

    if new_project.baked_maps.is_empty() {
        return;
    }

    let files: Vec<Value> = new_project.baked_maps.iter().map(|path| json!({ "path": path })).collect();
    let Some(result) = app.run("textureSet.meshMap.import", json!({ "files": files })) else {
        return;
    };

    let assigned = result["assigned"].as_array().into_iter().flatten();
    let maps: BTreeSet<(u64, &str)> = assigned.filter_map(|entry| Some((entry["ts"].as_u64()?, entry["map"].as_str()?))).collect();
    let not_imported: Vec<String> = result["unmatched"].as_array().into_iter().flatten().filter_map(Value::as_str).map(file_name).collect();
    let mut text = trf("Baked maps imported: {count}", &[("count", &maps.len())]);
    if !not_imported.is_empty() {
        text.push('\n');
        text.push_str(&trf("Not imported: {files}", &[("files", &not_imported.join(", "))]));
    }
    app.toast(text, !not_imported.is_empty());
    new_project.baked_maps.clear();
}

fn file_name(path: &str) -> String {
    std::path::Path::new(path).file_name().map_or_else(|| path.to_string(), |name| name.to_string_lossy().into_owned())
}

#[cfg(not(target_arch = "wasm32"))]
fn ask_mesh_file(app: &mut SnipeTextureApp, _ctx: &egui::Context) {
    use crate::file_dialogs::{Bound, FileDialog};
    let dialog = FileDialog::open().filter(tr("3D meshes"), &snipetexture_engine::formats::mesh_import::MESH_EXTENSIONS);
    let opening_id = app.ui.new_project.opening_id;
    app.ask_file(dialog, Bound::App, move |app, paths| {
        if app.ui.windows.new_project
            && app.ui.new_project.opening_id == opening_id
            && let Some(path) = paths.first()
        {
            dialog.value.file = Some(path.display().to_string());
            dialog.value.file_bytes = None;
        }
    });
}

#[cfg(target_arch = "wasm32")]
fn ask_mesh_file(app: &mut SnipeTextureApp, ctx: &egui::Context) {
    let request_id = next_request_id();
    app.ui.new_project.mesh_request_id = request_id;
    crate::web_files::pick_new_project_mesh(ctx, request_id);
}

#[cfg(not(target_arch = "wasm32"))]
fn ask_baked_map_files(app: &mut SnipeTextureApp) {
    use crate::file_dialogs::{Bound, FileDialog};

    let opening_id = app.ui.new_project.opening_id;
    app.ask_file(FileDialog::open_many().filter(tr("Images"), crate::web_files::IMAGE_EXTS), Bound::App, move |app, files| {
        if app.ui.windows.new_project && app.ui.new_project.opening_id == opening_id {
            add_baked_map_files(&mut app.ui.new_project, files.into_iter().map(|path| path.display().to_string()).collect());
        }
    });
}

#[cfg(target_arch = "wasm32")]
fn ask_baked_map_files(_app: &mut SnipeTextureApp) {}
