//! The shelf's side panes left of the grid, toggled from the footer: saved searches and the folder tree

use craft::behavior::cursor::IconId;
use craft::behavior::dock::SplitSize;
use craft::behavior::flow::Axis;
use craft::behavior::{Selection, SelectionChange, keyed};
use craft::ui::buttons::IconButton;
use craft::ui::contract::CollectionEvent;
use craft::ui::contract::{Bind, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, SizeLimits};
use craft::ui::docking::SplitArea;
use craft::ui::docking::SplitFramesCx as _;
use craft::ui::docking::tree::FrameRules;
use craft::ui::layout_components::Stack;
use craft::ui::list::{List, ListRow};
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::sections::{HeaderStrength, Section};
use egui::{Ui, vec2};
use serde::{Deserialize, Serialize};

use crate::SnipeTextureApp;
use crate::i18n::{n_, tr};
use crate::project_form::NOT_AVAILABLE;
use crate::saved_search::SavedSearch;
use crate::shelf::TABS;
use crate::shelf_query::ShelfQuery;

// PLAN: assumed module paths `craft::ui::{buttons, list, menu, sections, docking}` and that `CollectionResponse` reports the row whose context menu is open as `menu: Option<K>`; assumed `SizeLimits` and `Selection`/`SelectMode`/`CollectionEvent` are exported from `craft::ui::contract`.

/// The least width of the panes' column
const COLUMN_MIN_WIDTH_POINTS: f32 = 110.0;
/// The grid keeps at least this much width when the divider is dragged right
const GRID_MIN_WIDTH_POINTS: f32 = 80.0;
/// The least height of one pane of the column
const PANE_MIN_HEIGHT_POINTS: f32 = 40.0;
/// The built-in saved search after "All" that shows only the favorite assets
const FAVORITES: &str = n_("Favorites");
/// The reference's other built-in saved searches, shown greyed until they work
const UNAVAILABLE_SEARCHES: [&str; 2] = [n_("3D Assets"), n_("Flattened layers")];
/// The reference's font libraries after the asset libraries, shown greyed until they work
const FONT_LIBRARIES: [&str; 2] = [n_("System fonts"), n_("User fonts")];

/// Which side panes are open
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShelfPanes {
    pub saved_searches: bool,
    pub filter_by_path: bool,
    /// Filter by path lists only the folders with assets matching the search and tab
    pub hide_non_applicable: bool,
}

/// The toolbar's buttons that open and close the panes
pub(crate) fn toggles(app: &mut SnipeTextureApp, ui: &mut Ui, size: f32) {
    let panes = &mut app.ui.shelf_panes;
    if icon_button(ui, ic::BOOKMARKS_SIMPLE, tr("Saved searches"), panes.saved_searches, size).clicked() {
        panes.saved_searches = !panes.saved_searches;
    }
    if icon_button(ui, ic::TREE_STRUCTURE, tr("Filter by path"), panes.filter_by_path, size).clicked() {
        panes.filter_by_path = !panes.filter_by_path;
    }
}

/// The width of the panes' column in a panel `width` wide, or None while no pane is open
pub(crate) fn column_width(app: &SnipeTextureApp, width: f32) -> Option<f32> {
    let panes = &app.ui.shelf_panes;
    let share = app.ui.shelf_panes_share;
    (panes.saved_searches || panes.filter_by_path)
        .then(|| (width * share).min(width - EDGE_WIDTH_POINTS - GRID_MIN_WIDTH_POINTS).max(COLUMN_MIN_WIDTH_POINTS).min(width))
}

