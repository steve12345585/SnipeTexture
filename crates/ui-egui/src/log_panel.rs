//! The Log panel: the session's messages under a General and an Assets tab, one per channel

use std::collections::HashSet;

use egui::{Align2, Color32, Rect, Sense, Stroke, StrokeKind, Ui, vec2};
use snipetexture_engine::log::{LogEntry, LogLevel};

use crate::SnipeTextureApp;
use crate::i18n::tr;
use crate::theme::Tokens;

mod log_channel;

pub use log_channel::LogChannel;

/// The tab strip's items: one tab per channel, keyed by the channel's name
struct Channels;

impl DisplayOrder<&'static str> for Channels {
    fn len(&self) -> usize {
        LogChannel::ALL.len()
    }

    fn key(&self, at: usize) -> &'static str {
        LogChannel::ALL[at].name()
    }
}

/// Show `total_rows` rows of `row_height` in `area` under a solid, always shown, themed scrollbar
pub(crate) fn panel_rows<R>(
    ui: &mut Ui,
    area: egui::ScrollArea,
    row_height: f32,
    total_rows: usize,
    add_rows: impl FnOnce(&mut Ui, std::ops::Range<usize>) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    let tokens = Tokens::get(ui.ctx());
    let row_visuals = ui.visuals().clone();
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.spacing_mut().scroll = egui::style::ScrollStyle {
            bar_width: LIST_SCROLLBAR_WIDTH,
            bar_outer_margin: LIST_SCROLLBAR_OUTER_MARGIN,
            bar_inner_margin: LIST_SCROLLBAR_INNER_MARGIN,
            ..egui::style::ScrollStyle::solid()
        };

        let visuals = ui.visuals_mut();
        visuals.extreme_bg_color = tokens.field;
        // Use text colors to keep the thumb distinct from the track
        visuals.widgets.inactive.bg_fill = tokens.text_dim;
        visuals.widgets.hovered.bg_fill = tokens.text;
        visuals.widgets.active.bg_fill = tokens.text;
        for widget in [&mut visuals.widgets.inactive, &mut visuals.widgets.hovered, &mut visuals.widgets.active] {
            widget.corner_radius = egui::CornerRadius::same(LIST_SCROLLBAR_RADIUS);
        }

        area.scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).show_rows(ui, row_height, total_rows, |ui, rows| {
            *ui.visuals_mut() = row_visuals;
            add_rows(ui, rows)
        })
    })
    .inner
}

/// The tab strip's and the list's inset from the panel's edges
const PANEL_INSET: f32 = 6.0;
const TAB_HEIGHT: f32 = 24.0;
const TAB_NAME_SIZE: f32 = 11.0;
/// The Assets tab's strip with its filter button, above the list
const FILTER_STRIP_HEIGHT: f32 = 30.0;
const LINE_HEIGHT: f32 = 19.0;
const LINE_TEXT_SIZE: f32 = 12.0;
/// Where a line's text starts in the list, and the air after the widest line
const LINE_TEXT_LEFT: f32 = 6.0;

/// The General and Assets tabs, splitting the panel's width; returns the open tab's rectangle
fn channel_tabs(app: &mut SnipeTextureApp, ui: &mut Ui, tokens: &Tokens) -> Rect {
    // Count the panel margin toward the tab inset
    ui.add_space(PANEL_INSET - f32::from(crate::docking::LIST_PANEL_MARGIN.top));
    let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), TAB_HEIGHT), Sense::hover());
    let strip = strip.shrink2(vec2(PANEL_INSET, 0.0));
    let tab_width = strip.width() / LogChannel::ALL.len() as f32;
    let outline = Stroke::new(1.0, tokens.field_border);
    let mut open_tab = strip;

    for (slot, channel) in LogChannel::ALL.into_iter().enumerate() {
        let rect = Rect::from_min_size(strip.min + vec2(slot as f32 * tab_width, 0.0), vec2(tab_width, TAB_HEIGHT));
        let response = ui.interact(rect, ui.make_persistent_id(("log-tab", channel.name())), Sense::click());
        let open = app.ui.log_channel == channel;
        let name = tr(channel.name());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, open, name));

        let painter = ui.painter();
        painter.rect(rect, 0.0, if open { tokens.field } else { tokens.row }, outline, StrokeKind::Inside);
        if open {
            open_tab = rect;
        }
        let color = if open || response.hovered() { tokens.text } else { tokens.text_dim };
        painter.text(rect.center(), Align2::CENTER_CENTER, name, crate::theme::semibold(TAB_NAME_SIZE), color);
        if response.has_focus() {
            crate::property_sheet::paint_focus_outline(painter, rect, tokens.text_strong);
        }

        if response.clicked() {
            app.ui.log_channel = channel;
            app.ui.log_selection.clear();
            app.ui.log_anchor = None;
        }
    }
    open_tab
}

