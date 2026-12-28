//! The view-mode picker of a view's header and of Display Settings: the lit material, one channel, the mesh maps, or any image of the project ("Other...")

use craft::ui::contract::{Bind, BodyCx, Entry, Props as _, Remember as _, Show as _, ShowContainer as _};
use craft::ui::layout::Placed;
use craft::ui::layout_components::Stack;
use craft::ui::patterns::presets::PresetPicker;
use craft::ui::pickers::Select;
use egui::{Pos2, Ui};
use serde_json::json;
use snipetexture_engine::ViewMode;
use snipetexture_engine::core::{BakedMap, Channel};

use crate::SnipeTextureApp;
use crate::i18n::{n_, tr, trf};
use crate::shelf_preview::ShelfPreview;
use crate::thumbs::AppThumbKey;

/// The picker's "Other..." entry
const OTHER: &str = "Other...";

/// A channel's name in this picker, which follows the reference's shader naming; other places keep the channel's own name
pub(crate) fn channel_label(channel: Channel) -> &'static str {
    match channel {
        Channel::Metallic => n_("Base metalness"),
        Channel::Roughness => n_("Specular roughness"),
        other => other.label(),
    }
}

/// A mesh map's name in this picker (the bake panels spell them with capitals)
pub(crate) fn map_label(map: BakedMap) -> &'static str {
    match map {
        BakedMap::Normal => n_("Normal"),
        BakedMap::WorldNormal => n_("World space normal"),
        BakedMap::Id => n_("ID"),
        BakedMap::AmbientOcclusion => n_("Ambient occlusion"),
        BakedMap::Curvature => n_("Curvature"),
        BakedMap::Position => n_("Position"),
        BakedMap::Thickness => n_("Thickness"),
        BakedMap::Height => n_("Height"),
        BakedMap::BentNormal => n_("Bent normals"),
        BakedMap::Opacity => n_("Opacity"),
    }
}

/// What the view mode picker's pick means: the `Select`'s value. `Image` carries the shown or picked image's name; it is
/// no entry of the list, so its closed label is the image's name and a pick of `Other` is always a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ViewChoice {
    /// The lit material (Bake mode: the painted one)
    Material,
    /// The neutral material of Bake mode
    NeutralMaterial,
    /// The UV checker
    UvChecker,
    /// One channel of the texture set
    Channel(Channel),
    /// The normal and height of the mesh
    NormalHeight,
    /// A baked mesh map
    Map(BakedMap),
    /// A project image by name; empty while none is chosen
    Image(String),
    /// The "Other..." entry, which opens the image list
    Other,
}

