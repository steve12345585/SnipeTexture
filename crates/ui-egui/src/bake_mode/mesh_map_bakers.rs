use std::ops::RangeInclusive;

use craft::behavior::{EditEvent, IconId, Mixed, Selection, SelectionChange, keyed};
use craft::theme::variant::Tone;
use craft::ui::buttons::{Button, IconButton, ToggleButton};
use craft::ui::choice::Checkbox;
use craft::ui::contract::overlay::Trigger;
use craft::ui::contract::{Bind, CollectionEvent, ColumnSpec, Entry, Props as _, SelectMode, Show as _, ShowCollection as _, ShowContainer as _, ToggleColumn};
use craft::ui::layout_components::Row;
use craft::ui::list::{CellStatus, List, ListRow, RowEvent, ThumbSize, ToggleCell, ToggleState, TrailingFace, TrailingPart};
use craft::ui::menu::Menu;
use craft::ui::popover::Popover;
use craft::ui::primitives::{ContentPainterCx, IconSpec};
use craft::ui::text::TextField;
use egui::{Rect, Stroke, Ui};
use serde_json::{Value, json};
use snipetexture_engine::ViewMode;
use snipetexture_engine::core::{BakeChange, BakeSettings, BakeSyncGroup, BakedMap};

use super::bake_map_checks::BakeMapChecks;
use super::set_picker;
use super::set_picker_purpose::SetPickerPurpose;
use crate::SnipeTextureApp;
use crate::docking::Panel;
use crate::i18n::{bake_change_reason, baked_map_label, tr, trf};

/// The map rows' one toggle column: whether the map is included in the bake.
const INCLUDE: craft::behavior::ColumnKey = craft::behavior::ColumnKey::new("include");

/// The trailing parts of a map row.
const SYNC: TrailingPart = TrailingPart::new(0);
const AUTO: TrailingPart = TrailingPart::new(1);
const BAKE: TrailingPart = TrailingPart::new(2);
const SHOW: TrailingPart = TrailingPart::new(3);

/// The trailing part of a preset row.
const DELETE: TrailingPart = TrailingPart::new(0);

/// The Common Settings button (with the sync icon when there are several texture sets), Check All with the list menu, and one row per map (checkbox enables, click selects, a hover icon toggles Auto-rebake)
pub(super) fn show(app: &mut SnipeTextureApp, ui: &mut Ui, settings: &mut BakeSettings) {
    let several_sets = app.session.doc.project.texture_sets.len() > 1;
    ui.add_space(HEADER_AIR);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = HEADER_GAP;
        if header_button(ui, icon::GEAR, tr("Common Settings")).clicked() {
            app.ui.dock.focus(Panel::CommonSettings);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if several_sets {
                let shares = settings.sync.shares(BakeSyncGroup::Common);
                let look = if shares { GlyphLook::Lit } else { GlyphLook::Plain };
                let (slot, _) = ui.allocate_exact_size(vec2(ROW_BUTTON_SIZE, ROW_BUTTON_SIZE), Sense::hover());
                let glyph = if shares { icon::LINK } else { icon::LINK_BREAK };
                let sync = glyph_button(ui, slot, glyph, tr("Synchronize Common Settings"), look);
                if sync.clicked() {
                    SetPicker::open(app, &sync, SetPickerPurpose::Sync(BakeSyncGroup::Common));
                }
            }
            presets_menu(app, ui, settings);
        });
    });

    SetPicker::show(app, &ui.ctx().clone());

    ui.add_space(RULE_AIR);
    check_all_row(app, ui, settings);
    ui.add_space(RULE_AIR);
    let rule = ui.available_rect_before_wrap();
    ui.painter().hline(rule.x_range(), rule.top(), Stroke::new(1.0, Tokens::get(ui.ctx()).separator));
    ui.add_space(RULE_AIR);

    let selected = super::selected_map(app.ui.selected_baked_map, settings);
    let check_drag_id = ui.scope_id().with("check_drag");
    let drag_from_id = ui.scope_id().with("check_drag_from");
    let mut check_drag: Option<bool> = ui.data(|data| data.get_temp(check_drag_id));
    let drag_from: Option<Pos2> = ui.data(|data| data.get_temp(drag_from_id));
    let texture_set = app.session.ts();
    let out_of_date = app.session.out_of_date_maps(texture_set);

    for map in BakedMap::ALL {
        let changes = out_of_date.get(&map).map_or(&[][..], Vec::as_slice);
        match ui.push_id(map, |ui| row(app, ui, (map, changes), settings, map == selected, &mut check_drag, drag_from)).inner {
            Some(RowClick::Row) => {
                app.ui.selected_baked_map = Some(map);
                app.ui.dock.focus(Panel::MeshMapSettings);
            }
            Some(RowClick::AutoRebake) => {
                let selection = if auto_rebake_map(app, texture_set) == Some(map) { Value::Null } else { json!(map.id()) };
                app.run("bake.autoRebake", json!({ "ts": texture_set, "map": selection }));
            }
            None => {}
        }
    }

    // Keep the drag state until the release click has been handled
    let is_held = ui.input(|input| input.pointer.primary_down());
    let pointer = ui.input(|input| input.pointer.latest_pos());
    ui.data_mut(|data| {
        if let (Some(value), true) = (check_drag, is_held) {
            data.insert_temp(check_drag_id, value);

            // Break the drag line when the pointer leaves the window
            if let Some(pointer) = pointer {
                data.insert_temp(drag_from_id, pointer);
            } else {
                data.remove_temp::<Pos2>(drag_from_id);
            }
        } else {
            data.remove_temp::<bool>(check_drag_id);
            data.remove_temp::<Pos2>(drag_from_id);
        }
    });
}

