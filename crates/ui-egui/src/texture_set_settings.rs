//! The Texture Set Settings panel: general properties, the set's channels and their mixing, and its mesh maps

use egui::{Align2, CornerRadius, FontId, Popup, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use egui_phosphor::regular as ic;
use serde_json::json;
use snipetexture_engine::core::{
    AoMixing, BakedMap, Channel, ChannelFormat, HeightToNormalMethod, MAX_RESOLUTION, MIN_RESOLUTION, NormalFormat, NormalMixing, TextureSet, UvPaddingMode,
};

use crate::SnipeTextureApp;
use crate::i18n::{baked_map_label, tr, trf};
use crate::picker_group::PickerGroup;
use crate::picker_tab::PickerTab;
use crate::resource_picker;
use crate::resource_picker_item::ResourcePickerItem;
use crate::shader_settings::INSTANCE_NAME;
use crate::shelf::{Asset, ShelfDrag};
use crate::shelf_drop::{AssetZone, slot_takes};

/// Height to normal strength's slider range
const HEIGHT_STRENGTH_RANGE: std::ops::RangeInclusive<f32> = 0.0..=10.0;

/// What a pass of the panel asks of the app, run once after the panel has shown: a body may run twice in a pass
enum Edit {
    /// An engine command with its arguments
    Run(&'static str, Value),
    /// Resize the set to a width and height, through the resize worker
    Resize(u32, u32),
    /// Open the Channels dialog on the set
    Channels,
    /// A menu command by id
    Invoke(&'static str),
}

pub(crate) fn show(app: &mut SnipeTextureApp, ui: &mut Ui) {
    crate::channel_manager::ChannelManager::show(app, &ui.ctx().clone());
    let set_index = app.session.ts();
    let Some(set) = app.session.doc.project.texture_sets.get(set_index).cloned() else { return };
    let list = crate::texture_set_list::ListState::load(ui.ctx(), (app.session.project_id, app.session.mesh_id));
    let tile = list.tile.filter(|(picked_set, udim)| *picked_set == set_index && set.uv_tiles.contains(udim)).map(|(_, udim)| udim);
    egui::ScrollArea::vertical().id_salt("tss").show(ui, |ui| {
        PropertySheet::show(ui, ("texture_set_settings", set_index), |sheet| {
            general(app, sheet, set_index, &set, tile);
            channels(app, sheet, set_index, &set);
            mesh_maps(app, sheet, set_index, &set);
        });
    });
}

/// Name, description, size (of the UV tile picked in the list, else of the set), UV tiles and shader
fn general(app: &mut SnipeTextureApp, sheet: &mut PropertySheet<'_>, ts: usize, set: &TextureSet, tile: Option<u32>) {
    sheet.section(tr("General Properties"), false);
    sheet.attribute(tr("Name"), &set.name);

    // A typing run is one gesture: its first event opens the undo step and the rest merge into it
    let description = Field::new(tr("Description"))
        .layout(FieldLayout::Above)
        .show(ui, |ui, _| {
            let typed = TextField::new(tr("Description"), Bind::given(set.description.clone())).edit_target(("tss_description", ts)).show(ui);
            typed.events.into_iter().collect::<Vec<EditEvent<String>>>()
        })
        .inner
        .unwrap_or_default();
    for (description, merge) in merged(ui.ctx(), &description) {
        edits.push(Edit::Run("textureSet.settings", json!({"ts": ts, "description": description, "merge": merge})));
    }

    if let Some(udim) = tile {
        let label = trf("Size of UV tile {udim}", &[("udim", &udim)]);
        if let Some(size) = select_row_in(ui, label, set.tile_resolution(udim), sizes, FieldLayout::Above) {
            edits.push(Edit::Run("textureSet.tile.resolution", json!({"ts": ts, "tile": udim, "resolution": size})));
        }
    } else {
        edits.extend(size_pair(ui, ts, set, sizes));
    }

    let tiled = !set.uv_tiles.is_empty();
    if let Some(enabled) = Checkbox::new(Bind::given(tiled)).label(tr("UV tiles (UDIM)")).show(ui).value().copied() {
        edits.push(Edit::Run("textureSet.uvTiles", json!({"ts": ts, "enabled": enabled})));
    }

    // The project has one shader: the list holds it
    let shaders = [Entry::new(0_u8, tr(INSTANCE_NAME))];
    let _ = select_row(ui, tr("Shader Instance"), 0, &shaders);
    edits
}

/// Add or remove channels, a row per channel (name, format and its list, ×), then how they mix
fn channels(app: &mut SnipeTextureApp, sheet: &mut PropertySheet<'_>, ts: usize, set: &TextureSet) {
    sheet.section(tr("Channels"), false);
    let manage = sheet.button(ic::LIST_PLUS, tr("Add or remove channels"));
    if manage.clicked() {
        crate::channel_manager::ChannelManager::open(app, &manage, ts);
    }
    edits.extend(channel_list(ui, ts, set));

    let mixing = NormalMixing::ALL.map(|mixing| Entry::new(mixing, tr(if mixing == NormalMixing::Combine { "Combine" } else { "Replace" })));
    if let Some(picked) = select_row(ui, tr("Normal mixing"), set.normal_mixing, &mixing) {
        edits.push(Edit::Run("textureSet.settings", json!({"ts": ts, "normalMixing": picked.id()})));
    }
    let methods =
        HeightToNormalMethod::ALL.map(|method| Entry::new(method, tr(if method == HeightToNormalMethod::Sharp { "Sharp" } else { "Smooth (Sobel)" })));
    if let Some(picked) = select_row(ui, tr("Height to normal method"), set.height_to_normal, &methods) {
        edits.push(Edit::Run("textureSet.settings", json!({"ts": ts, "heightToNormal": picked.id()})));
    }

    // A drag is one gesture: its first change opens the undo step and the rest merge into it
    let range = f64::from(*HEIGHT_STRENGTH_RANGE.start())..=f64::from(*HEIGHT_STRENGTH_RANGE.end());
    let strength = Field::new(tr("Height to normal strength"))
        .show(ui, |ui, _| {
            let dragged = SliderField::new(tr("Height to normal strength"), Bind::given(f64::from(set.height_strength)), range.clone())
                .layout(SliderFieldLayout::Inline)
                .field_decimals(FieldDecimals::Fixed(2))
                .edit_target(("tss_height_strength", ts))
                .show(ui);
            dragged.edit.events.into_iter().collect::<Vec<EditEvent<f64>>>()
        })
        .inner
        .unwrap_or_default();
    for (strength, merge) in merged(ui.ctx(), &strength) {
        edits.push(Edit::Run("textureSet.settings", json!({"ts": ts, "heightStrength": strength as f32, "merge": merge})));
    }

    // Occlusion mixes a baked or set ambient occlusion map in: disabled until the set has one
    let has_occlusion = has_map(app, ts, BakedMap::AmbientOcclusion);
    let occlusion = AoMixing::ALL.map(|mixing| Entry::new(mixing, tr(if mixing == AoMixing::Multiply { "Multiply" } else { "None" })));
    let label = tr("Ambient occlusion mixing");
    let picked = Field::new(label)
        .show(ui, |ui, _| {
            let select = Select::new(label, Bind::given(set.ao_mixing), &occlusion);
            let select = if has_occlusion {
                select
            } else {
                let reason = tr("Needs an Ambient occlusion mesh map");
                select.enabled(false).tooltip(TooltipSpec::new(reason).disabled_text(reason))
            };
            select.show(ui).value().copied()
        })
        .inner
        .flatten();
    if let Some(picked) = picked {
        edits.push(Edit::Run("textureSet.settings", json!({"ts": ts, "aoMixing": picked.id()})));
    }

    let paddings =
        UvPaddingMode::ALL.map(|mode| Entry::new(mode, tr(if mode == UvPaddingMode::Space3d { "Across Seams (3D)" } else { "From Island Edges (2D)" })));
    if let Some(picked) = select_row(ui, tr("UV padding"), set.uv_padding, &paddings) {
        edits.push(Edit::Run("textureSet.settings", json!({"ts": ts, "uvPadding": picked.id()})));
    }

    // For the whole project, shown here beside the other normal settings
    let formats = [Entry::new(NormalFormat::OpenGl, "OpenGL"), Entry::new(NormalFormat::DirectX, "DirectX")];
    if let Some(picked) = select_row(ui, tr("Normal map format"), app.session.doc.project.normal_format, &formats) {
        let id = if picked == NormalFormat::DirectX { "directX" } else { "openGl" };
        edits.push(Edit::Run("textureSet.settings", json!({"ts": ts, "normalFormat": id})));
    }
    edits
}

/// The set's channels, a non-selectable row each (name, format, the gear whose menu lists the formats, and remove, which
/// Base color lacks); returns the format picks and removals as edits
fn channel_list(ui: &mut Ui, ts: usize, set: &TextureSet) -> Vec<Edit> {
    let rows: Vec<(usize, Channel, ChannelFormat)> = set.formats().into_iter().enumerate().map(|(at, (channel, format))| (at, channel, format)).collect();
    let gears: RefCell<Vec<(Channel, ChannelFormat, egui::Response)>> = RefCell::new(Vec::new());
    let removed: RefCell<Vec<Channel>> = RefCell::new(Vec::new());
    let source = keyed(&rows[..], |row: &(usize, Channel, ChannelFormat)| row.0);
    // The row's trailing closures outlive this item call: each owns its copies and a borrow of the collectors
    let (gear_sink, removal_sink) = (&gears, &removed);
    // Every channel row shows in the panel's own scroll
    List::new(tr("Channel formats")).select(SelectMode::None).natural_height(true).show_items(ui, &source, &mut |key: &usize, _| {
        let (_, channel, format) = rows[*key];
        let name = tr(channel.label());
        let gear = IconButton::new(IconId::new("settings")).label(trf("{channel} format", &[("channel", &name)]));
        let mut row = ListRow::new(name).strong(true).layer(true).detail(format.label()).trailing_field(gear, move |out| {
            gear_sink.borrow_mut().push((channel, format, out.response.clone()));
        });
        let remove = IconButton::new(IconId::new("close")).label(trf("Remove {channel}", &[("channel", &name)]));
        if channel == Channel::BaseColor {
            // Base color cannot be removed: its row keeps the remove button's room, so its format lines up with the others'
            row = row.trailing_space(remove);
        } else {
            row = row.trailing_field(remove, move |out| {
                if out.clicks > 0 {
                    removal_sink.borrow_mut().push(channel);
                }
            });
        }
        row
    });

    let mut edits = Vec::new();
    for (channel, format, gear) in gears.into_inner() {
        let name = tr(channel.label());
        let entries: Vec<Entry<ChannelFormat>> =
            ChannelFormat::ALL.into_iter().map(|option| Entry::new(option, option.label()).checked(option == format)).collect();
        let picked = Menu::new(trf("{channel} formats", &[("channel", &name)]))
            .values()
            .opened_by(&gear, Trigger::Click)
            .pick(ui, &entries)
            .picked
            .filter(|picked| *picked != format);
        if let Some(picked) = picked {
            edits.push(Edit::Run("textureSet.channel.format", json!({"ts": ts, "channel": channel.id(), "format": picked.label()})));
        }
    }
    for channel in removed.into_inner() {
        edits.push(Edit::Run("textureSet.channel.remove", json!({"ts": ts, "channel": channel.id()})));
    }
    edits
}

/// The Bake Mesh Maps button (the bake mode's own icon), then a slot per map: a click lists the images, × clears it
fn mesh_maps(app: &mut SnipeTextureApp, sheet: &mut PropertySheet<'_>, ts: usize, set: &TextureSet) {
    sheet.section(tr("Mesh Maps"), false);
    if sheet.button(ic::ATOM, tr("Bake Mesh Maps")).clicked() {
        crate::menus::invoke(app, &sheet.ui.ctx().clone(), "ui.mode.bake");
    }
    let tabs = [PickerTab {
        icon: IconId::new("layout_grid"),
        name: tr("Resources"),
        groups: vec![PickerGroup {
            header: Some(tr("Textures")),
            items: ResourcePickerItem::textures(&app.session, MapSource::Import, |name| MapSource::Image(name.to_owned())),
        }],
    }];
    for (index, map) in BakedMap::ALL.into_iter().enumerate() {
        let present = has_map(app, ts, map);
        let label = tr(baked_map_label(map));
        let detail = if present { format!("{}_{}", set.name, map.id()) } else { trf("Select {map} map", &[("map", &label.to_lowercase())]) };
        let clear = trf("Clear {map}", &[("map", &label)]);
        let channel = mesh_map_color(map);
        let shown = DropAction::<ShelfDrag>::new(slot_takes(AssetZone::ImageSlot)).id_salt(("tss_mesh_map", map.id())).show(ui, |ui, _| {
            resource_picker::show(ui, label, Bind::given(present.then_some(MapSource::Baked)), &tabs, &app.thumbs, |picker| {
                let picker = picker.field(PickerField::Card).detail(detail.clone());
                if !present {
                    return picker;
                }
                let face = FacePaint::new(index as u64, move |cx, rect| paint_map_swatch(cx, rect, channel));
                picker.clear_part(clear.clone()).value_face(face)
            })
        });
        let set_image = |name: String| Edit::Run("textureSet.meshMap.set", json!({"ts": ts, "map": map.id(), "image": name}));
        if let Some(picker) = shown.inner.as_ref() {
            if picker.cleared {
                edits.push(Edit::Run("textureSet.meshMap.clear", json!({"ts": ts, "map": map.id()})));
            }
            match &picker.picked {
                Some(MapSource::Import) => edits.push(Edit::Invoke("resource.import")),
                Some(MapSource::Image(name)) => edits.push(set_image(name.clone())),
                Some(MapSource::Baked) | None => {}
            }
        }
        if let Some(ShelfDrag { asset: Asset::Texture(name), .. }) = shown.output.dropped {
            edits.push(set_image(name));
        }
    }
    edits
}

/// A baked map's face on its slot: a swatch of the map's data colour
fn paint_map_swatch(cx: &ContentPainterCx<'_>, rect: Rect, channel: DataChannel) {
    let radius = CornerRadius::same(cx.style_cx().tokens.tokens().shape.radius.sm.round().clamp(0.0, 255.0) as u8);
    cx.with_draw(|draw| draw.data_fill(&PaintShape::Rect(rect, radius), DataColor::from(draw.data_channel(channel))));
}

/// One labelled list of `entries`; returns the entry picked this pass
fn select_row<T: craft::behavior::Value + Copy>(ui: &mut Ui, label: impl Into<craft::ui::runtime::env::Label>, current: T, entries: &[Entry<T>]) -> Option<T> {
    select_row_in(ui, label, current, entries, FieldLayout::Beside)
}

/// [`select_row`] with its label placed by `layout`
fn select_row_in<T: craft::behavior::Value + Copy>(
    ui: &mut Ui,
    label: impl Into<craft::ui::runtime::env::Label>,
    current: T,
    entries: &[Entry<T>],
    layout: FieldLayout,
) -> Option<T> {
    let label = label.into();
    Field::new(label.clone())
        .layout(layout)
        .show(ui, |ui, _| Select::new(label.clone(), Bind::given(current), entries).show(ui).value().copied())
        .inner
        .flatten()
}

/// Whether the set has `map` baked or set
fn has_map(app: &TextureCraftApp, ts: usize, map: BakedMap) -> bool {
    app.session.doc.baked.get(&ts).is_some_and(|baked| baked.maps.contains_key(&map))
}

/// A baked map's mark as a theme data colour: the normal maps blue, the world-space maps green, Id red and the grey
/// maps luminance
pub(crate) fn mesh_map_color(map: BakedMap) -> DataChannel {
    match map {
        BakedMap::Normal | BakedMap::BentNormal => DataChannel::Blue,
        BakedMap::WorldNormal | BakedMap::Position => DataChannel::Green,
        BakedMap::Id => DataChannel::Red,
        BakedMap::AmbientOcclusion | BakedMap::Curvature | BakedMap::Thickness | BakedMap::Height | BakedMap::Opacity => DataChannel::Luma,
    }
}

/// Every size a set or tile can take
pub(crate) fn resolutions() -> Vec<u32> {
    std::iter::successors(Some(MIN_RESOLUTION), |size| size.checked_mul(2)).take_while(|size| *size <= MAX_RESOLUTION).collect()
}

#[cfg(test)]
mod tests {
    use egui::vec2;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    use super::*;

    fn harness(mesh: &str) -> Harness<'static, SnipeTextureApp> {
        let mesh_ref = format!("builtin:{mesh}");
        let geometry = snipetexture_engine::geom::primitives::builtin(mesh).unwrap();
        let session = snipetexture_engine::Session::new_project("Texture set settings", geometry, &mesh_ref, None, 128).unwrap();
        let mut harness = Harness::builder()
            // Tall enough that the list's rows and the settings' channels show without scrolling
            .with_size(vec2(1600.0, 2400.0))
            .with_context_setup(crate::framework::install_headless)
            .build_eframe(|context| SnipeTextureApp::new(context, session));
        harness.run_steps(4);
        let ctx = harness.ctx.clone();
        crate::menus::invoke(harness.state_mut(), &ctx, "ui.view.textureSetSettings");
        harness.run_steps(4);
        harness
    }

    /// Presses and lets go at `at` through the real pointer path, as a person's click lands on a control drawn over a row
    fn click_at(harness: &mut Harness<'static, SnipeTextureApp>, at: egui::Pos2) {
        let modifiers = egui::Modifiers::NONE;
        harness.event(egui::Event::PointerMoved(at));
        harness.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers });
        harness.run_steps(1);
        harness.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers });
        harness.run_steps(2);
    }

    fn click(harness: &mut Harness<'static, SnipeTextureApp>, role: egui::Role, label: &str) {
        let rect = harness.get_by_role_and_label(role, label).rect();

        // A row's middle is under its size list in a narrow panel: aim at its name
        let at = if role == egui::Role::TreeItem { egui::pos2(rect.left() + rect.width() * 0.25, rect.center().y) } else { rect.center() };
        click_at(harness, at);
    }

    /// Steps until the resize worker has handed its result back
    fn finish_resize(harness: &mut Harness<'static, SnipeTextureApp>) {
        for _ in 0..200 {
            harness.run_steps(1);
            if harness.state().resize.is_none() {
                break;
            }

            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        harness.run_steps(2);
    }

    #[test]
    fn typing_in_the_description_again_after_leaving_it_is_its_own_undo_step() {
        let mut harness = harness("material_ball");
        let description = |harness: &Harness<'static, SnipeTextureApp>| harness.state().session.doc.project.texture_sets[0].description.clone();
        let type_into_description = |harness: &mut Harness<'static, SnipeTextureApp>, text: &str| {
            click(harness, egui::Role::TextInput, "Description");
            for character in text.chars() {
                harness.event(egui::Event::Text(character.to_string()));
                harness.run_steps(1);
            }

            // Tab leaves the field, which ends its typing run
            harness.key_press(egui::Key::Tab);
            harness.run_steps(2);
        };

        type_into_description(&mut harness, "ab");
        let first = description(&harness);
        type_into_description(&mut harness, "c");
        assert!(description(&harness).len() > first.len(), "the second typing landed: {:?}", description(&harness));

        harness.state_mut().session.undo().unwrap();
        assert_eq!(description(&harness), first, "undo takes back the second typing alone");
    }

    #[test]
    fn a_uv_tile_picked_in_the_list_is_what_size_edits() {
        let mut harness = harness("udim_plane");
        let tiles = harness.state().session.doc.project.texture_sets[0].uv_tiles.clone();
        assert!(harness.query_by_role_and_label(egui::Role::ComboBox, &format!("Size of UV tile {}", tiles[1])).is_none());

        // A tile's row sits under its set's row in the list
        click(&mut harness, egui::Role::TreeItem, &format!("UV tile {}", tiles[1]));
        click(&mut harness, egui::Role::ComboBox, &format!("Size of UV tile {}", tiles[1]));
        click(&mut harness, egui::Role::ListBoxOption, "256");
        harness.run_steps(3);

        let set = &harness.state().session.doc.project.texture_sets[0];
        assert!(set.tile_resolution(tiles[1]) > set.tile_resolution(tiles[0]), "only the picked tile grew");
    }

    #[test]
    fn unlocked_size_sets_the_height_alone() {
        let mut harness = harness("material_ball");
        click(&mut harness, egui::Role::CheckBox, "Lock Size");
        let height =
            harness.get_all_by_role_and_label(egui::Role::ComboBox, "Size").max_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap().rect().center();
        click_at(&mut harness, height);
        click(&mut harness, egui::Role::ListBoxOption, "256");
        finish_resize(&mut harness);

        let set = &harness.state().session.doc.project.texture_sets[0];
        assert!(set.height() > set.resolution, "{}x{}", set.resolution, set.height());
    }

    #[test]
    fn a_channel_gear_lists_the_formats_and_stores_the_one_picked() {
        let mut harness = harness("material_ball");
        let format = |harness: &Harness<'static, SnipeTextureApp>| {
            let formats = harness.state().session.doc.project.texture_sets[0].formats();
            formats.into_iter().find(|(channel, _)| *channel == Channel::BaseColor).map(|(_, format)| format)
        };
        let before = format(&harness);

        click(&mut harness, egui::Role::Button, "Base color format");
        click(&mut harness, egui::Role::ListBoxOption, "RGB32F");
        harness.run_steps(3);

        assert!(format(&harness) != before, "{:?}", format(&harness));
    }

    #[test]
    fn the_channel_window_marks_unread_material_channels_but_not_user_channels() {
        let mut harness = harness("material_ball");
        click(&mut harness, egui::Role::Button, "Add or remove channels");

        // The dialog opens on the frame after the click and lays itself out before its checks are in the tree
        harness.run_steps(4);
        let marked = |label: &str| harness.get_by_role_and_label(egui::Role::CheckBox, label).accesskit_node().description().is_some();

        assert!(marked("Base weight"), "a channel the shader ignores is marked");
        assert!(!marked("User0"), "a user channel is not");
    }
}