/// Flatten embedded line breaks for layout while leaving the stored message intact for copy
fn row_text(line: String) -> String {
    if line.contains(['\r', '\n']) { line.replace(['\r', '\n'], " ") } else { line }
}

/// One Log line across the list: one row, never wrapped, banded while selected
fn log_line(ui: &mut Ui, tokens: &Tokens, index: usize, entry: &LogEntry, selected: bool) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), LINE_HEIGHT), Sense::hover());

    // Hit testing and accessibility bounds use the visible portion of a wide row
    let response = ui.interact(rect.intersect(ui.clip_rect()), ui.make_persistent_id(("log-line", index)), Sense::click());
    let line = entry.line();
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, &line));
    reveal_focused_row(ui, &response, rect);
    if !ui.is_rect_visible(rect) {
        return response;
    }

    let painter = ui.painter();
    if selected {
        painter.rect_filled(rect, 0.0, tokens.accent_dim);
    }
    let text_at = egui::pos2(rect.left() + LINE_TEXT_LEFT, rect.center().y);
    painter.text(text_at, Align2::LEFT_CENTER, row_text(line), egui::FontId::proportional(LINE_TEXT_SIZE), level_color(tokens, entry.level));
    if response.has_focus() {
        crate::property_sheet::paint_focus_outline(painter, rect, tokens.text_strong);
    }
    response
}

/// Changes when the installed fonts do: fallback fonts arrive while the app runs, and widths change with them
fn font_key(ui: &Ui) -> u64 {
    ui.fonts(|fonts| {
        let mut hasher = std::hash::DefaultHasher::new();
        fonts.definitions().families.get(&egui::FontFamily::Proportional).hash(&mut hasher);
        hasher.finish()
    })
}

/// The entries a tab lists, as indices into the session log
fn listed(app: &SnipeTextureApp, channel: LogChannel) -> Vec<usize> {
    app.session.log.iter().enumerate().filter(|(_, entry)| channel_of(entry) == channel).map(|(index, _)| index).collect()
}

/// The channel a log entry belongs to: entries about assets go to the Assets tab
pub fn channel_of(entry: &LogEntry) -> LogChannel {
    if entry.is_asset() { LogChannel::Assets } else { LogChannel::General }
}

/// The list's level of a log level
fn level_of(level: LogLevel) -> EventLevel {
    match level {
        LogLevel::Info => EventLevel::Info,
        LogLevel::Warning => EventLevel::Warning,
        LogLevel::Error => EventLevel::Error,
    }
}

/// The plain text of the selected lines, one per row
pub(crate) fn selected_text(app: &SnipeTextureApp) -> String {
    let lines: Vec<String> = app.ui.log_selection.iter().filter_map(|index| app.session.log.get(*index)).map(LogEntry::line).collect();
    lines.join("\n")
}

/// Apply a click on row `index`: Ctrl toggles it, Shift extends from the last clicked row, a
/// plain click selects only it
fn select(app: &mut SnipeTextureApp, shown: &[usize], index: usize, modifiers: egui::Modifiers) {
    let anchor = app.ui.log_anchor.filter(|anchor| shown.contains(anchor));
    if modifiers.shift
        && let Some(anchor) = anchor
    {
        let (from, to) = (shown.iter().position(|i| *i == anchor).unwrap_or(0), shown.iter().position(|i| *i == index).unwrap_or(0));
        let (low, high) = (from.min(to), from.max(to));
        if !modifiers.command {
            app.ui.log_selection.clear();
        }
        app.ui.log_selection.extend(shown[low..=high].iter().copied());
        return;
    }

    if modifiers.command {
        if !app.ui.log_selection.remove(&index) {
            app.ui.log_selection.insert(index);
        }
    } else {
        app.ui.log_selection.clear();
        app.ui.log_selection.insert(index);
    }
    app.ui.log_anchor = Some(index);
}

/// Remove the log entries `remove` says yes to; the selection is dropped, as its indices move
fn remove_entries(app: &mut SnipeTextureApp, mut remove: impl FnMut(usize, &LogEntry) -> bool) {
    let mut index = 0;
    app.session.log.retain(|entry| {
        let drop = remove(index, entry);
        index += 1;
        !drop
    });

    let selection = &mut app.ui.log_selection;
    selection.items.retain(|id| !removed.contains(id));
    if selection.lead.is_some_and(|id| removed.contains(&id)) {
        selection.lead = None;
    }
    if selection.anchor.is_some_and(|id| removed.contains(&id)) {
        selection.anchor = None;
    }
}