/// The Presets menu: save the active set's settings under a name, load or delete a saved one, copy to all sets
fn presets_menu(app: &mut SnipeTextureApp, ui: &mut Ui, settings: &BakeSettings) {
    let (slot, _) = ui.allocate_exact_size(vec2(ROW_BUTTON_SIZE, ROW_BUTTON_SIZE), Sense::hover());
    let button = glyph_button(ui, slot, icon::SLIDERS_HORIZONTAL, tr("Presets"), GlyphLook::Plain);
    egui::Popup::menu(&button).align(egui::RectAlign::BOTTOM_END).align_alternatives(&[egui::RectAlign::BOTTOM_START]).show(|ui| {
        ui.set_min_width(PRESETS_MENU_MIN_WIDTH);
        ui.horizontal(|ui| {
            let name_edit = egui::TextEdit::singleline(&mut app.ui.bake_preset_name).hint_text(tr("Preset name")).desired_width(PRESET_NAME_FIELD_WIDTH);
            let enter = ui.add(name_edit).lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let can_save = !app.ui.bake_preset_name.trim().is_empty();
            if (ui.add_enabled(can_save, egui::Button::new(tr("Save Preset"))).clicked() || (enter && can_save))
                && app.ui.save_bake_preset(&app.ui.bake_preset_name.clone(), settings)
            {
                app.ui.bake_preset_name.clear();
            }
        });

        ui.separator();
        if app.ui.bake_presets.is_empty() {
            ui.weak(tr("No saved presets"));
        }

        let mut load = None;
        let mut delete = None;
        for preset in &app.ui.bake_presets {
            ui.horizontal(|ui| {
                if ui.button(&preset.name).on_hover_text(tr("Load this preset into the active texture set")).clicked() {
                    load = Some(preset.settings.clone());
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = trf("Delete preset {name}", &[("name", &preset.name)]);
                    if crate::widgets::icon_button(ui, icon::TRASH, &label, false, ui.spacing().interact_size.y).clicked() {
                        delete = Some(preset.name.clone());
                    }
                });
            });
        }

        if let Some(preset) = load {
            app.run("bake.settings", crate::bake_presets::apply_params(json!(app.session.ts()), &preset));
            ui.close();
        }
        if let Some(name) = delete {
            app.ui.delete_bake_preset(&name);
        }

        ui.separator();
        if ui
            .button(tr("Apply to All Texture Sets"))
            .on_hover_text(tr("Copy the active texture set's bake settings to every texture set. Each keeps its Include in Bake choice."))
            .clicked()
        {
            app.run("bake.settings", crate::bake_presets::apply_params(json!("all"), settings));
            ui.close();
        }
    });
}