/// The draggable edge between the panes' column (`column` wide) and the grid in a panel `width` wide
pub(crate) fn edge(app: &mut SnipeTextureApp, ui: &mut Ui, column: f32, width: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(EDGE_WIDTH_POINTS, ui.available_height()), egui::Sense::hover());
    let visuals = ui.visuals();
    let line_stroke = visuals.widgets.noninteractive.bg_stroke;
    let widest = (width - EDGE_WIDTH_POINTS - GRID_MIN_WIDTH_POINTS).max(COLUMN_MIN_WIDTH_POINTS);
    if width > 0.0 && widest > COLUMN_MIN_WIDTH_POINTS {
        let colors =
            ResizeHandleStyle { hovered: visuals.widgets.hovered.bg_fill, dragged: visuals.widgets.active.bg_fill, focused: visuals.selection.bg_fill };
        let delta = ResizeHandle::new(ui.scope_id().with("shelf_panes_edge"), Axis::X, rect, tr("Resize Assets filter panes and grid"), colors)
            .hit_margin(0.0)
            .value(column.clamp(COLUMN_MIN_WIDTH_POINTS, widest), COLUMN_MIN_WIDTH_POINTS..=widest)
            .show(ui);
        if delta != 0.0 {
            app.ui.shelf_panes_share = (column + delta).clamp(COLUMN_MIN_WIDTH_POINTS, widest) / width;
        }
    }
    ui.painter().vline(rect.center().x, rect.y_range(), line_stroke);
}

/// Draws the open panes and a divider when both are visible.
pub(crate) fn column(app: &mut SnipeTextureApp, ui: &mut Ui, paths: &[Vec<String>], applicable: &[Vec<String>]) {
    // Keep long names on one line in the narrow column
    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);

    let rect = ui.available_rect_before_wrap();
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }

    let limits = |side: &Side| match side {
        Side::Column => SizeLimits::at_least(vec2(COLUMN_MIN_WIDTH_POINTS, 0.0)),
        Side::Grid => SizeLimits::at_least(vec2(GRID_MIN_WIDTH_POINTS, 0.0)),
    };

    if show_saved_searches && search_rect.height() > 0.0 {
        let mut pane = ui.new_child(UiBuilder::new().id_salt("saved_searches").max_rect(search_rect));
        pane.set_clip_rect(search_rect.intersect(ui.clip_rect()));
        saved_searches(app, &mut pane);
    }
    if show_path_filter && path_rect.height() > 0.0 {
        let mut pane = ui.new_child(UiBuilder::new().id_salt("path_filter").max_rect(path_rect));
        pane.set_clip_rect(path_rect.intersect(ui.clip_rect()));
        filter_by_path(app, &mut pane, paths, applicable);
    }

    ui.allocate_rect(rect, egui::Sense::hover());
}

/// Resize the two panes with the shared pointer, keyboard and accessibility control.
fn splitter(app: &mut SnipeTextureApp, ui: &mut Ui, rect: Rect) -> Option<SplitLayout> {
    // Callers can set the public share directly without loading settings
    if !app.ui.shelf_panes_split.is_finite() {
        app.ui.shelf_panes_split = crate::state::default_shelf_panes_split();
    }

    // Leave room for a header and a complete row when both minima fit
    let spacing = ui.spacing();
    let minimum_points = PANE_MIN_HEIGHT_POINTS.max(2.0 * spacing.interact_size.y + spacing.item_spacing.y);
    let axis = Axis::Y;
    let size = SplitSize::Ratio(app.ui.shelf_panes_split);
    let mut layout = split_rect(rect, axis, size, SPLITTER_HEIGHT_POINTS, minimum_points)?;
    let available_points = layout.available();

    let visuals = ui.visuals();
    let line_stroke = visuals.widgets.noninteractive.bg_stroke;
    if available_points > 2.0 * minimum_points {
        let colors =
            ResizeHandleStyle { hovered: visuals.widgets.hovered.bg_fill, dragged: visuals.widgets.active.bg_fill, focused: visuals.selection.bg_fill };
        let delta = ResizeHandle::new(ui.scope_id().with("shelf_panes_splitter"), axis, layout.divider, tr("Resize Assets filter panes"), colors)
            .hit_margin(0.0)
            .value(layout.first_size(), minimum_points..=available_points - minimum_points)
            .show(ui);
        if delta != 0.0
            && let Some(SplitSize::Ratio(share)) = layout.resized(size, delta, minimum_points)
        {
            app.ui.shelf_panes_split = share;
            layout = split_rect(rect, axis, SplitSize::Ratio(share), SPLITTER_HEIGHT_POINTS, minimum_points)?;
        }
    }

    ui.painter().hline(layout.divider.x_range(), layout.divider.center().y, line_stroke);
    Some(layout)
}

