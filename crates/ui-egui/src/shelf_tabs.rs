//! The shelf's type row: one icon per type, none picked shows every type; a type without matches is greyed and the row folds into one menu button when narrow

use craft::behavior::cursor::IconId;
use craft::ui::choice::{Segmented, SegmentedLayout};
use craft::ui::contract::{Bind, Entry, Show as _};
use egui::Ui;

use crate::SnipeTextureApp;
use crate::i18n::{n_, tr};
use crate::project_form::NOT_AVAILABLE;
use crate::shelf::{TABS, Tab};

// PLAN: assumed `IconId::new(glyph)` names the phosphor glyphs `TABS` carries (the app's icon set registers them by glyph), and the module paths `craft::ui::choice` / `craft::ui::contract` as `automation/src/ui/agents/mod.rs` imports them.

/// The icon of the button the row folds into
const FILTER_ICON: &str = egui_phosphor::regular::FUNNEL_SIMPLE;
/// The icon of the Fonts entry
const FONTS_ICON: &str = egui_phosphor::regular::TEXT_AA;
/// The entry after the types, greyed until fonts are assets
const FONTS: &str = n_("Fonts");
/// The value of the Fonts entry: past every type and past [`NO_TYPE`], so no pick can write it
const FONTS_VALUE: usize = TABS.len() + 1;

/// `app.ui.shelf_tab` while no type is picked: every type shows
pub(crate) const NO_TYPE: usize = TABS.len();

/// The row, then `trailing` at its right end; `counts[i]` is how many assets of `TABS[i]` match the search
pub(crate) fn row(app: &mut SnipeTextureApp, ui: &mut Ui, counts: &[usize], trailing: impl FnOnce(&mut SnipeTextureApp, &mut Ui, f32)) {
    let size = ui.spacing().interact_size.y;

    // Reserve a slot for the thumbnail size control after the type buttons
    let row_width = (TABS.len() + 1) as f32 * (size + ICON_GAP_POINTS);
    let mut picked = app.ui.shelf_tab.min(NO_TYPE);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing = vec2(ICON_GAP_POINTS, ICON_GAP_POINTS);
        if ui.available_width() >= row_width {
            // Leave the active type enabled so it can clear the filter
            for (index, (_, icon, label)) in TABS.iter().enumerate() {
                let selected = index == picked;
                let enabled = selected || counts.get(index).is_some_and(|count| *count > 0);
                if ui.add_enabled_ui(enabled, |ui| icon_button(ui, icon, tr(label), selected, size)).inner.clicked() {
                    picked = if selected { NO_TYPE } else { index };
                }
            }
        } else {
            collapsed(ui, &mut picked, counts, size);
        }

        let remaining_width = ui.available_width() - size;
        ui.add_space(remaining_width.max(0.0));
        trailing(app, ui, size);
    });
    app.ui.shelf_tab = picked;
}

/// The saved tab value of a picked type: [`NO_TYPE`] for none
pub(crate) fn index_of(picked: Option<usize>) -> usize {
    picked.unwrap_or(NO_TYPE)
}

/// The row; `counts[i]` is how many assets of `TABS[i]` match the search. A type without matches is disabled unless it is the picked one, so it can still be cleared
pub(crate) fn row(ui: &mut Ui, tab: &mut usize, counts: &[usize]) {
    let mut picked = tab_at(*tab);
    let mut entries: Vec<Entry<Option<usize>>> = TABS
        .iter()
        .enumerate()
        .map(|(index, (_, icon, label))| {
            let enabled = picked == Some(index) || counts.get(index).is_some_and(|count| *count > 0);
            Entry::new(Some(index), tr(label)).icon(IconId::new(icon)).enabled(enabled)
        })
        .collect();
    entries.push(Entry::new(Some(FONTS_VALUE), tr(FONTS)).icon(IconId::new(FONTS_ICON)).disabled_reason(tr(NOT_AVAILABLE)).menu_only(true));

    Segmented::optional(tr("Filter by type"), Bind::bound(&mut picked), &entries).layout(SegmentedLayout::fold(IconId::new(FILTER_ICON))).show(ui);
    *tab = index_of(picked);
}

/// Whether `tab` (an index into [`TABS`], or [`NO_TYPE`]) shows assets of type `kind`
pub(crate) fn shows(tab: usize, kind: Tab) -> bool {
    TABS.get(tab).is_none_or(|(shown, _, _)| *shown == kind)
}