/// The right-click menu: Copy to clipboard, a separator, then Clear (General) or Clear all and
/// Clear selected (Assets)
fn context_menu(app: &mut SnipeTextureApp, ui: &mut Ui, shown: LogChannel) {
    let copy = egui::Button::new(tr("Copy to clipboard")).shortcut_text("Ctrl+C");
    if ui.add(copy).clicked() {
        let text = selected_text(app);
        ui.ctx().copy_text(text);
        ui.close();
    }
}

/// The Assets tab's warnings filter, which is not available yet
fn warnings_filter(ui: &mut Ui) {
    let tip = TooltipSpec::new(tr("Warnings").to_owned()).disabled_text(tr(NOT_AVAILABLE).to_owned());
    IconButton::new(craft::behavior::IconId::new("warning")).label(tr("Warnings").to_owned()).enabled(false).tooltip(tip).show(ui);
}

/// The context menu of a line and of the list's empty space: Copy, then Clear (General) or Clear all and Clear selected (Assets)
fn menu_rows(app: &mut SnipeTextureApp, ui: &mut Ui, shown: LogChannel) {
    MenuItem::command(CommandRef::new("edit.copy")).show(ui);
    Divider::horizontal().show(ui);
    match shown {
        LogChannel::General => {
            if MenuItem::new(tr("Clear").to_owned()).show(ui).ran {
                remove_entries(app, |_, entry| channel_of(entry) == LogChannel::General);
            }
        }
        LogChannel::Assets => {
            if MenuItem::new(tr("Clear all").to_owned()).show(ui).ran {
                remove_entries(app, |_, entry| channel_of(entry) == LogChannel::Assets);
            }
            let chosen: HashSet<u64> = app.ui.log_selection.items.iter().copied().collect();
            if MenuItem::new(tr("Clear selected").to_owned()).show(ui).ran {
                remove_entries(app, |id, entry| channel_of(entry) == LogChannel::Assets && chosen.contains(&id));
            }
        }
    }
}

fn shown_assets_filter(app: &SnipeTextureApp) -> bool {
    app.ui.log_channel == LogChannel::Assets
}

fn rect_id() -> egui::Id {
    egui::Id::unique("log_panel_rect")
}

/// Whether this frame's Copy event belongs to the Log: lines are selected and the pointer is over
/// the panel. The app's layer copy must not run on the same Ctrl+C.
pub(crate) fn takes_copy(app: &SnipeTextureApp, ctx: &egui::Context) -> bool {
    if app.ui.log_id != app.session.log_id || app.ui.log_selection.is_empty() {
        return false;
    }

    let over = ctx
        .data(|data| data.get_temp::<(egui::Rect, egui::LayerId, u64)>(rect_id()))
        .filter(|(_, _, pass)| pass.saturating_add(2) >= ctx.cumulative_pass_nr())
        .is_some_and(|(rect, layer, _)| ctx.rect_contains_pointer(layer, rect));
    over && ctx.input(|input| input.events.iter().any(|event| matches!(event, egui::Event::Copy)))
}

/// The Log panel body (a dock tab or rail popup)
pub(crate) fn body(app: &mut SnipeTextureApp, ui: &mut Ui) {
    let tokens = Tokens::get(ui.ctx());
    let open_tab = channel_tabs(app, ui, &tokens);

    // A new session has a new log: indices chosen in the old one point at other lines
    if app.ui.log_id != app.session.log_id {
        app.ui.log_id = app.session.log_id;
        app.ui.log_selection.clear();
        app.ui.log_anchor = None;
    }

    let events = events_of(app, shown);
    let log = EventLog::new(&events, &EventLogState::default()).oldest_first();
    let list = EventList::new(tr("Log lines").to_owned()).layout(EventListLayout::Console).selection(Bind::bound(&mut app.ui.log_selection)).show_items(
        ui,
        &log,
        &mut |_, icx| match log.event(icx.at) {
            Some(event) => event.console_row(&icx.words::<EventWords>(), icx.format()),
            None => ListRow::spacer(),
        },
    );
    Menu::context(tr("Log menu").to_owned(), &list.response).show(ui, |ui, _| menu_rows(app, ui, shown));
}