/// "All libraries", then each library's folders as a tree; a click shows that folder
fn filter_by_path(app: &mut SnipeTextureApp, ui: &mut Ui, paths: &[Vec<String>], applicable: &[Vec<String>]) {
    let size = ui.spacing().interact_size.y;
    header(ui, tr("Filter by path"), |ui| {
        let hiding = app.ui.shelf_panes.hide_non_applicable;
        if icon_button(ui, ic::EYE_SLASH, tr("Hide non-applicable folders"), hiding, size).clicked() {
            app.ui.shelf_panes.hide_non_applicable = !hiding;
        }
    });

    let hiding = app.ui.shelf_panes.hide_non_applicable;
    let shown_paths = if hiding { applicable } else { paths };
    let mut picked = None;

    // Use the real pane height so the last row can scroll clear of the clip edge
    egui::ScrollArea::vertical().id_salt("shelf_path_tree").min_scrolled_height(0.0).auto_shrink([false, true]).show(ui, |ui| {
        if ui.selectable_label(app.ui.shelf_path.is_empty(), tr("All libraries")).clicked() {
            picked = Some(Vec::new());
        }
        folders(ui, shown_paths, &[], &app.ui.shelf_path, &mut picked);

        // Font libraries contain no matching assets while they are unavailable
        if !hiding {
            for library in FONT_LIBRARIES {
                ui.add_enabled(false, egui::Button::selectable(false, tr(library))).on_disabled_hover_text(tr(NOT_AVAILABLE));
            }
        }
    });

    if let Some(path) = picked {
        app.ui.shelf_path = path;
    }
}

/// The folders below `prefix`: one with folders inside opens and closes, a click on a name picks it
fn folders(ui: &mut Ui, paths: &[Vec<String>], prefix: &[String], current: &[String], picked: &mut Option<Vec<String>>) {
    for child in crate::shelf_folders::children(paths, prefix) {
        let path: Vec<String> = prefix.iter().cloned().chain([child.clone()]).collect();
        let name = crate::shelf_folders::name(prefix.len(), &child);
        let selected = current == path.as_slice();
        let has_children = paths.iter().any(|candidate| candidate.len() > path.len() && candidate.starts_with(&path));

        if !has_children {
            ui.indent(("shelf_path_leaf", &path), |ui| {
                if ui.selectable_label(selected, name).clicked() {
                    *picked = Some(path.clone());
                }
            });
            continue;
        }

        let id = ui.make_persistent_id(("shelf_path", &path));
        let open_by_default = current.starts_with(&path);
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, open_by_default)
            .show_header(ui, |ui| {
                if ui.selectable_label(selected, name).clicked() {
                    *picked = Some(path.clone());
                }
            })
            .body(|ui| folders(ui, paths, &path, current, picked));
    }
}

/// A pane's caption with a button at its right
fn header(ui: &mut Ui, title: &str, button: impl FnOnce(&mut Ui)) {
    let tokens = Tokens::get(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(RichText::new(title.to_uppercase()).size(HEADER_FONT_SIZE_POINTS).color(tokens.text_dim));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), button);
    });
}

/// Saved searches' first rows: "All", then Favorites, then the searches that aren't available
const ALL_ROW: usize = 0;
const FAVORITES_ROW: usize = 1;
const FIXED_SEARCH_ROWS: usize = 2;