/// The picker: a combo of the view modes under their section titles. In Bake mode it offers the material and the mesh maps only.
pub(crate) fn show(app: &mut SnipeTextureApp, child: &mut Ui, id_salt: &str, width: f32) {
    let project_open = app.session.project_open;

/// The pick that stands for the view now
fn current(app: &SnipeTextureApp) -> ViewChoice {
    if crate::viewport::neutral_shown(app) {
        return ViewChoice::NeutralMaterial;
    }
    match app.session.view {
        ViewMode::UvChecker => ViewChoice::UvChecker,
        ViewMode::Channel(channel) => ViewChoice::Channel(channel),
        ViewMode::NormalHeightMesh => ViewChoice::NormalHeight,
        ViewMode::MeshMap(map) => ViewChoice::Map(map),
        ViewMode::Image => ViewChoice::Image(app.session.view_image.clone().unwrap_or_default()),
        _ => ViewChoice::Material,
    }
}

/// The list: in Painting the lighting, channel and mesh map groups under their titles and "Other..."; in Baking the
/// neutral and painted material, then the mesh maps. Without a project only the material.
fn entries(app: &SnipeTextureApp) -> Vec<Entry<ViewChoice>> {
    let mut entries = Vec::new();
    let baking = app.ui.mode == crate::state::Mode::Baking;
    let neutral = baking && app.session.view == ViewMode::Material && app.ui.bake_visualization.neutral_shown;
    let label = match app.session.view {
        _ if neutral => tr("Neutral Material").to_owned(),
        ViewMode::MeshMap(map) if baking => tr(crate::i18n::baked_map_label(map)).to_owned(),
        ViewMode::MeshMap(map) => tr(map_label(map)).to_owned(),
        ViewMode::Channel(channel) => tr(channel_label(channel)).to_owned(),
        ViewMode::Image => app.session.view_image.clone().unwrap_or_else(|| tr(OTHER).to_owned()),
        _ => tr(&app.session.view.label()).to_owned(),
    };
    let popup_id = child.make_persistent_id((id_salt, "other"));

    // The picker stays greyed without project maps
    let combo = child
        .add_enabled_ui(project_open, |child| {
            egui::ComboBox::from_id_salt(id_salt).width(width).height(LIST_HEIGHT).selected_text(label.as_str()).show_ui(child, |ui| {
                // Bake mode keeps its own list: the material, then the mesh maps, without titles
                if !baking {
                    section(ui, "Lighting");
                }
                if baking && ui.selectable_label(neutral, tr("Neutral Material")).clicked() {
                    app.ui.bake_visualization.neutral_shown = true;
                    app.run("viewport.view", json!({"mode": "material"}));
                }
                if ui.selectable_label(app.session.view == ViewMode::Material && !neutral, tr("Material")).clicked() && project_open {
                    // Keep the bake material choice when switching to Material in Painting mode
                    app.ui.bake_visualization.neutral_shown &= !baking;
                    app.run("viewport.view", json!({"mode": "material"}));
                }

                // Nothing else to show without a project
                if !project_open {
                    return;
                }

                if baking {
                    ui.separator();
                    for map in BakedMap::ALL {
                        let label = trf("Mesh map: {map}", &[("map", &tr(crate::i18n::baked_map_label(map)))]);
                        if ui.selectable_label(app.session.view == ViewMode::MeshMap(map), label).clicked() {
                            app.run("viewport.view", json!({"mode": format!("map:{}", map.id())}));
                        }
                    }
                    return;
                }

                if ui.selectable_label(app.session.view == ViewMode::UvChecker, tr("UV checker")).clicked() {
                    app.run("viewport.view", json!({"mode": "uvChecker"}));
                }

                section(ui, "Single channel");
                let channels = app.session.doc.project.texture_sets.get(app.session.ts()).into_iter().flat_map(|set| set.viewport_channels());
                let mut picked_channel = None;
                for channel in channels {
                    if ui.selectable_label(app.session.view == ViewMode::Channel(channel), tr(channel_label(channel))).clicked() {
                        picked_channel = Some(channel);
                    }
                }

                if let Some(channel) = picked_channel {
                    app.run("viewport.view", json!({"mode": channel.id()}));
                }

                if ui.selectable_label(app.session.view == ViewMode::NormalHeightMesh, tr(snipetexture_engine::NORMAL_HEIGHT_MESH_LABEL)).clicked() {
                    app.run("viewport.view", json!({"mode": "normalHeightMesh"}));
                }

                section(ui, "Mesh maps");
                for map in BakedMap::ALL {
                    if ui.selectable_label(app.session.view == ViewMode::MeshMap(map), tr(map_label(map))).clicked() {
                        app.run("viewport.view", json!({"mode": format!("map:{}", map.id())}));
                    }
                }
                if ui.selectable_label(app.session.view == ViewMode::Image, tr(OTHER)).clicked() {
                    query_field::reset(ui.ctx(), popup_id.with("query"));
                    ui.data_mut(|data| data.insert_temp(popup_id, true));
                }
            })
        })
        .inner;

    // The box shows only the mode's name: it is named for what it picks
    combo.response.widget_info(|| egui::WidgetInfo {
        current_text_value: Some(label.clone()),
        ..egui::WidgetInfo::labeled(egui::Role::ComboBox, project_open, tr("View mode"))
    });
    image_picker(app, &combo.response, popup_id);
}

/// The popup under the combo that picks a project image to show: a query field and the images as tiles
fn image_picker(app: &mut SnipeTextureApp, combo: &egui::Response, popup_id: egui::Id) {
    let ctx = combo.ctx.clone();
    let mut open = ctx.data(|data| data.get_temp::<bool>(popup_id)).unwrap_or(false);
    if !open {
        return;
    }

    if baking {
        entries.push(Entry::separator());
        for map in BakedMap::ALL {
            let name = tr(crate::i18n::baked_map_label(map)).to_owned();
            entries.push(Entry::new(ViewChoice::Map(map), trf("Mesh map: {map}", &[("map", &name)])).closed_label(name));
        }
        return entries;
    }

    entries.push(Entry::new(ViewChoice::UvChecker, tr("UV checker").to_owned()));
    entries.push(Entry::heading(tr("Single channel").to_owned()));
    let channels = app.session.doc.project.texture_sets.get(app.session.ts()).into_iter().flat_map(|set| set.viewport_channels());
    for channel in channels {
        entries.push(Entry::new(ViewChoice::Channel(channel), tr(channel_label(channel)).to_owned()));
    }
    entries.push(Entry::new(ViewChoice::NormalHeight, tr(snipetexture_engine::NORMAL_HEIGHT_MESH_LABEL).to_owned()));
    entries.push(Entry::heading(tr("Mesh maps").to_owned()));
    for map in BakedMap::ALL {
        entries.push(Entry::new(ViewChoice::Map(map), tr(map_label(map)).to_owned()));
    }
    entries.push(Entry::new(ViewChoice::Other, tr(OTHER).to_owned()));
    entries
}

/// Runs a pick: the view command, and Bake mode's neutral material switch. `Other` only opens the image list, so it
/// runs nothing.
pub(crate) fn apply(app: &mut SnipeTextureApp, choice: ViewChoice) {
    let baking = app.ui.mode == crate::state::Mode::Baking;
    match choice {
        ViewChoice::NeutralMaterial => {
            app.ui.bake_visualization.neutral_shown = true;
            app.run("viewport.view", json!({"mode": "material"}));
        }
        ViewChoice::Material => {
            // Keep the bake material choice when switching to Material in Painting mode
            app.ui.bake_visualization.neutral_shown &= !baking;
            app.run("viewport.view", json!({"mode": "material"}));
        }
        ViewChoice::UvChecker => {
            app.run("viewport.view", json!({"mode": "uvChecker"}));
        }
        ViewChoice::Channel(channel) => {
            app.run("viewport.view", json!({"mode": channel.id()}));
        }
        ViewChoice::NormalHeight => {
            app.run("viewport.view", json!({"mode": "normalHeightMesh"}));
        }
        ViewChoice::Map(map) => {
            app.run("viewport.view", json!({"mode": format!("map:{}", map.id())}));
        }
        ViewChoice::Image(name) if !name.is_empty() => {
            app.run("viewport.view", json!({"mode": "image", "image": name}));
        }
        ViewChoice::Image(_) | ViewChoice::Other => {}
    }
}

/// The popover under `at` that picks a project image to show; the name picked in this pass. `open` is the member's
/// memory: every close writes false.
fn image_picker(app: &SnipeTextureApp, ui: &mut Ui, at: Pos2, open: &mut bool) -> Option<String> {
    let mut rows = Vec::new();
    for name in app.session.doc.resources.keys() {
        if let Some(image) = app.session.images.get(name) {
            rows.push(PictureRow { key: name.clone(), label: name.clone(), picture: AppThumbKey::shelf(ShelfPreview::Image(name.clone(), image.clone())) });
        }
    }
    let source = PictureRows { thumbs: &app.thumbs, rows }.source();
    let shown = app.session.view_image.clone().filter(|_| app.session.view == ViewMode::Image);
    PresetPicker::new(tr("Image"), Bind::given(shown), &source, Bind::kept()).search(true).at(at).opened(Bind::bound(open)).show(ui).picked
}

/// The member's body: the `Select` and, under it, the image list "Other..." opens. The pick, if any, is for `apply`.
fn member(app: &SnipeTextureApp, ui: &mut Ui, cx: &mut BodyCx<'_>) -> Option<ViewChoice> {
    let entries = entries(app);
    let mut select = Select::new(tr("View mode").to_owned(), Bind::given(current(app)), &entries).enabled(app.session.project_open);
    if app.session.view == ViewMode::Image {
        select = select.unlisted_label(app.session.view_image.clone().unwrap_or_else(|| tr(OTHER).to_owned()));
    }
    let out = select.show(ui);
    // Only a pick counts: a proposal while the list is open, and the cancel that restores the value, change nothing
    let picked = out.events.committed().cloned();

    let open = &mut cx.memory::<OtherPickerOpen>().0;
    if picked == Some(ViewChoice::Other) {
        *open = true;
    }
    let image = if *open { image_picker(app, ui, out.response.rect.left_bottom(), open) } else { None };
    match (image, picked) {
        (Some(name), _) => Some(ViewChoice::Image(name)),
        (None, Some(ViewChoice::Other)) => None,
        (None, picked) => picked,
    }
}

/// The picker as the Display panel's row: a pick runs at once.
pub(crate) fn show(app: &mut SnipeTextureApp, ui: &mut Ui) {
    let shown = Stack::new().show(ui, |ui, cx| member(app, ui, cx));
    if let Some(choice) = shown.inner.flatten() {
        apply(app, choice);
    }
}

/// The picker as a member of the view header (the `Placed` of `furniture::show`): its pick lands in `out` and the
/// caller applies it after `arrange`, since the body runs once for the sizing and once for the show.
pub(crate) fn placed<'c>(app: &'c SnipeTextureApp, out: &'c mut Option<ViewChoice>) -> Option<Placed<'c>> {
    Some(Placed::container_with_output("view_mode", Stack::new(), move |ui, cx| member(app, ui, cx), out))
}