/// Check All (mixed while only some maps are checked; a click checks them all, or unchecks them when all are) with the ≡ menu at the right
fn check_all_row(app: &mut SnipeTextureApp, ui: &mut Ui, settings: &mut BakeSettings) {
    let tokens = Tokens::get(ui.ctx());
    let enabled_count = BakedMap::ALL.into_iter().filter(|map| settings.maps.is_enabled(*map)).count();
    let all_enabled = enabled_count == BakedMap::ALL.len();
    let state = match enabled_count {
        0 => Some(false),
        _ if all_enabled => Some(true),
        _ => None,
    };

    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::hover());
    let label = tr("Check All");
    let galley = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(NAME_SIZE), tokens.text);
    let check = Rect::from_center_size(pos2(rect.left() + ROW_INSET + CHECK_SIZE / 2.0, rect.center().y), vec2(CHECK_SIZE, CHECK_SIZE));
    let hit = Rect::from_min_max(pos2(rect.left(), rect.top()), pos2(check.right() + THUMBNAIL_AIR + galley.size().x, rect.bottom()));
    let response = ui.interact(hit, ui.scope_id().with("check_all"), Sense::click());
    response.widget_info(|| match state {
        Some(on) => egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, label),
        None => egui::WidgetInfo::labeled(egui::Role::CheckBox, true, label),
    });
    paint_check(ui.painter(), &tokens, check, state, response.hovered());
    ui.painter().galley(pos2(check.right() + THUMBNAIL_AIR, rect.center().y - galley.size().y / 2.0), galley, tokens.text);
    crate::property_sheet::paint_keyboard_focus(ui, &response, &tokens);
    if response.clicked() {
        for map in BakedMap::ALL {
            settings.maps.set_enabled(map, !all_enabled);
        }
    }

    let menu = Rect::from_center_size(pos2(rect.right() - ROW_BUTTON_SIZE / 2.0, rect.center().y), vec2(ROW_BUTTON_SIZE, ROW_BUTTON_SIZE));
    let mut menu_ui = ui.new_child(UiBuilder::new().max_rect(menu));
    list_menu(app, &mut menu_ui, settings);
}

/// The ≡ menu beside Check All: check states, and copying them or every setting to other texture sets
fn list_menu(app: &mut SnipeTextureApp, ui: &mut Ui, settings: &mut BakeSettings) {
    let button = glyph_button(ui, ui.max_rect(), icon::LIST, tr("Mesh Map Bakers Menu"), GlyphLook::Plain);
    egui::Popup::menu(&button).align(egui::RectAlign::BOTTOM_END).align_alternatives(&[egui::RectAlign::BOTTOM_START]).show(|ui| {
        if ui.button(tr("Check All Mesh Maps")).clicked() {
            BakedMap::ALL.into_iter().for_each(|map| settings.maps.set_enabled(map, true));
        }
        if ui.button(tr("Uncheck All Mesh Maps")).clicked() {
            BakedMap::ALL.into_iter().for_each(|map| settings.maps.set_enabled(map, false));
        }
        if ui.button(tr("Invert Checked Mesh Maps")).clicked() {
            BakedMap::ALL.into_iter().for_each(|map| settings.maps.set_enabled(map, !settings.maps.is_enabled(map)));
        }
        copy_items(app, ui, &button, "checked", None, [tr("Apply Checked to More Texture Sets..."), tr("Apply Checked to All Texture Sets")]);
        ui.separator();
        copy_items(app, ui, &button, "settings", None, [tr("Sync All Settings to More Texture Sets..."), tr("Sync All Settings to All Texture Sets")]);
    });
}

/// A copy's two menu items: "...more Texture Sets..." opens the set picker, "...all Texture Sets" copies to every set
fn copy_items(app: &mut SnipeTextureApp, ui: &mut Ui, opener: &egui::Response, what: &'static str, map: Option<BakedMap>, [more, all]: [&str; 2]) {
    // With one texture set there is nothing to copy to
    let several_sets = app.session.doc.project.texture_sets.len() > 1;
    if ui.add_enabled(several_sets, egui::Button::new(more)).clicked() {
        SetPicker::open(app, opener, SetPickerPurpose::Copy { what, map });
        ui.close();
    }
    if ui.add_enabled(several_sets, egui::Button::new(all)).clicked() {
        let from = app.session.ts();
        app.run("bake.copy", json!({ "what": what, "map": map.map(BakedMap::id), "from": from, "ts": "all" }));
        ui.close();
    }
}

