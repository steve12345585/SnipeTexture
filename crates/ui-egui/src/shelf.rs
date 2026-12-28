//! The Assets panel: built-in, saved and project assets in one grid by type, library and search, dragged onto the layer stack, the views or the brush

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use craft::host::queue::Priority;
use craft::i18n::matcher::Matcher;
use craft::ui::contract::{Bind, LeastWidth, ListDrag, MemoKey, MemoProps, SelectMode, Show as _, ShowContainer as _};
use craft::ui::display::{PictureSize, Text};
use craft::ui::layout::RowAlign;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::patterns::presets::{PresetBrowser, PresetEvent, PresetFns, PresetListStyle, PresetRow, PresetRowMenu, PresetSource, PresetState};
use craft::ui::runtime::env::Env;
use craft::ui::sections::Panel;
use craft::ui::text::TextField;
use craft::ui::tile_grid::{CaptionPlace, TileZoom};
use egui::Ui;
use egui_phosphor::regular as ic;
use serde_json::json;
#[cfg(not(target_arch = "wasm32"))]
use snipetexture_engine::formats::mcmat::MCMAT_EXT;
use snipetexture_engine::geom::glam::Vec2;
use snipetexture_engine::orb_preview::MAX_PREVIEW_SIZE_PX;

use crate::SnipeTextureApp;
use crate::decal_drop::DecalDrop;
use crate::i18n::{tr, trf};
use crate::shelf_entry::{ShelfEntry, ShelfKey};
use crate::shelf_query::ShelfQuery;
use crate::state::UiState;
use crate::thumbs::{AppThumbKey, Thumbs};

/// The side of the picture a dragged tile shows by the pointer, in points: the medium tile's picture, which the grid already rendered
const DRAG_PICTURE_SIDE: f32 = 60.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Materials,
    Smart,
    Masks,
    Filters,
    Brushes,
    Alphas,
    /// Procedural patterns and the project's images
    Textures,
    Environments,
}

/// The shelf tabs: icon and (English, translated where shown) name
pub(crate) const TABS: [(Tab, &str, &str); 8] = [
    (Tab::Materials, ic::SPHERE, "Materials"),
    (Tab::Smart, ic::STACK, "Smart materials"),
    (Tab::Masks, ic::CIRCLE_HALF, "Smart masks"),
    (Tab::Filters, ic::FUNNEL, "Filters"),
    (Tab::Brushes, ic::PAINT_BRUSH_BROAD, "Brushes"),
    (Tab::Alphas, ic::SHAPES, "Alphas"),
    (Tab::Textures, ic::IMAGE, "Textures"),
    (Tab::Environments, ic::SUN_HORIZON, "Environments"),
];