/// "All", Favorites, then the saved queries; the header's button saves the current one, a right-click deletes one
fn saved_searches(app: &mut SnipeTextureApp, ui: &mut Ui) {
    let size = ui.spacing().interact_size.y;
    header(ui, tr("Saved searches"), |ui| {
        if icon_button(ui, ic::FLOPPY_DISK, tr("Save the current search"), false, size).clicked() {
            let query = current_query(app);
            if !app.ui.shelf_saved_searches.contains(&query) {
                app.ui.shelf_saved_searches.push(query);
            }
        }
    });

    let favorites_only = app.ui.shelf_favorites_only;
    let all_selected = !favorites_only && app.ui.shelf_filter.is_empty() && app.ui.shelf_path.is_empty() && app.ui.shelf_tab == crate::shelf_tabs::NO_TYPE;
    let first_saved_row = FIXED_SEARCH_ROWS + UNAVAILABLE_SEARCHES.len();
    let row_height = ui.spacing().interact_size.y;
    let total_rows = first_saved_row + app.ui.shelf_saved_searches.len();
    let mut deleted_index = None;

    // The fixed entries and saved searches share one scroll area
    egui::ScrollArea::vertical().id_salt("shelf_saved_searches").min_scrolled_height(0.0).auto_shrink([false, true]).show_rows(
        ui,
        row_height,
        total_rows,
        |ui, visible_rows| {
            for row in visible_rows {
                if row == ALL_ROW {
                    if ui.selectable_label(all_selected, tr("All")).clicked() {
                        crate::shelf_toolbar::reset_query(app);
                    }
                    continue;
                }

                if row == FAVORITES_ROW {
                    if ui.selectable_label(favorites_only, tr(FAVORITES)).clicked() {
                        crate::shelf_toolbar::reset_query(app);
                        app.ui.shelf_favorites_only = true;
                    }
                    continue;
                }

                if let Some(name) = UNAVAILABLE_SEARCHES.get(row - FIXED_SEARCH_ROWS) {
                    ui.add_enabled(false, egui::Button::selectable(false, tr(name))).on_disabled_hover_text(tr(NOT_AVAILABLE));
                    continue;
                }

                let saved_index = row - first_saved_row;
                let Some(saved) = app.ui.shelf_saved_searches.get(saved_index) else { continue };

                let selected = saved.favorites_only == favorites_only
                    && saved.filter == app.ui.shelf_filter
                    && saved.tab == app.ui.shelf_tab
                    && saved.path == app.ui.shelf_path;
                let response = ui.selectable_label(selected, &saved.name);
                if response.clicked() {
                    (app.ui.shelf_filter, app.ui.shelf_tab, app.ui.shelf_path) = (saved.filter.clone(), saved.tab, saved.path.clone());
                    app.ui.shelf_favorites_only = saved.favorites_only;
                }

                response.context_menu(|ui| {
                    if ui.button(tr("Delete")).clicked() {
                        deleted_index = Some(saved_index);
                        ui.close();
                    }
                });
            }
        });
    for event in area.output.pair_size() {
        if let Some(SplitSize::Ratio(share)) = event.value() {
            app.ui.shelf_panes_share = *share;
        }
    }
}

/// The open panes: one alone, or both with a divider between them
fn column(app: &mut SnipeTextureApp, ui: &mut Ui, query: &mut ShelfQuery, folders: &[Vec<String>]) {
    let (saved, path) = (app.ui.shelf_panes.saved_searches, app.ui.shelf_panes.filter_by_path);
    if !(saved && path) {
        if saved {
            saved_searches(app, ui, query);
        } else {
            filter_by_path(app, ui, query, folders);
        }
        return;
    }

    let limits = |_: &Pane| SizeLimits::at_least(vec2(0.0, PANE_MIN_HEIGHT_POINTS));
    let rules = FrameRules::new(&limits);
    let size = SplitSize::Ratio(app.ui.shelf_panes_split);
    let area = SplitArea::pair(tr("Assets filter panes"), Axis::Y, (Pane::Saved, Pane::Path), size, rules, 0)
        .divider_label(tr("Resize Assets filter panes"))
        .show(ui, |ui, body| {
            for (pane, rect) in body.group_frames::<Pane>() {
                Stack::new().fill().show_at(ui, rect, |ui, _| match pane {
                    Pane::Saved => saved_searches(app, ui, query),
                    Pane::Path => filter_by_path(app, ui, query, folders),
                });
            }
        });
    for event in area.output.pair_size() {
        if let Some(SplitSize::Ratio(share)) = event.value() {
            app.ui.shelf_panes_split = *share;
        }
    }
}

/// A row of the Filter by path list
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum PathKey {
    All,
    Folder(Vec<String>),
    Font(usize),
}

/// The folders below `prefix`, each with its depth, parents before their folders
fn tree(paths: &[Vec<String>], prefix: &[String], rows: &mut Vec<(Vec<String>, usize)>) {
    for child in crate::shelf_folders::children(paths, prefix) {
        let path: Vec<String> = prefix.iter().cloned().chain([child]).collect();
        rows.push((path.clone(), prefix.len()));
        tree(paths, &path, rows);
    }
}