/// The shown tab's lines, under the Assets tab's filter button
fn entries(app: &mut SnipeTextureApp, ui: &mut Ui, tokens: &Tokens) {
    if shown_assets_filter(app) {
        let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), FILTER_STRIP_HEIGHT), Sense::hover());
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        let mut strip_ui = ui.new_child(egui::UiBuilder::new().max_rect(strip.shrink2(vec2(PANEL_INSET, 0.0))).layout(layout));
        let filter = crate::unavailable::greyed(&mut strip_ui, |ui| ui.add(egui::Button::new(egui_phosphor::regular::WARNING).selected(false)));
        filter.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, false, tr("Warnings")));
        ui.painter().hline(strip.x_range(), strip.bottom(), Stroke::new(1.0, tokens.field_border));
    }

    const UTC_FORMAT: &str = "%Y-%m-%dT%H:%M:%S%.6fZ";
    let mut text = String::from("SnipeTexture log, exported ");
    let _ = chrono::Utc::now().naive_utc().format(UTC_FORMAT).write_to(&mut text);
    text.push('\n');

    for entry in entries {
        let timestamp = entry.time.naive_utc().format(UTC_FORMAT);
        for line in entry.message.split('\n') {
            text.push('[');
            let _ = timestamp.write_to(&mut text);
            let _ = writeln!(text, "] {:5} [{}] {line}", entry.level.as_str(), entry.source);
        }
    }

    text
}

/// Open the current run's log in the desktop's text-file handler.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn show_log(app: &mut SnipeTextureApp, ctx: &egui::Context) {
    let result = match app.session_log_file.as_mut() {
        Some(file) => file.sync(app.session.log_id, &app.session.log).map(|()| file.path.clone()).map_err(|error| error.to_string()),
        None => Err(tr("No session log file is available").to_owned()),
    };
    if let Err(error) = result.and_then(|path| app.reveal_in_folder(ctx, &path)) {
        app.toast(trf("Could not open the log: {error}", &[("error", &error)]), true);
    }
}

/// The browser has no file handler: the log is saved as a download instead.
#[cfg(target_arch = "wasm32")]
pub(crate) fn show_log(app: &mut SnipeTextureApp, _: &egui::Context) {
    export_log(app);
}

/// Help ▸ Export log...: saves the whole log to a text file chosen in a save dialog.
pub(crate) fn export_log(app: &mut SnipeTextureApp) {
    let text = log_text(app.session.log.entries());
    #[cfg(not(target_arch = "wasm32"))]
    let text = if let Some(file) = &mut app.session_log_file {
        match file.sync(app.session.log_id, &app.session.log).and_then(|()| file.text()) {
            Ok(lines) => format!("{}{lines}", log_text(&[])),
            Err(error) => {
                app.toast(trf("Could not export the log: {error}", &[("error", &error)]), true);
                return;
            }
        }
    } else {
        text
    };
    let backend = app.render_state.as_ref().map(|state| format!("{:?}", state.adapter.get_info().backend)).unwrap_or_else(|| "CPU".into());
    let name =
        format!("Log_SnipeTexture_{}_{}_{}_{}.txt", env!("CARGO_PKG_VERSION"), chrono::Utc::now().format("%Y-%m-%d_%H-%M-%S"), std::env::consts::OS, backend);
    #[cfg(not(target_arch = "wasm32"))]
    {
        use crate::file_dialogs::Bound;
        let request = craft::host::PickRequest::save("log").filter(tr("Text file"), &["txt"]).file_name(&name);
        app.ask_file(request, Bound::App, move |app, paths| {
            let Some(path) = paths.first() else { return };
            match std::fs::write(path, &text) {
                Ok(()) => app.toast(trf("Exported the log to {path}", &[("path", &path.display().to_string())]), false),
                Err(e) => app.toast(trf("Could not export the log: {error}", &[("error", &e.to_string())]), true),
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    match crate::web_files::download(&name, text.as_bytes()) {
        Ok(()) => app.toast(tr("Exported the log"), false),
        Err(e) => app.toast(trf("Could not export the log: {error}", &[("error", &e)]), true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_text_keeps_distinct_recorded_times_and_levels() {
        let entries = [
            LogEntry {
                time: chrono::DateTime::from_timestamp(1_709_164_799, 0).unwrap(),
                source: "Importer".into(),
                level: LogLevel::Info,
                message: "Loaded".into(),
            },
            LogEntry {
                time: chrono::DateTime::from_timestamp(1_709_164_800, 0).unwrap(),
                source: "Library agent".into(),
                level: LogLevel::Warning,
                message: "Skipped".into(),
            },
        ];

        let text = log_text(&entries);

        assert_eq!(
            text.lines().skip(1).collect::<Vec<_>>(),
            ["[2024-02-28T23:59:59.000000Z] INFO  [Importer] Loaded", "[2024-02-29T00:00:00.000000Z] WARN  [Library agent] Skipped"]
        );
    }
}