/// A shelf asset: built in (by id), a saved smart material (file path) or an image resource.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asset {
    Material(&'static str),
    SmartMask(&'static str),
    /// A smart mask file the user saved
    SavedMask(String),
    Filter(&'static str),
    Alpha(&'static str),
    Library(String),
    Texture(String),
}

impl Asset {
    /// Assets that add layers (built-in and saved smart materials).
    pub fn is_material(&self) -> bool {
        matches!(self, Asset::Material(_) | Asset::Library(_))
    }

    /// Assets a 3D view drop puts on the texture set under the pointer
    pub fn goes_onto_set(&self) -> bool {
        self.is_material() || matches!(self, Asset::Texture(_))
    }
}

/// The drag-and-drop payload of a shelf tile.
#[derive(Clone)]
pub struct ShelfDrag {
    pub asset: Asset,
    pub label: String,
}

/// Apply `asset` the way a shelf click does: a simple material becomes the brush's material (no
/// layer), a smart material does nothing (its tile is highlighted), a smart mask on the selected layer, a filter on the selection (its mask when the mask is selected), an alpha
/// on the brush, a texture as an image fill.
pub fn apply(app: &mut SnipeTextureApp, asset: &Asset) {
    let (cmd, params) = match asset {
        Asset::Material(id) if snipetexture_engine::materials::brush_values(id).is_some() => ("tool.material", json!({"material": id})),

        // A smart material (several layers) is no brush material: a click only highlights its tile, dragging adds the layers
        Asset::Material(_) => return,
        Asset::Library(path) => ("material.load", json!({"path": path})),
        Asset::SmartMask(id) => ("mask.smart.apply", json!({"name": id})),
        Asset::SavedMask(path) => ("mask.smart.apply", json!({"path": path})),
        Asset::Filter(id) => {
            let content = crate::layers_panel::targets_content(app);
            if app.run("effect.add.filter", json!({"filter": id, "target": if content { "content" } else { "mask" }})).is_some()
                && content
                && let Some(name) = unpainted_paint_layer(app)
            {
                // Otherwise the filter seems to do nothing: it has nothing to change yet
                app.toast(trf("\"{layer}\" has no paint yet: the filter changes what you paint on it.", &[("layer", &name)]), false);
            }
            return;
        }
        Asset::Alpha(id) => ("tool.brush", json!({"alpha": {"library": id}})),
        Asset::Texture(name) => ("layer.add.image", json!({"name": name})),
    };

    app.run(cmd, params);
}

/// Apply `asset` the way a drop on a view does: a material becomes a new fill layer (a smart
/// material a folder) at the top of the stack; everything else as a click
fn apply_dropped(app: &mut SnipeTextureApp, asset: &Asset) {
    match asset {
        Asset::Material(id) => {
            app.run("material.apply", json!({"material": id, "top": true}));
        }
        Asset::Library(path) => {
            app.run("material.load", json!({"path": path, "top": true}));
        }
        _ => apply(app, asset),
    }
}

/// The selected layer's name when it is a paint layer with nothing painted (in itself or in its
/// content paint effects).
fn unpainted_paint_layer(app: &SnipeTextureApp) -> Option<String> {
    use snipetexture_engine::core::{EffectKind, LayerKind};
    let s = &app.session;
    let layer = s.selected_layer().and_then(|id| s.doc.project.content_layer(id))?;
    if !matches!(layer.kind, LayerKind::Paint) {
        return None;
    }

    let ids: Vec<_> = std::iter::once(layer.id).chain(layer.content_effects.iter().filter(|e| matches!(e.kind, EffectKind::Paint)).map(|e| e.id)).collect();
    let painted = s.doc.pixels.layers.iter().any(|((id, _), img)| ids.contains(id) && img.allocated_count() > 0);
    (!painted).then(|| layer.name.clone())
}

/// Which dock tab an Assets panel is: each keeps its own query
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShelfPanel {
    /// The first panel, whose query is the flat `UiState` shelf keys
    First,
    /// The panel the folder button opens, with `UiState::shelf_second`
    Second,
}

/// The texture set under the pointer while a shelf material or image is dragged over the 3D view `response`: the set a drop there goes to
pub fn drop_set(app: &SnipeTextureApp, ui: &Ui, response: &egui::Response) -> Option<usize> {
    if app.ui.mode != crate::state::Mode::Painting {
        return None;
    }

    response.dnd_hover_payload::<ShelfDrag>().filter(|drag| drag.asset.goes_onto_set())?;
    set_under_pointer(app, ui, response)
}

/// The texture set of the surface under the pointer in the 3D view `response`
fn set_under_pointer(app: &SnipeTextureApp, ui: &Ui, response: &egui::Response) -> Option<usize> {
    let local_position = ui.input(|input| input.pointer.interact_pos())? - response.rect.min;
    app.session.texture_set_at(Vec2::new(local_position.x, local_position.y), app.session.viewport)
}

/// Highlight accepted shelf assets on hover and apply them on drop. In the 3D view a material or image goes to the texture set under the pointer, highlighted by the view itself ([`drop_set`])
pub fn drop_target(app: &mut SnipeTextureApp, ui: &Ui, response: &egui::Response, zone: DropZone) {
    if app.ui.mode != crate::state::Mode::Painting {
        return;
    }

    if zone == DropZone::View3d {
        DecalDrop::show_menu(app, ui, response);
    }

    let accepts = |drag: &ShelfDrag| match drag.asset {
        Asset::Alpha(_) => true,
        Asset::Material(_) | Asset::Library(_) => zone != DropZone::Brush,
        Asset::Texture(_) => zone == DropZone::View3d,
        Asset::SmartMask(_) | Asset::SavedMask(_) | Asset::Filter(_) => false,
    };
    let onto_set = |asset: &Asset| zone == DropZone::View3d && asset.goes_onto_set();
    if let Some(drag) = response.dnd_hover_payload::<ShelfDrag>().filter(|drag| accepts(drag)) {
        // The 3D view outlines the set under the pointer itself; its background takes nothing
        if !onto_set(&drag.asset) {
            crate::shelf_drag_ghost::outline_target(ui, response.rect);
        } else if set_under_pointer(app, ui, response).is_some() {
            crate::shelf_drag_ghost::accept(ui.ctx());
        }
    }

    /// This panel's query as `ui` holds it
    pub(crate) fn query(self, ui: &UiState) -> ShelfQuery {
        match self {
            ShelfPanel::First => {
                ShelfQuery { filter: ui.shelf_filter.clone(), tab: ui.shelf_tab, path: ui.shelf_path.clone(), favorites_only: ui.shelf_favorites_only }
            }
            ShelfPanel::Second => ui.shelf_second.clone(),
        }
    }

    /// Writes `query` back to where this panel keeps it
    pub(crate) fn store(self, ui: &mut UiState, query: ShelfQuery) {
        match self {
            ShelfPanel::First => {
                ui.shelf_filter = query.filter;
                ui.shelf_tab = query.tab;
                ui.shelf_path = query.path;
                ui.shelf_favorites_only = query.favorites_only;
            }
            ShelfPanel::Second => ui.shelf_second = query,
        }
    }
}

/// The Assets panel body (a dock tab)
pub fn body(app: &mut SnipeTextureApp, ui: &mut Ui) {
    let filter = app.ui.shelf_filter.to_lowercase();
    scan_library(app);
    let all_entries = ShelfEntry::all(app);
    let paths = crate::shelf_folders::with_every_library(crate::shelf_folders::paths(&all_entries));

    // A folder that is gone (its last image removed) shows everything again
    if !paths.iter().any(|path| path.starts_with(&query.path)) {
        query.path.clear();
    }

    let folder = query.path.clone();
    let favorites_only = query.favorites_only;
    let mut matching: Vec<(ShelfEntry, Option<usize>)> = {
        // A duplicated preference keeps the first rank it had on disk
        let mut ranks = HashMap::with_capacity(app.ui.shelf_favorites.len());
        for (rank, favorite) in app.ui.shelf_favorites.iter().enumerate() {
            ranks.entry((favorite.kind.as_str(), favorite.id.as_str())).or_insert(rank);
        }

        all_entries
            .into_iter()
            .filter(|entry| {
                let (label, search_name) = entry.search_texts();
                matches(matcher.as_ref(), &[&label, &search_name])
            })
            .filter_map(|entry| {
                let rank = if ranks.is_empty() { None } else { ranks.get(&entry.identity()).copied() };
                (!favorites_only || rank.is_some()).then_some((entry, rank))
            })
            .collect()
    };

    // Hiding non-applicable folders, Filter by path lists only the folders of the assets the search, the type and the
    // favorites keep, in any folder
    let hiding = app.ui.shelf_panes.filter_by_path && app.ui.shelf_panes.hide_non_applicable;
    let mut applicable = if hiding {
        crate::shelf_folders::paths(matching.iter().map(|(entry, _)| entry).filter(|entry| crate::shelf_tabs::shows(query.tab, entry.tab())))
    } else {
        Vec::new()
    };

    // All libraries includes every result without constructing an asset path
    if !folder.is_empty() {
        matching.retain(|(entry, _)| entry.in_folder(&folder));
    }

    let mut counts: Vec<usize> = TABS.iter().map(|(tab, _, _)| matching.iter().filter(|(entry, _)| entry.tab() == *tab).count()).collect();

    // Saved smart materials and masks count toward their tabs even without tiles; they can't be favorites yet
    let in_user_library = !favorites_only && folder.len() <= 1 && folder.first().is_none_or(|library| library == crate::shelf_entry::USER);
    for (tab, masks) in [(Tab::Smart, false), (Tab::Masks, true)] {
        let saved = crate::shelf_library::saved_matching(app, matcher.as_ref(), masks);
        if in_user_library && let Some(count) = TABS.iter().position(|(shown, _, _)| *shown == tab).and_then(|position| counts.get_mut(position)) {
            *count += saved;
        }
        if hiding && !favorites_only && saved > 0 && crate::shelf_tabs::shows(query.tab, tab) {
            applicable.push(vec![crate::shelf_entry::USER.to_string()]);
        }
    }
    let pane_folders: &[Vec<String>] = if hiding { &applicable } else { &paths };

    // PLAN: assumed `shelf_tabs::shows(tab: usize, kind: Tab) -> bool` stays (as.A6 lists it as replaced; the rule "no type picked shows every type" lives there)
    let tab = query.tab;
    let show_user_brushes = !favorites_only
        && crate::shelf_tabs::shows(tab, Tab::Brushes)
        && folder.len() <= 2
        && folder.iter().zip([crate::shelf_entry::USER, "Brushes"]).all(|(selected, part)| selected == part);
    let saved = [Tab::Smart, Tab::Masks].map(|kind| in_user_library && crate::shelf_tabs::shows(tab, kind));
    let mut entries: Vec<_> = matching.into_iter().filter(|(entry, _)| crate::shelf_tabs::shows(tab, entry.tab())).collect();

    // Favorites first, the most recently added first, then by name
    entries.sort_by_cached_key(|(entry, rank)| (rank.unwrap_or(usize::MAX), entry.label().to_lowercase()));

    let input = GridInput { entries: &entries, matcher: matcher.as_ref(), filter: query.filter.clone(), saved, show_user_brushes };

        // Saved smart materials are files in the user's library, without folders of their own
        let saved_materials = in_user_library && shown_tab.is_none_or(|shown| shown == Tab::Smart);
        let saved_masks = in_user_library && shown_tab.is_none_or(|shown| shown == Tab::Masks);
        grid(app, ui, &entries, grid_rect.height(), [saved_materials, saved_masks], show_user_brushes, &filter);
    });
    ui.scope_builder(egui::UiBuilder::new().max_rect(toolbar_rect), |ui| crate::shelf_toolbar::show(app, ui));
}

/// The tiles of `entries` in a scroll area `height` high, then user brushes, saved smart materials and saved smart masks when selected
fn grid(app: &mut SnipeTextureApp, ui: &mut Ui, entries: &[(ShelfEntry, Option<usize>)], height: f32, saved: [bool; 2], show_user_brushes: bool, filter: &str) {
    let ctx = ui.ctx().clone();
    let view = app.ui.shelf_view;
    let selected: Option<(String, String)> = ctx.data(|data| data.get_temp(egui::Id::unique(SELECTED_TILE)));
    egui::ScrollArea::vertical()
        .id_salt("shelf_scroll")
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .max_height(height)
        .show(ui, |ui| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                tiles(ui, |ui| {
                    for (entry, rank) in entries {
                        let is_selected = selected.as_ref().is_some_and(|(kind, id)| entry.identity() == (kind.as_str(), id.as_str()));
                        entry_tile(app, ui, &ctx, entry, view, is_selected, rank.is_some());
                    }
                });
                if show_user_brushes {
                    user_brushes(app, ui, filter);
                }
                for (shown, masks) in saved.into_iter().zip([false, true]) {
                    if shown {
                        library(app, ui, filter, masks);
                    }
                }
            });
            crate::shelf_panes::show(app, ui, query, pane_folders, |app, ui, _| grid(app, ui, &input));
        });
}