/// "All libraries", then each library's folders as a tree; a pick shows that folder
fn filter_by_path(app: &mut SnipeTextureApp, ui: &mut Ui, query: &mut ShelfQuery, folders: &[Vec<String>]) {
    let hiding = app.ui.shelf_panes.hide_non_applicable;
    let mut toggle = false;
    let mut picked: Option<Vec<String>> = None;
    // PLAN: the rows are one indented list; the framework tree's open state is not kept per folder here.
    Section::fixed(tr("Filter by path"))
        .strength(HeaderStrength::Overline)
        .controls(|ui, _| {
            toggle = IconButton::new(IconId::new("eye_off")).label(tr("Hide non-applicable folders")).selected(hiding).show(ui).clicked();
        })
        .show(ui, |ui, _| {
            let mut folder_rows = Vec::new();
            tree(folders, &[], &mut folder_rows);
            let mut order = vec![PathKey::All];
            order.extend(folder_rows.iter().map(|(path, _)| PathKey::Folder(path.clone())));
            if !hiding {
                order.extend((0..FONT_LIBRARIES.len()).map(PathKey::Font));
            }
            let current = if query.path.is_empty() { PathKey::All } else { PathKey::Folder(query.path.clone()) };
            let selection = Selection::new(vec![current.clone()], Some(current.clone()), Some(current));
            let depth_of = |path: &Vec<String>| folder_rows.iter().find(|(shown, _)| shown == path).map_or(0, |(_, depth)| *depth);
            let out = List::new(tr("Library folders")).select(SelectMode::Single).allow_empty(true).selection(Bind::given(selection)).show_items(
                ui,
                &keyed(&order, PathKey::clone),
                &mut |key, item| {
                    let row = match key {
                        PathKey::All => ListRow::new(tr("All libraries")),
                        PathKey::Folder(path) => {
                            let depth = depth_of(path);
                            ListRow::new(crate::shelf_folders::name(depth, &path[path.len() - 1]).to_owned()).depth(depth)
                        }
                        PathKey::Font(index) => ListRow::new(tr(FONT_LIBRARIES[*index])).enabled(false).description(tr(NOT_AVAILABLE)),
                    };
                    row.cells(item.cells()).state(item.row.clone())
                },
            );
            // A click on another row changes the selection; a click on the selected one picks it again
            for event in out.events {
                let key = match event {
                    CollectionEvent::Selection { change: SelectionChange::Set(keys), .. } => keys.last().cloned(),
                    CollectionEvent::Picked { key, .. } | CollectionEvent::Activate(key) => Some(key),
                    _ => None,
                };
                if let Some(key) = key {
                    match key {
                        PathKey::All => picked = Some(Vec::new()),
                        PathKey::Folder(path) => picked = Some(path),
                        PathKey::Font(_) => {}
                    }
                }
            }
        });

    if toggle {
        app.ui.shelf_panes.hide_non_applicable = !hiding;
    }
    if let Some(path) = picked {
        query.path = path;
    }
}

/// A row of the Saved searches list
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum SearchKey {
    All,
    Favorites,
    Unavailable(usize),
    Saved(usize),
}

