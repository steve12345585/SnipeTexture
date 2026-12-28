//! The shelf's footer: the side pane toggles at the start; import, new panel, reset query and refresh at the end

use craft::behavior::cursor::IconId;
use craft::ui::contract::PopupKind;
use craft::ui::sections::{FooterAction, FooterBar};
use egui::Ui;
use egui_phosphor::regular as ic;

use crate::SnipeTextureApp;
use crate::i18n::tr;
use crate::shelf_query::ShelfQuery;

// PLAN: assumed `FooterOutput::responses: Vec<Response>` in action order and `PopupKind` exported from `craft::ui::contract`. The Refresh flag is kept in egui's memory under the footer ui's id because this function receives no `cx`.

/// The footer actions, in order: Saved searches and Filter by path sit at the start, the rest at the end
const REFRESH: usize = 5;

/// The toolbar
pub(crate) fn show(app: &mut SnipeTextureApp, ui: &mut Ui) {
    let size = ui.spacing().interact_size.y;
    let panel = ui.max_rect();
    ui.add_space(GAP_ABOVE);
    ui.horizontal(|ui| {
        crate::shelf_panes::toggles(app, ui, size);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_button(ui, ic::PLUS, tr("Import resources..."), false, size).clicked() {
                crate::menus::invoke(app, &ui.ctx().clone(), "resource.import");
            }
            if icon_button(ui, ic::FOLDER, tr("New Assets panel"), false, size).clicked() {
                app.ui.dock.focus(crate::docking::Panel::AssetsSecond);
            }
            if icon_button(ui, ic::X_CIRCLE, tr("Reset query"), false, size).clicked() {
                reset_query(app);
            }
            crate::shelf_updates::button(app, ui, size, panel);
        });
    });
}

/// Show every asset again: no search, no type picked, all libraries
pub(crate) fn reset_query(app: &mut SnipeTextureApp) {
    app.ui.shelf_filter.clear();
    app.ui.shelf_tab = crate::shelf_tabs::NO_TYPE;
    app.ui.shelf_path.clear();
    app.ui.shelf_favorites_only = false;
}