/// Whether a library file is a saved smart mask (not a smart material)
pub(crate) fn is_saved_mask(path: &std::path::Path) -> bool {
    path.extension().is_some_and(|extension| extension == snipetexture_engine::smart_masks::SMART_MASK_EXT)
}

/// How many of the user's saved smart masks (`masks`) or smart materials match `filter` (none until the library is read)
fn saved_matching(app: &SnipeTextureApp, filter: &str, masks: bool) -> usize {
    app.library.iter().flatten().filter(|path| is_saved_mask(path) == masks && matches(filter, &[saved_material_name(path)])).count()
}

/// The search field: a live filter on names (and categories) with a clear button while it has text
fn search_field(app: &mut SnipeTextureApp, ui: &mut Ui) {
    let tokens = Tokens::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(RichText::new(ic::MAGNIFYING_GLASS).color(tokens.text_dim));
        let clear_width = if app.ui.shelf_filter.is_empty() { 0.0 } else { ui.spacing().interact_size.y + ui.spacing().item_spacing.x };
        let field = egui::TextEdit::singleline(&mut app.ui.shelf_filter).hint_text(tr("Search")).desired_width(ui.available_width() - clear_width);
        ui.add(field);
        if !app.ui.shelf_filter.is_empty() && ui.add(egui::Button::new(ic::X).frame(false)).on_hover_text(tr("Clear")).clicked() {
            app.ui.shelf_filter.clear();
        }
    });
}

