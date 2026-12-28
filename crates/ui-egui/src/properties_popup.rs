//! The Properties panel's contents in a popup at the cursor: a right click in the 3D or 2D view opens it

use craft::behavior::overlay::MinWidth;
use craft::ui::canvas::{ContextRequest, ContextSource};
use craft::ui::contract::ShowContainer as _;
use craft::ui::contract::overlay::{Dismiss, Outside, OverlayFit, ViewportShare};
use craft::ui::contract::{Bind, LeastWidth, PastEnd};
use craft::ui::popover::Popover;
use craft::ui::runtime::env::Env;
use egui::{Pos2, Rect, Ui};

use crate::SnipeTextureApp;
use crate::property_sheet::SectionScope;
use crate::state::Mode;

/// Share of the view's height the popup fills before its contents scroll
const PROPERTIES_POPUP_MAX_HEIGHT_SHARE: f32 = 0.7;

/// The Properties popup over a view
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropertiesPopup {
    /// Whether the popup is shown
    pub open: bool,
    /// Where its top-left corner hangs: the point of the right click that opened it
    pub at: Pos2,
    /// The view it opened over, which it stays inside
    pub bounds: Rect,
}

/// The popup's area, whose rect egui remembers between frames
pub fn area_id() -> egui::Id {
    egui::Id::unique("properties_popup")
}

/// Opens the popup on a plain right click in a view; right drags and modified clicks keep their gestures
pub(crate) fn open_on_right_click(app: &mut SnipeTextureApp, ui: &Ui, response: &egui::Response, view: Rect, gesture_key_held: bool) {
    let free = app.ui.mode == Mode::Painting
        && !app.properties_popup.open
        && !app.session.stroke_active()
        && app.moving_on_model.is_none()
        && !gesture_key_held
        && !app.picking_focus_distance
        && app.generator_point_pick.is_none();
    let Some(request) = context.filter(|request| request.source == ContextSource::Pointer) else { return };
    // The binding decides which right click opens it: a rebound context chord arrives as a secondary press with its own modifiers
    let held = request.mods.to_egui(app.bindings.platform());
    if free && app.bindings.mouse(crate::keymap::Mouse::Context, held) {
        app.properties_popup = PropertiesPopup { open: true, at: request.at, bounds: view };
    }
}

/// Draws the open popup over its view and closes it when the app leaves Painting. A press outside closes it without
/// reaching the view, except while an eyedropper pick it started waits for its press on the model.
pub(crate) fn show(app: &mut TextureCraftApp, ui: &mut Ui) {
    if app.ui.mode != Mode::Painting {
        app.properties_popup.open = false;
    }

    let PropertiesPopup { open, at, bounds } = app.properties_popup;
    if !open {
        app.pick_press_held = false;
        return;
    }

    // The binding and the body both need the app: the open state goes through a local and is written back after
    let mut open = open;
    // The view may answer the pick earlier in the pass than this popup runs: the press that answered it is still the
    // pick's, so the popup keeps open through it, as production does
    if app.pick_press_held && !ui.input(|input| input.pointer.any_down() || input.pointer.any_pressed() || input.pointer.any_released()) {
        app.pick_press_held = false;
    }
}

/// Draws the open popup and closes it on a press outside it (but not an eyedropper pick's) or when the app leaves Painting
pub(crate) fn show(app: &mut SnipeTextureApp, ctx: &egui::Context) {
    let (any_down, pressed_at) = ctx.input(|input| (input.pointer.any_down(), input.pointer.press_origin().filter(|_| input.pointer.any_pressed())));

    match app.properties_popup {
        _ if app.ui.mode != Mode::Painting => app.properties_popup = None,
        Some(PropertiesPopup::Closing) if !any_down => app.properties_popup = None,
        Some(PropertiesPopup::Open { .. }) => {
            let shown = ctx.memory(|memory| memory.area_rect(area_id()));
            let in_picker = |at: egui::Pos2| crate::color_picker::open_window(ctx).is_some_and(|picker| picker.contains(at));
            let outside = pressed_at.is_some_and(|at| shown.is_some_and(|rect| !rect.contains(at)) && !in_picker(at));

            // A child picker or an eyedropper press can land outside the panel
            if outside && !egui::Popup::is_any_open(ctx) && app.picking_color.is_none() {
                app.properties_popup = Some(PropertiesPopup::Closing);
            }
        }
        _ => {}
    }

    let Some(PropertiesPopup::Open { at, bounds }) = app.properties_popup else { return };

    let tokens = Tokens::get(ctx);
    egui::Area::new(area_id()).order(egui::Order::Foreground).fixed_pos(at).constrain_to(bounds.shrink(PROPERTIES_POPUP_VIEW_MARGIN)).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).fill(tokens.panel).inner_margin(egui::Margin::ZERO).show(ui, |ui| {
            ui.set_width(PROPERTIES_POPUP_WIDTH);

            // The area's remembered size would otherwise cap the scroll height
            ui.set_max_height(bounds.height() * PROPERTIES_POPUP_MAX_HEIGHT_SHARE);

            // A floating bar would cover the sliders' right-aligned values
            ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();

            // The docked panel's jump tabs on the top edge stay put while the sections scroll under them
            let scope = SectionScope::Popup;
            if let Some(tabs) = crate::dock::properties_tabs(app) {
                crate::property_sheet::section_tabs(ui, scope, ui.style().visuals.menu_corner_radius.nw, &tabs);
            }
            crate::dock::pinned_brush_preview(app, ui);
            crate::property_sheet::in_scope(ui, scope, |ui| {
                // A popup that fits its rows keeps its size; one that scrolls goes on until its last section's top
                let area = egui::ScrollArea::vertical().id_salt("properties_popup_scroll");
                crate::dock::properties_scrolled(app, ui, area, crate::past_end::PastEnd::WhenScrolling);
            });
        });
    });
}