/// One baker row: its hover icons end in the Auto-rebake toggle, which stays while on, and an out-of-date map's thumbnail carries a clock naming its `changes` (`check_drag`: the state a pressed check gives those the pointer then crosses; `drag_from`: where that drag's pointer was last frame); returns what was clicked, if not the check
fn row(
    app: &mut SnipeTextureApp,
    ui: &mut Ui,
    settings: &BakeSettings,
    checks: &mut BakeMapChecks,
    range: Option<&RangeInclusive<usize>>,
) -> Vec<bool> {
    let mut steps = Vec::new();
    let several_sets = app.session.doc.project.texture_sets.len() > 1;
    header(app, ui, settings, several_sets, range);
    let mut actions = Vec::new();
    check_all_row(ui, checks, several_sets, &mut steps, &mut actions);
    map_list(app, ui, settings, checks, several_sets, &mut steps, &mut actions);
    for action in actions {
        apply_action(app, &ui.ctx().clone(), checks, action, &mut steps, range);
    }
    steps
}

/// An icon of the framework's icon set.
fn glyph(name: &'static str) -> IconSpec<'static> {
    IconId::new(name).into()
}

/// The header row: Common Settings, the common sync toggle, the presets.
fn header(app: &mut SnipeTextureApp, ui: &mut Ui, settings: &BakeSettings, several_sets: bool, range: Option<&RangeInclusive<usize>>) {
    let shares = settings.sync.shares(BakeSyncGroup::Common);
    Row::new().show(ui, |ui, _| {
        if Button::new(tr("Common Settings")).icon(IconId::new("gear")).show(ui).clicks > 0 {
            app.ui.dock.focus(Panel::CommonSettings);
        }
        if several_sets {
            let sync = ToggleButton::new(tr("Synchronize Common Settings"), Bind::given(shares))
                .icon(IconId::new("link_break"))
                .on_icon(IconId::new("link"))
                .icon_only()
                .show(ui);
            if sync.clicks > 0 {
                set_picker::open(app, &ui.ctx().clone(), SetPickerPurpose::Sync(BakeSyncGroup::Common));
            }
        }
        let opener = IconButton::new(IconId::new("sliders_horizontal")).label(tr("Presets")).show(ui);
        if opener.clicks > 0 {
            app.ui.bake_presets_open = !app.ui.bake_presets_open;
        }
        presets(app, ui, settings, &opener, range);
    });
}

/// The presets popover: save the active set's settings under a name, load a saved one into the selected sets (the
/// Shift range, else the active set) or delete it, copy to all sets.
fn presets(app: &mut SnipeTextureApp, ui: &mut Ui, settings: &BakeSettings, opener: &egui::Response, range: Option<&RangeInclusive<usize>>) {
    let mut save = false;
    let mut load: Option<usize> = None;
    let mut delete: Option<usize> = None;
    let mut apply_all = false;
    let load_hint = if range.is_some() { tr("Load this preset into the selected texture sets") } else { tr("Load this preset into the active texture set") };
    let presets = &app.ui.bake_presets;
    let name = &mut app.ui.bake_preset_name;
    Popover::new(tr("Mesh Map Bakers Presets"), Bind::bound(&mut app.ui.bake_presets_open)).opened_by(opener).show(ui, |ui, _| {
        let can_save = !name.trim().is_empty();
        Row::new().show(ui, |ui, _| {
            let field = TextField::new(tr("Preset name"), Bind::bound(&mut *name)).placeholder(tr("Preset name")).submits().show(ui);
            let button = Button::new(tr("Save Preset")).enabled(can_save).show(ui);
            save = can_save && (button.clicks > 0 || field.submitted);
        });

        let indexes: Vec<usize> = (0..presets.len()).collect();
        let source = keyed(&indexes, |index| *index);
        // Inline rows between the name field and Apply to All: the popover's body scrolls them all
        // Only a primary click loads a preset, as in production
        let out = List::<usize>::new(tr("Saved presets"))
            .select(SelectMode::Single)
            .primary_picks(true)
            .empty(tr("No saved presets"))
            .natural_height(true)
            .show_items(ui, &source, &mut |index, _| {
                let preset = &presets[*index];
                ListRow::new(preset.name.clone()).tooltip(load_hint).trailing_part(
                    DELETE,
                    TrailingFace::Icon(glyph("trash")),
                    trf("Delete preset {name}", &[("name", &preset.name)]),
                )
            });
        for event in out.events {
            match event {
                CollectionEvent::Selection { change: SelectionChange::Set(keys), .. } => load = keys.last().copied().or(load),
                CollectionEvent::Picked { key, .. } | CollectionEvent::Activate(key) => load = Some(key),
                CollectionEvent::Item(key, RowEvent::Trailing { part, .. }) if part == DELETE => delete = Some(key),
                _ => {}
            }
        }

        apply_all = Button::new(tr("Apply to All Texture Sets"))
            .tooltip(tr("Copy the active texture set's bake settings to every texture set. Each keeps its Include in Bake choice."))
            .show(ui)
            .clicks
            > 0;
    });

    if save {
        let name = app.ui.bake_preset_name.clone();
        if app.ui.save_bake_preset(&name, settings) {
            app.ui.bake_preset_name.clear();
            app.ui.bake_presets_open = false;
        }
    }
    if let Some(preset) = delete.and_then(|index| app.ui.bake_presets.get(index)).map(|preset| preset.name.clone()) {
        app.ui.delete_bake_preset(&preset);
    }
    if let Some(preset) = load.and_then(|index| app.ui.bake_presets.get(index)).map(|preset| preset.settings.clone()) {
        // A range takes the preset as it is; each set keeps its inclusion and sync
        super::run_settings(app, range, None, crate::bake_presets::apply_params(json!(app.session.ts()), &preset));
        app.ui.bake_presets_open = false;
    }
    if apply_all {
        app.run("bake.copy", json!({ "what": "settings", "ts": "all" }));
        app.ui.bake_presets_open = false;
    }
}

/// Check All (mixed while only some maps are checked, or a map is checked in only some selected sets; a click checks
/// them all, or unchecks them when all are) with the ≡ menu beside it
fn check_all_row(ui: &mut Ui, checks: &mut BakeMapChecks, several_sets: bool, steps: &mut Vec<bool>, actions: &mut Vec<MapAction>) {
    let all = |on| BakedMap::ALL.into_iter().all(|map| checks.state(map) == Some(on));
    let shown = if all(true) {
        Mixed::Same(true)
    } else if all(false) {
        Mixed::Same(false)
    } else {
        Mixed::Mixed
    };
    Row::new().show(ui, |ui, _| {
        let check = Checkbox::new(Bind::given(shown)).label(tr("Check All")).show(ui);
        let events: Vec<EditEvent<bool>> = check.events.iter().cloned().collect();
        // PLAN: assumed `crate::edit_merge::merged` (ct.A1, controls-w9)
        for (all, merge) in crate::edit_merge::merged(ui.ctx(), &events) {
            checks.set_all(all);
            steps.push(merge);
        }

        let button = IconButton::new(IconId::new("list")).label(tr("Mesh Map Bakers Menu")).show(ui);
        let entries = list_entries(several_sets);
        actions.extend(Menu::new(tr("Mesh Map Bakers Menu")).opened_by(&button, Trigger::Press).pick(ui, &entries).picked);
    });
}

/// The ≡ menu's entries: check states, and copying them or every setting to other texture sets
fn list_entries(several_sets: bool) -> Vec<Entry<MapAction>> {
    let copy = |what, more, label: &str| Entry::new(MapAction::Copy { what, map: None, more }, label.to_owned()).enabled(several_sets);
    vec![
        Entry::new(MapAction::CheckAll, tr("Check All Mesh Maps")),
        Entry::new(MapAction::UncheckAll, tr("Uncheck All Mesh Maps")),
        Entry::new(MapAction::Invert, tr("Invert Checked Mesh Maps")),
        copy("checked", true, tr("Apply Checked to More Texture Sets...")),
        copy("checked", false, tr("Apply Checked to All Texture Sets")),
        Entry::separator(),
        copy("settings", true, tr("Sync All Settings to More Texture Sets...")),
        copy("settings", false, tr("Sync All Settings to All Texture Sets")),
    ]
}

/// A map row's context menu entries: copying its check or its settings to other texture sets, and syncing them
fn map_entries(map: BakedMap, several_sets: bool) -> Vec<Entry<MapAction>> {
    let name = tr(baked_map_label(map));
    let copy = |what, more, label: &str| Entry::new(MapAction::Copy { what, map: Some(map), more }, trf(label, &[("map", &name)])).enabled(several_sets);
    vec![
        copy("check", true, "Check {map} for More Texture Sets..."),
        copy("check", false, "Check {map} for All Texture Sets"),
        Entry::separator(),
        copy("settings", true, "Apply {map} Settings to More Texture Sets..."),
        copy("settings", false, "Apply {map} Settings to All Texture Sets"),
        Entry::separator(),
        Entry::new(MapAction::Sync(BakeSyncGroup::Map(map)), tr("Sync Settings...")).enabled(several_sets),
    ]
}

/// Runs what a picked menu entry does
fn apply_action(
    app: &mut SnipeTextureApp,
    ctx: &egui::Context,
    checks: &mut BakeMapChecks,
    action: MapAction,
    steps: &mut Vec<bool>,
    range: Option<&RangeInclusive<usize>>,
) {
    match action {
        MapAction::CheckAll => {
            checks.set_all(true);
            steps.push(false);
        }
        MapAction::UncheckAll => {
            checks.set_all(false);
            steps.push(false);
        }
        // Each selected set flips its own checks, so mixed checks stay mixed
        MapAction::Invert => {
            super::run_settings(app, range, None, json!({ "invertMaps": true }));
        }
        MapAction::Copy { what, map, more: true } => set_picker::open(app, ctx, SetPickerPurpose::Copy { what, map }),
        MapAction::Copy { what, map, more: false } => {
            let from = app.session.ts();
            app.run("bake.copy", json!({ "what": what, "map": map.map(BakedMap::id), "from": from, "ts": "all" }));
        }
        MapAction::Sync(group) => set_picker::open(app, ctx, SetPickerPurpose::Sync(group)),
    }
}

/// One row per map: the toggle includes it in the bake, a click selects it, the hover parts sync, auto-rebake, bake and show it
fn map_list(
    app: &mut SnipeTextureApp,
    ui: &mut Ui,
    settings: &BakeSettings,
    checks: &mut BakeMapChecks,
    several_sets: bool,
    steps: &mut Vec<bool>,
    actions: &mut Vec<MapAction>,
) {
    let texture_set = app.session.ts();
    let selected = super::selected_map(app.ui.selected_baked_map, settings);
    let out_of_date = app.session.out_of_date_maps(texture_set);
    let auto_rebake = auto_rebake_map(app, texture_set);
    let baking = app.bake_progress().is_some();
    let viewed = app.session.view;
    let maps = BakedMap::ALL;
    let columns = vec![ColumnSpec::toggle(INCLUDE, tr("Include"), ToggleColumn::sweepable())];

    let out = {
        let session = &app.session;
        let thumbnails = &app.bake_map_thumbnails;
        let shown = &*checks;
        // The include column flips from what the source says is on; a mixed check turns on
        let source = keyed(&maps[..], |map| *map).with_toggled(move |map, _| shown.state(*map) == Some(true));
        // One row per map, a short fixed list: it scrolls with the header and Check All above it
        List::<BakedMap>::new(tr("Mesh Map Bakers"))
            .columns(columns)
            .select(SelectMode::Single)
            .selection(Bind::given(Selection::single(selected)))
            .natural_height(true)
            .show_items(ui, &source, &mut |map, icx| {
                let map = *map;
                let name = tr(baked_map_label(map));
                let mut row = ListRow::new(name)
                    .cells(icx.cells())
                    .toggle(
                        ToggleCell::check(INCLUDE, shown.state(map).map_or(ToggleState::Mixed, ToggleState::of), trf("Include {map}", &[("map", &name)]))
                            .tooltip(tr("Include in Bake")),
                    )
                    .thumb(ThumbSize::Small, move |cx, rect| {
                        if !thumbnails.paint(cx, rect, session, texture_set, map) {
                            paint_unbaked(cx, rect);
                        }
                    });
                if let Some(changes) = out_of_date.get(&map).filter(|changes| !changes.is_empty()) {
                    let reasons = changes.iter().map(|change| tr(bake_change_reason(*change))).collect::<Vec<_>>().join("\n");
                    row = row.thumb_status(CellStatus::new(Tone::Warn, trf("Out of date: {map}", &[("map", &name)])).tip(reasons));
                }

                // Parts lay out in reading order, so the end edge's sync part comes last
                let shown = viewed == ViewMode::MeshMap(map);
                row = row
                    .trailing_part_revealed(SHOW, TrailingFace::toggle(glyph("eye"), shown), trf("Show {map} in the Viewport", &[("map", &name)]))
                    .trailing_part_revealed(BAKE, TrailingFace::Icon(glyph("lightning")), trf("Bake {map} Only", &[("map", &name)]))
                    .part_enabled(BAKE, !baking)
                    .trailing_part_revealed(
                        AUTO,
                        TrailingFace::toggle(glyph("arrows_clockwise"), auto_rebake == Some(map)),
                        trf("Auto-rebake {map}", &[("map", &name)]),
                    );
                if several_sets {
                    let shared = settings.sync.shares(BakeSyncGroup::Map(map));
                    row = row.trailing_part_revealed(
                        SYNC,
                        TrailingFace::toggle_icons(glyph("link_break"), glyph("link"), shared),
                        trf("Synchronize {map} Settings", &[("map", &name)]),
                    );
                }
                row
            })
    };

    let mut toggles = Vec::new();
    for event in out.events {
        match event {
            CollectionEvent::Toggle(edit) => toggles.push(edit),
            CollectionEvent::Selection { change: SelectionChange::Set(keys), .. } => {
                if let Some(map) = keys.last() {
                    select_map(app, *map);
                }
            }
            CollectionEvent::Picked { key, .. } => select_map(app, key),
            CollectionEvent::Item(map, RowEvent::Trailing { part, .. }) => {
                if part == SYNC {
                    set_picker::open(app, &ui.ctx().clone(), SetPickerPurpose::Sync(BakeSyncGroup::Map(map)));
                } else if part == AUTO {
                    let selection = if auto_rebake == Some(map) { Value::Null } else { json!(map.id()) };
                    app.run("bake.autoRebake", json!({ "ts": texture_set, "map": selection }));
                } else if part == BAKE {
                    app.start_bake_of(vec![texture_set], Some(map));
                } else if part == SHOW {
                    let mode = if viewed == ViewMode::MeshMap(map) { "material".to_owned() } else { format!("map:{}", map.id()) };
                    app.run("viewport.view", json!({ "mode": mode }));
                }
            }
            _ => {}
        }
    }
    // PLAN: assumed `crate::edit_merge::merged` (ct.A1, controls-w9)
    for (edit, merge) in crate::edit_merge::merged(ui.ctx(), &toggles) {
        checks.set(edit.key, edit.on);
        steps.push(merge);
    }

    if let Some(request) = out.menu {
        let entries = map_entries(request.key, several_sets);
        actions.extend(Menu::context(tr("Map actions"), &out.response).pick(ui, &entries).picked);
    }
}

/// Makes `map` the one Mesh Map Settings shows
fn select_map(app: &mut SnipeTextureApp, map: BakedMap) {
    app.ui.selected_baked_map = Some(map);
    app.ui.dock.focus(Panel::MeshMapSettings);
}

/// The map texture set `texture_set` rebakes on its own, if any
fn auto_rebake_map(app: &SnipeTextureApp, texture_set: usize) -> Option<BakedMap> {
    app.session.doc.project.texture_sets.get(texture_set).and_then(|set| set.auto_rebake)
}

/// A map not baked yet: an empty square crossed by a diagonal
fn paint_unbaked(cx: &ContentPainterCx<'_>, rect: Rect) {
    let stroke = Stroke::new(1.0, cx.ink());
    cx.painter.line_segment([rect.left_bottom(), rect.right_top()], stroke);
    cx.painter.rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
}