pub(crate) fn matches(filter: &str, texts: &[&str]) -> bool {
    filter.is_empty() || texts.iter().any(|t| t.to_lowercase().contains(filter))
}

pub(crate) fn header(ui: &mut Ui, text: &str) {
    let tk = Tokens::get(ui.ctx());
    ui.add_space(2.0);
    ui.label(RichText::new(text).size(11.0).color(tk.text_dim));
}

pub(crate) fn tiles(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(TILE_GAP, TILE_GAP);
        body(ui);
    });
    ui.add_space(SECTION_GAP);
}

/// Read the user's saved smart materials (desktop library folder and the added library locations) unless they are already listed
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn scan_library(app: &mut SnipeTextureApp) {
    if app.library.is_some() {
        return;
    }
}

    let saved_asset = |path: &std::path::PathBuf| {
        path.extension()
            .is_some_and(|extension| extension == "tcmat" || extension == MCMAT_EXT || extension == snipetexture_engine::smart_masks::SMART_MASK_EXT)
    };

    // The library folder, then each location added in Settings > Libraries
    let added = app.ui.prefs.libraries.iter().map(|location| std::path::PathBuf::from(location.path.trim()));
    let mut files: Vec<std::path::PathBuf> = std::iter::once(crate::library_dir())
        .chain(added.filter(|path| path.is_absolute()))
        .filter_map(|folder| std::fs::read_dir(folder).ok())
        .flatten()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(saved_asset)
        .collect();
    files.sort();
    files.dedup();
    app.library = Some(files);
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn scan_library(_: &mut SnipeTextureApp) {}