/// "All", Favorites, the searches that aren't available, then the saved queries; the header's button saves the current one, a context menu deletes one
fn saved_searches(app: &mut SnipeTextureApp, ui: &mut Ui, query: &mut ShelfQuery) {
    let mut save = false;
    let mut picked: Option<SearchKey> = None;
    let mut deleted: Option<usize> = None;
    let names: Vec<String> = app.ui.shelf_saved_searches.iter().map(|saved| saved.name.clone()).collect();
    let current = {
        let saved = &app.ui.shelf_saved_searches;
        let every = !query.favorites_only && query.filter.is_empty() && query.path.is_empty() && query.tab == crate::shelf_tabs::NO_TYPE;
        if every {
            Some(SearchKey::All)
        } else if let Some(index) = saved.iter().position(|saved| matches_query(saved, query)) {
            Some(SearchKey::Saved(index))
        } else if query.favorites_only {
            Some(SearchKey::Favorites)
        } else {
            None
        }
    };

    Section::fixed(tr("Saved searches"))
        .strength(HeaderStrength::Overline)
        .controls(|ui, _| {
            save = IconButton::new(IconId::new("save")).label(tr("Save the current search")).show(ui).clicked();
        })
        .show(ui, |ui, _| {
            let mut order = vec![SearchKey::All, SearchKey::Favorites];
            order.extend((0..UNAVAILABLE_SEARCHES.len()).map(SearchKey::Unavailable));
            order.extend((0..names.len()).map(SearchKey::Saved));
            let selection = Selection::new(current.into_iter().collect(), current, current);
            let out = List::new(tr("Saved searches")).select(SelectMode::Single).allow_empty(true).selection(Bind::given(selection)).show_items(
                ui,
                &keyed(&order, |key: &SearchKey| *key),
                &mut |key, item| {
                    let row = match key {
                        SearchKey::All => ListRow::new(tr("All")),
                        SearchKey::Favorites => ListRow::new(tr(FAVORITES)),
                        SearchKey::Unavailable(index) => ListRow::new(tr(UNAVAILABLE_SEARCHES[*index])).enabled(false).description(tr(NOT_AVAILABLE)),
                        SearchKey::Saved(index) => ListRow::new(names[*index].clone()),
                    };
                    row.cells(item.cells()).state(item.row.clone())
                },
            );
            // A click on another row changes the selection; a click on the selected one picks it again
            for event in out.events {
                match event {
                    CollectionEvent::Selection { change: SelectionChange::Set(keys), .. } => picked = keys.last().copied().or(picked),
                    CollectionEvent::Picked { key, .. } | CollectionEvent::Activate(key) => picked = Some(key),
                    _ => {}
                }
            }
            if let Some(SearchKey::Saved(index)) = out.menu.map(|request| request.key) {
                let shown = Menu::context(tr("Saved search"), &out.response).show(ui, |ui, _| MenuItem::new(tr("Delete")).show(ui).ran);
                if shown.inner == Some(true) {
                    deleted = Some(index);
                }
            }
        });

    if save {
        let saved = current_query(query);
        if !app.ui.shelf_saved_searches.contains(&saved) {
            app.ui.shelf_saved_searches.push(saved);
        }
    }
    match picked {
        Some(SearchKey::All) => *query = ShelfQuery::default(),
        Some(SearchKey::Favorites) => *query = ShelfQuery { favorites_only: true, ..ShelfQuery::default() },
        Some(SearchKey::Saved(index)) => {
            if let Some(saved) = app.ui.shelf_saved_searches.get(index) {
                *query = ShelfQuery { filter: saved.filter.clone(), tab: saved.tab, path: saved.path.clone(), favorites_only: saved.favorites_only };
            }
        }
        Some(SearchKey::Unavailable(_)) | None => {}
    }
    if let Some(index) = deleted
        && index < app.ui.shelf_saved_searches.len()
    {
        app.ui.shelf_saved_searches.remove(index);
    }
}

/// Whether `saved` is the whole of `query`
fn matches_query(saved: &SavedSearch, query: &ShelfQuery) -> bool {
    saved.favorites_only == query.favorites_only && saved.filter == query.filter && saved.tab == query.tab && saved.path == query.path
}

/// The shelf's query, named after its search text, else its folder, else Favorites, else its tab
fn current_query(app: &SnipeTextureApp) -> SavedSearch {
    let filter = &app.ui.shelf_filter;
    let tab = app.ui.shelf_tab;
    let path = &app.ui.shelf_path;
    let favorites_only = app.ui.shelf_favorites_only;
    let name = if !filter.is_empty() {
        filter.as_str()
    } else if let Some(folder) = path.last() {
        crate::shelf_folders::name(path.len() - 1, folder)
    } else if favorites_only {
        tr(FAVORITES)
    } else {
        TABS.get(query.tab).map_or_else(|| tr("All"), |(_, _, label)| tr(label))
    };

    SavedSearch { name: name.to_owned(), filter: query.filter.clone(), tab: query.tab, path: query.path.clone(), favorites_only: query.favorites_only }
}
