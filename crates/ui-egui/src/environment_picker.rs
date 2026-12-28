//! Display Settings' Environment Map: a slot that names the environment, takes an image dropped from the Assets panel, and opens a searchable grid of environment thumbnails

use egui::{Sense, Stroke, Ui};
use egui_phosphor::regular as ic;
use snipetexture_engine::core::project::{DisplaySettings, ENV_RESOURCE_PREFIX};
use snipetexture_render::ibl::ENVIRONMENTS;

use crate::SnipeTextureApp;
use crate::i18n::tr;
use crate::shelf::{Asset, ShelfDrag};
use crate::shelf_drop::{AssetZone, slot_takes};
use crate::shelf_preview::ShelfPreview;
use crate::thumbs::{AppThumbKey, Thumbs};

/// What the picker's query starts with (and returns to)
const ENVIRONMENT_QUERY: &str = "environment ";

/// Size of the picker's popup
const PICKER_WIDTH: f32 = 290.0;
const PICKER_HEIGHT: f32 = 270.0;

/// Outline of the environment in use
const CURRENT_OUTLINE_WIDTH: f32 = 1.5;
const TILE_ROUNDING: f32 = 3.0;

/// The label, the slot and the picker; true when Import HDR was picked
pub(crate) fn show(app: &mut SnipeTextureApp, ui: &mut Ui, display: &mut DisplaySettings) -> bool {
    let tokens = Tokens::get(ui.ctx());
    let shown = display.environment_resource().unwrap_or(&display.environment).to_owned();
    let mut import_hdr = false;
    ui.horizontal(|ui| {
        ui.label(tr("Environment Map"));
        let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
        let (rect, slot) = ui.allocate_exact_size(size, Sense::click());
        slot.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &shown));
        let fill = if slot.hovered() { tokens.row_hover } else { tokens.field };
        ui.painter().rect(rect, TILE_ROUNDING, fill, Stroke::new(1.0, tokens.field_border), egui::StrokeKind::Inside);
        let galley = crate::widgets::elided(ui.painter(), shown.clone(), 13.0, tokens.text, rect.width() - 12.0);
        ui.painter().galley(egui::pos2(rect.left() + 6.0, rect.center().y - galley.size().y * 0.5), galley, tokens.text);
        let slot = slot.on_hover_text(&shown);

        // An image dragged from the Assets panel becomes the environment
        if let Some(name) = crate::dock::image_drop(ui, &slot)
            && app.session.images.contains_key(&name)
        {
            display.environment = format!("{ENV_RESOURCE_PREFIX}{name}");
        }

        let popup_id = ui.make_persistent_id("environment_picker");
        if slot.clicked() {
            if !egui::Popup::is_id_open(ui.ctx(), popup_id) {
                query_field::reset(ui.ctx(), popup_id.with("query"));
            }
            egui::Popup::toggle_id(ui.ctx(), popup_id);
        }
        egui::Popup::from_response(&slot)
            .id(popup_id)
            .open_memory(None)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .align(egui::RectAlign::BOTTOM_START)
            .width(PICKER_WIDTH)
            .show(|ui| {
                ui.set_width(PICKER_WIDTH);
                import_hdr = grid(app, ui, display, popup_id);
            });
    });
    import_hdr
}

/// The query field and the environments matching it as thumbnails; Import HDR under them
fn grid(app: &mut SnipeTextureApp, ui: &mut Ui, display: &mut DisplaySettings, popup_id: egui::Id) -> bool {
    let tokens = Tokens::get(ui.ctx());
    let words = query_field::words(&query_field::show(ui, popup_id.with("query"), ENVIRONMENT_QUERY), ENVIRONMENT_QUERY);
    let mut hdrs: Vec<String> = app.session.images.iter().filter(|(_, image)| !image.srgb).map(|(name, _)| name.clone()).collect();
    hdrs.sort();
    for name in hdrs {
        if let Some(image) = app.session.images.get(name) {
            rows.push(PictureRow {
                key: format!("{ENV_RESOURCE_PREFIX}{name}"),
                label: name.clone(),
                picture: AppThumbKey::shelf(ShelfPreview::Image(name.clone(), image.clone())),
            });
        }
    }
    let source = PictureRows { thumbs: &app.thumbs, rows }.source();

    let shown = display.environment_resource().unwrap_or(&display.environment).to_owned();
    let held = display.environment.clone();
    let mut import_hdr = false;
    let mut picked = None;

    // The slot lights up only for an image the project still holds
    let loaded: std::collections::HashSet<String> = app.session.images.keys().cloned().collect();
    let takes = slot_takes(AssetZone::ImageSlot);
    let accepts = move |drag: &ShelfDrag| takes(drag) && matches!(&drag.asset, Asset::Texture(name) if loaded.contains(name));
    let slot = DropAction::<ShelfDrag>::new(accepts).show(ui, |ui, _| {
        let out = PresetPicker::new(tr("Environment Map"), Bind::given(Some(held.clone())), &source, Bind::kept())
            .field(PickerField::Name)
            .search(true)
            .placeholder(shown.clone())
            .tooltip(shown.clone())
            .tools(|ui| {
                let import = Button::new(tr("Import HDR...")).tooltip(tr("Use an equirectangular .hdr or .exr image as the environment")).show(ui);
                import_hdr |= import.clicked();
            })
            .show(ui);
        picked = out.picked;
    });

    // An image dragged from the Assets panel becomes the environment
    if let Some(drag) = slot.output.dropped
        && let Asset::Texture(name) = drag.asset
    {
        picked = Some(format!("{ENV_RESOURCE_PREFIX}{name}"));
    }
    if let Some(environment) = picked {
        display.environment = environment;
    }
    import_hdr
}