/// A saved smart material's name: its file name without the extension
pub(crate) fn saved_material_name(path: &std::path::Path) -> &str {
    path.file_stem().and_then(|stem| stem.to_str()).unwrap_or(SAVED_MATERIAL_NAME)
}

/// The user's saved smart materials matching `filter`, as rows under the grid
#[cfg(not(target_arch = "wasm32"))]
fn library(app: &mut SnipeTextureApp, ui: &mut Ui, filter: &str, masks: bool) {
    let tokens = Tokens::get(ui.ctx());
    let mut paths = app.library.iter().flatten().filter(|path| is_saved_mask(path) == masks && matches(filter, &[saved_material_name(path)])).peekable();
    let has_rows = paths.peek().is_some();
    if !filter.is_empty() && !has_rows {
        return;
    }

    let rescan = ui
        .horizontal(|ui| {
            header(ui, if masks { tr("My smart masks") } else { tr("My smart materials") });
            ui.small_button(ic::ARROW_CLOCKWISE).on_hover_text(tr("Rescan the library folder")).clicked()
        })
        .inner;
    if !has_rows {
        let hint = if masks { tr("Right-click a layer > Create smart mask") } else { tr("Right-click a layer > Create smart material") };
        ui.label(RichText::new(hint).size(HINT_SIZE).color(tokens.text_dim));
    }

    let mut selected = Vec::new();
    for path in paths {
        let label = saved_material_name(path);

        // MaterialCraft materials (sent from MaterialCraft) show a graph
        let glyph = if masks {
            ic::CIRCLE_HALF
        } else if path.extension().is_some_and(|extension| extension == MCMAT_EXT) {
            ic::GRAPH
        } else {
            ic::SPHERE
        };
        let response = ui.add(egui::Button::selectable(false, format!("{glyph}  {label}")).sense(Sense::click_and_drag())).on_hover_ui(|ui| {
            let hover = if masks {
                "{file}: replace the selected layer's mask (or drag it onto a layer in the stack)"
            } else {
                "{file}: add above the selected layer (or drag it into the layer stack or onto the viewport)"
            };
            ui.label(crate::i18n::trf(hover, &[("file", &path.display())]));
        });
        if response.drag_started() || response.clicked() {
            let location = path.display().to_string();
            let asset = if masks { Asset::SavedMask(location) } else { Asset::Library(location) };
            if response.drag_started() {
                response.dnd_set_drag_payload(ShelfDrag { asset, label: label.to_owned(), thumb: None });
            } else {
                selected.push(asset);
            }
        }
    }

    if rescan {
        app.library = None;
    }

    for asset in selected {
        apply(app, &asset);
    }

    ui.add_space(SECTION_GAP);
}

#[cfg(target_arch = "wasm32")]
fn library(_: &mut SnipeTextureApp, _: &mut Ui, _: &str, _: bool) {}

/// The tile of `entry`, outlined when `selected`: a click applies it, a right-click opens its menu
fn entry_tile(app: &mut SnipeTextureApp, ui: &mut Ui, ctx: &egui::Context, entry: &ShelfEntry, view: ShelfView, selected: bool, favorite: bool) {
    // An image removed this frame has nothing to show
    if let ShelfEntry::Image(name) = entry
        && !app.session.images.contains_key(name)
    {
        return;
    }

    let custom_file = crate::shelf_custom_preview::file_for(&app.ui.shelf_custom_previews, entry);
    let asset = entry.asset();
    let session = &app.session;
    let response = tile_in_view(
        ui,
        &mut app.thumbs,
        |ui, thumbs| custom_file.and_then(|file| thumbs.custom_preview(ui.ctx(), file)).or_else(|| entry.thumbnail(thumbs, session, ui.ctx())),
        |thumbs| match entry {
            ShelfEntry::SavedBrush { path: Some(path), .. } => Some(thumbs.saved_brush_preview(path, &session.images)),
            _ => entry.preview(session),
        },
        entry.label(),
        asset.as_ref(),
        view,
    );

    if selected || entry.in_use(app) {
        let tokens = Tokens::get(ctx);
        let width = if selected { SELECTED_OUTLINE_WIDTH } else { IN_USE_OUTLINE_WIDTH };
        ui.painter().rect_stroke(response.rect, TILE_ROUNDING, Stroke::new(width, tokens.accent), egui::StrokeKind::Inside);
    }

    if entry.includes_randomness() {
        randomness_badge(ui.painter(), view.thumbnail_rect(response.rect));
    }
    if favorite {
        crate::shelf_favorite::star(ui.painter(), view.thumbnail_rect(response.rect), Tokens::get(ctx).warning);
        ctx.accesskit_node_builder(response.id, |node| node.set_description(tr("Favorite")));
    }

    if response.clicked() || response.secondary_clicked() {
        let (kind, id) = entry.identity();
        ctx.data_mut(|data| data.insert_temp(egui::Id::unique(SELECTED_TILE), (kind.to_string(), id.to_string())));
    }
    if response.clicked() {
        entry.activate(app);
    }

    crate::shelf_menu::show(app, &response, entry);
}

/// Asset tile with optional dragging and a larger hover preview, at the medium size
pub(crate) fn tile(
    ui: &mut Ui,
    thumbs: &mut Thumbs,
    texture: impl FnOnce(&Ui, &mut Thumbs) -> Option<egui::TextureHandle>,
    preview: impl FnOnce() -> ShelfPreview,
    label: &str,
    drag: Option<&Asset>,
) -> egui::Response {
    tile_in_view(ui, thumbs, texture, |_| Some(preview()), label, drag, ShelfView::Medium)
}

/// [`tile`] at `view`'s size: a grid tile with the name under the thumbnail, or a list row with it beside; `preview` runs on hover
fn tile_in_view(
    ui: &mut Ui,
    thumbs: &mut Thumbs,
    texture: impl FnOnce(&Ui, &mut Thumbs) -> Option<egui::TextureHandle>,
    preview: impl FnOnce(&mut Thumbs) -> Option<ShelfPreview>,
    label: &str,
    drag: Option<&Asset>,
    view: ShelfView,
) -> egui::Response {
    let tokens = Tokens::get(ui.ctx());
    let sense = if drag.is_some() { Sense::click_and_drag() } else { Sense::click() };
    let (rect, response) = ui.allocate_exact_size(view.tile_size(ui.available_width()), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let texture = if ui.is_rect_visible(rect) { texture(ui, thumbs) } else { None };
    if let Some(asset) = drag
        && response.drag_started()
    {
        response.dnd_set_drag_payload(ShelfDrag { asset: asset.clone(), label: label.to_string(), thumb: texture.clone() });
    }

    let painter = ui.painter();
    if response.hovered() || response.dragged() {
        painter.rect_filled(rect, TILE_ROUNDING, tokens.row_hover);
    }

    let image_rect = view.thumbnail_rect(rect);
    thumbnail(painter, texture.as_ref(), image_rect, &tokens);
    if view.name_beside() {
        let left = image_rect.right() + crate::shelf_view::LIST_NAME_GAP;
        let galley = painter.layout_job(one_line(label, rect.right() - left - LABEL_MARGIN, tokens.text));
        painter.galley(egui::pos2(left, rect.center().y - galley.size().y * 0.5), galley, tokens.text);
    } else {
        let galley = painter.layout_job(one_line(label, rect.width() - LABEL_MARGIN, tokens.text));
        painter.galley(egui::pos2(rect.center().x - galley.size().x * 0.5, image_rect.bottom() + LABEL_GAP), galley, tokens.text);
    }

    let big = if response.hovered() { preview(thumbs).and_then(|preview| big_preview(ui, thumbs, || preview)) } else { None };
    response.on_hover_ui(|ui| hover_preview(ui, texture.as_ref(), big.as_ref(), label))
}

/// Three light, dark-rimmed dots at the thumbnail's bottom-right corner: the asset includes randomness
fn randomness_badge(painter: &egui::Painter, thumbnail: egui::Rect) {
    let corner = thumbnail.right_bottom() - vec2(BADGE_INSET, BADGE_INSET);
    for offset in [vec2(0.0, 0.0), vec2(-BADGE_DOT_SPACING, 0.0), vec2(-BADGE_DOT_SPACING * 0.5, -BADGE_DOT_SPACING)] {
        painter.circle(corner + offset, BADGE_DOT_RADIUS, BADGE_DOT_FILL, Stroke::new(BADGE_DOT_RIM, BADGE_DOT_RIM_COLOR));
    }
}

/// A tile label on one line, cut with "…" past `width` points (the hover popup shows the whole name)
fn one_line(label: &str, width: f32, color: Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::single_section(label.to_string(), egui::TextFormat::simple(egui::FontId::proportional(LABEL_FONT_SIZE), color));
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    job
}

/// Start rendering during the popup delay once the pointer rests
fn big_preview(ui: &Ui, thumbs: &mut Thumbs, preview: impl FnOnce() -> ShelfPreview) -> Option<egui::TextureHandle> {
    let ctx = ui.ctx();
    let preview = preview();
    let requested_size_px = (BIG_PREVIEW_SIZE * ctx.pixels_per_point()).round() as usize;

    // High display scales must respect the orb camera's allocation limit
    let on_the_orb = matches!(
        &preview,
        ShelfPreview::SmartMask(_)
            | ShelfPreview::Generator(_)
            | ShelfPreview::Curvature { .. }
            | ShelfPreview::GeneratorSet { .. }
            | ShelfPreview::SmartMaterial(_)
    );
    let size_px = if on_the_orb { requested_size_px.clamp(1, MAX_PREVIEW_SIZE_PX) } else { requested_size_px };

    // Scrolling moves tiles beneath a stationary pointer
    let idle_seconds = ui.input(|input| if input.is_scrolling() { 0.0 } else { input.pointer.time_since_last_movement().min(input.time_since_last_scroll()) });
    if idle_seconds >= BIG_PREVIEW_DWELL {
        return thumbs.big(ctx, preview, size_px);
    }

    ctx.request_repaint_after_secs(BIG_PREVIEW_DWELL - idle_seconds);
    thumbs.rendered_big(ctx, &preview, size_px)
}

/// `texture` drawn into `rect`, or a dim loading icon while it renders
fn thumbnail(painter: &egui::Painter, texture: Option<&egui::TextureHandle>, rect: egui::Rect, tk: &Tokens) {
    match texture {
        Some(texture) => {
            painter.image(texture.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
        None => {
            let font = egui::FontId::proportional(rect.width() * LOADING_ICON_SCALE);
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                egui_phosphor::regular::ARROWS_CLOCKWISE,
                font,
                tk.text_dim.gamma_multiply(LOADING_ICON_OPACITY),
            );
        }
    }
}

/// Use the thumbnail as a placeholder until the hover preview arrives
fn hover_preview(ui: &mut Ui, small: Option<&egui::TextureHandle>, big: Option<&egui::TextureHandle>, label: &str) {
    let tk = Tokens::get(ui.ctx());
    ui.set_max_width(BIG_PREVIEW_SIZE);
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(BIG_PREVIEW_SIZE, BIG_PREVIEW_SIZE), Sense::hover());
        thumbnail(ui.painter(), big.or(small), rect, &tk);
        ui.add_space(BIG_PREVIEW_LABEL_GAP);
        ui.label(label);
    });
}

/// Manage the user brush library through engine commands
pub(crate) fn user_brushes(app: &mut SnipeTextureApp, ui: &mut Ui, filter: &str) {
    let names: Vec<String> = app.session.brush_presets.list.iter().map(|preset| preset.name.clone()).filter(|name| matches(filter, &[name])).collect();
    if !filter.is_empty() && names.is_empty() {
        return;
    }

    header(ui, tr("My brushes"));
    let rename_id = ui.make_persistent_id("brush_preset_rename");
    let mut renaming: Option<(String, String)> = ui.data_mut(|data| data.get_temp(rename_id));

    for name in names {
        ui.horizontal(|ui| {
            if renaming.as_ref().is_some_and(|(old, _)| *old == name) {
                let Some((old_name, new_name)) = renaming.as_mut() else { return };

                let edit = ui.add(egui::TextEdit::singleline(new_name).desired_width(120.0));
                let (confirmed, cancelled) =
                    (edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)), ui.input(|input| input.key_pressed(egui::Key::Escape)));
                if !edit.has_focus() && !confirmed && !cancelled {
                    edit.request_focus();
                }

                if confirmed {
                    // A failed rename is reported by the command; the row goes back to its name either way
                    app.run("brush.preset.rename", json!({"name": old_name, "to": new_name}));
                }
                if confirmed || cancelled {
                    renaming = None;
                }

                return;
            }

            let use_button =
                ui.add(egui::Button::selectable(false, format!("{}  {name}", ic::PAINT_BRUSH_BROAD))).on_hover_text(tr("Use this brush (with its size)"));
            if use_button.clicked() {
                app.run("brush.preset.apply", json!({"preset": name}));
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button(ic::TRASH).on_hover_text(tr("Delete this brush")).clicked() {
                    app.run("brush.preset.delete", json!({"name": name}));
                }
                if ui.small_button(ic::ARROWS_CLOCKWISE).on_hover_text(tr("Replace with the current brush")).clicked() {
                    app.run("brush.preset.store", json!({"name": name, "overwrite": true}));
                }
                if ui.small_button(ic::PENCIL_SIMPLE).on_hover_text(tr("Rename this brush")).clicked() {
                    renaming = Some((name.clone(), name.clone()));
                }
            });
        });
    }

    ui.data_mut(|data| match renaming {
        Some(rename) => {
            data.insert_temp(rename_id, rename);
        }
        None => {
            data.remove_temp::<(String, String)>(rename_id);
        }
    });

    ui.horizontal(|ui| {
        let name_id = ui.make_persistent_id("brush_preset_name");
        let mut new_name: String = ui.data_mut(|data| data.get_temp(name_id)).unwrap_or_default();
        ui.add(egui::TextEdit::singleline(&mut new_name).hint_text(tr("Brush name")).desired_width(110.0));
        if ui.add_enabled(!new_name.trim().is_empty(), egui::Button::new(tr("Save current brush"))).clicked()
            && app.run("brush.preset.store", json!({"name": new_name})).is_some()
        {
            entry.activate(app);
        }
        ui.data_mut(|data| data.insert_temp(name_id, new_name));
    });
    ui.add_space(6.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_label_stays_on_one_line_ending_in_an_ellipsis() {
        let width = 60.0;
        let mut laid_out = None;
        let mut output = egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
            laid_out = Some(ui.painter().layout_job(one_line("Steel Painted Rust Leaks Extra", width, Color32::WHITE)));
        });

        // The font atlas upload is not under test
        output.textures_delta.clear();
        let galley = laid_out.unwrap();

        assert_eq!(galley.rows.len(), 1);
        assert!(galley.size().x <= width);
        assert_eq!(galley.rows[0].glyphs.last().map(|glyph| glyph.chr), Some('…'));
    }

    /// Saved smart materials in a location added in Settings > Libraries are listed with the library folder's
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_shelf_lists_saved_materials_of_added_library_locations() {
        let dir = std::env::temp_dir().join(format!("tc-shelf-added-library-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let saved = dir.join("Rusty Plate.tcmat");
        std::fs::write(&saved, b"").unwrap();
        std::fs::write(dir.join("notes.txt"), b"").unwrap();
        let session = snipetexture_engine::Session::closed().unwrap();
        let context = egui::Context::default();
        let mut app = SnipeTextureApp::new(&eframe::CreationContext::_new_kittest(context.clone()), session);
        scan_library(&mut app);

        let prefs = serde_json::json!({"prefs": {"libraries": [{"name": "plates", "path": dir}]}});
        assert_eq!(crate::control::handle(&mut app, &context, "ui.set", &prefs)["ok"], true);
        scan_library(&mut app);

        let listed = app.library.as_ref().unwrap();
        assert!(listed.contains(&saved), "{listed:?}");
        assert!(!listed.iter().any(|path| path.extension().is_some_and(|extension| extension == "txt")), "only saved assets are listed");

        let prefs = serde_json::json!({"prefs": {"libraries": []}});
        assert_eq!(crate::control::handle(&mut app, &context, "ui.set", &prefs)["ok"], true);
        scan_library(&mut app);

        assert!(!app.library.as_ref().unwrap().contains(&saved));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
