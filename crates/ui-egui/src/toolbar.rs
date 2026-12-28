//! The top bar (tool options, view and mode buttons), the tool shelf and the status bar

use std::ops::RangeInclusive;

use craft::behavior::IconId;
use craft::ui::bars::{Bar, BarKind, StatusMessage, StatusProgress};
use craft::ui::buttons::{IconButton, PopupMark, ToggleButton};
use craft::ui::choice::Segmented;
use craft::ui::contract::{Bind, BodyCx, Entry, MemoProps, PlainData, PopupKind, Props as _, Show as _, ShowContainer as _, TooltipSpec, Tracked, Trigger};
use craft::ui::display::{Divider, Icon, Shade, Text};
use craft::ui::form::{SliderField, SliderFieldLayout};
use craft::ui::layout_components::Row;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::primitives::IconSpec;
use craft::ui::rails::{LastUsed, RailFooter, RailTool as RailEntry, SlotId, ToolRail, ToolSlot};
use craft::ui::runtime::commands::CommandRef;
#[cfg(not(target_arch = "wasm32"))]
use craft::ui::runtime::focus::FocusRequest;
use egui::Ui;
use serde_json::json;
use snipetexture_engine::Tool;

use crate::SnipeTextureApp;
use crate::drawn_icon::DrawnIcon;
use crate::frame_gizmo::warp_toolbar::{self, WarpTarget};
use crate::i18n::{n_, tr};
use crate::project_form::NOT_AVAILABLE;
use crate::state::{Mode, ViewLayout};

mod cache_status;

/// The catalog icon of a tool, on its shelf button and at the start of its options
pub(crate) fn tool_icon(tool: Tool) -> IconId {
    IconId::new(match tool {
        Tool::Paint => "brush",
        Tool::Eraser => "eraser",
        Tool::Projection => "cube_focus",
        Tool::PolygonFill => "pentagon",
        Tool::Smudge => "fingerprint",
        Tool::Clone => "stamp",
        Tool::ColorPicker => "eyedropper",
        Tool::Path => "pen_nib_straight",
        Tool::GeometryMask => "selection_slash",
    })
}

/// Keep mode buttons visible, with painting controls scrolling as space runs out
pub fn paint_bar(app: &mut SnipeTextureApp, ui: &mut egui::Ui) {
    let tokens = Tokens::get(ui.ctx());
    egui::Panel::top("paint_bar").exact_size(BAR_HEIGHT).show_separator_line(false).frame(egui::Frame::NONE).show(ui, |ui| {
        card(ui, &tokens, egui::Margin { bottom: GUTTER, ..Default::default() }, BAR_PADDING, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let button_size = ui.spacing().interact_size.y;
                let mode_width = 3.0 * button_size + 2.0 * BAR_SPACING;
                let separator_width = BAR_SEPARATOR_WIDTH + 2.0 * BAR_SPACING;

        let warp_target = WarpTarget::of(app);
        let tool_usable = warp_target.is_none() && app.session.tool_usable(app.session.tool.tool);
        if let Some(target) = warp_target {
            warp_toolbar::controls(app, ui, target);
        } else if tool_usable {
            tool_controls(app, ui);
        }

        if warp_target.is_some() || tool_usable {
            Divider::vertical().show(ui);
        }
        view_buttons(app, ui);
    });
}

/// Baking's and Rendering's bar: the layout, projection and rotation menus, the layout greyed in Rendering, which shows
/// the 3D view only
fn other_mode_bar(app: &mut TextureCraftApp, ui: &mut Ui, mode: Mode) {
    if !app.session.project_open {
        return;
    }

    let layout_off = (mode == Mode::Rendering).then_some(tr("Rendering mode shows the 3D view only"));
    layout_menu(app, ui, layout_off);
    projection_menu(app, ui, true);
    rotation_menu(app, ui, true);
}

/// View buttons in a right-to-left layout: the layout, then the camera type, then the screenshot and UV checker
fn view_buttons(app: &mut SnipeTextureApp, ui: &mut egui::Ui) {
    let button_size = ui.spacing().interact_size.y;

/// The layout, projection and rotation menus, a rule, then the screenshot and UV checker buttons
fn view_buttons(app: &mut TextureCraftApp, ui: &mut Ui) {
    // Only the layout works without a project: the others act on it
    let project_open = app.session.project_open;
    layout_menu(app, ui, None);
    projection_menu(app, ui, project_open);
    rotation_menu(app, ui, project_open);
    Divider::vertical().show(ui);

    // Right-to-left: the UV checker is added first and sits rightmost
    ui.add_enabled_ui(project_open, |ui| {
        let checker = app.session.view == snipetexture_engine::ViewMode::UvChecker;
        if icon_button(ui, ic::CHECKERBOARD, &tip(&app.ui.keymap, tr("UV checker"), "ui.uvChecker"), checker, button_size).clicked() {
            let mode = if checker { "material" } else { "uvChecker" };
            app.run("viewport.view", json!({"mode": mode}));
        }
        if icon_button(ui, ic::CAMERA, tr("Screenshot of the viewport"), false, button_size).clicked() {
            app.toast(tr("Use the control channel or `snipetexture-cli render` for screenshots"), false);
        }
    });
    ui.add(egui::Separator::default().spacing(BAR_SEPARATOR_WIDTH));
    ui.add_enabled_ui(project_open, |ui| {
        rotation_dropdown(app, ui);
        projection_dropdown(app, ui);
    });
    layout_dropdown(app, ui);
}

/// The 3D/2D, 3D-only and 2D-only layouts and the swap, showing the current one's icon
fn layout_dropdown(app: &mut SnipeTextureApp, ui: &mut egui::Ui) {
    const LAYOUTS: [(ViewLayout, &str, &str, &str); 3] = [
        (ViewLayout::Split, "split_vertical", n_("3D/2D views"), "ui.layout.split"),
        (ViewLayout::Only3D, "sphere", n_("3D view only"), "ui.layout.3d"),
        (ViewLayout::Only2D, "square", n_("2D view only"), "ui.layout.2d"),
    ];

    let current = app.ui.layout;
    let (_, icon, label, _) = LAYOUTS.iter().copied().find(|(layout, ..)| *layout == current).unwrap_or(LAYOUTS[0]);
    let button = choice_button(ui, "view_layout", icon, tr(label), true, off);
    Menu::new(tr("View layout")).opened_by(&button, Trigger::Press).show(ui, |ui, _| {
        for (layout, icon, _, command) in LAYOUTS {
            MenuItem::command(command).icon(IconId::new(icon)).check(current == layout).id_salt(command).show(ui);
        }
        MenuItem::command("ui.layout.swap").icon(IconId::new("swap_horizontal")).id_salt("ui.layout.swap").show(ui);
    });
}

/// Perspective or orthographic projection, the same setting as the Display Settings checkbox
fn projection_dropdown(app: &mut SnipeTextureApp, ui: &mut egui::Ui) {
    let projections = [(false, ic::PERSPECTIVE, tr("Perspective")), (true, ic::CUBE, tr("Orthographic"))];
    let ortho = app.session.camera.ortho;
    let (_, icon, label) = projections.iter().copied().find(|(choice, ..)| *choice == ortho).unwrap_or(projections[0]);
    let button = choice_button(ui, "view_projection", icon, label, enabled, None);
    let mut chosen = None;
    Menu::new(tr("Projection")).opened_by(&button, Trigger::Press).show(ui, |ui, _| {
        for (choice, icon, label) in projections {
            if MenuItem::new(label).icon(IconId::new(icon)).check(ortho == choice).id_salt(icon).show(ui).ran {
                chosen = Some(choice);
            }
        }
    });

    // Picking the current projection changes nothing
    if let Some(choice) = chosen.filter(|choice| *choice != ortho) {
        app.run("camera.set", json!({"ortho": choice}));
    }
}

/// Constrained (horizon stays level) or free (trackball) camera rotation
fn rotation_dropdown(app: &mut SnipeTextureApp, ui: &mut egui::Ui) {
    let modes = [
        (false, ic::ARROWS_HORIZONTAL, "Constrained rotation", "camera.rotation.constrained"),
        (true, ic::ARROWS_CLOCKWISE, "Free rotation", "camera.rotation.free"),
    ];

    let free = app.session.camera.free;
    let (_, icon, label, _) = modes.iter().find(|(choice, ..)| *choice == free).unwrap_or(&modes[0]);
    let mut chosen = None;
    icon_dropdown(ui, "view_rotation", icon, tr(label), |ui| {
        for (choice, icon, label, command) in modes {
            if dropdown_row(ui, icon, tr(label), shortcut_of(&app.ui.keymap, command), free == choice) {
                chosen = Some(command);
            }
        }
    });

    if let Some(command) = chosen {
        crate::menus::invoke(app, &ui.ctx().clone(), command);
    }
}

/// An icon button with a caret that opens `menu` below it, highlighted while open
pub(crate) fn icon_dropdown(ui: &mut egui::Ui, id_salt: &str, icon: &str, tooltip: &str, menu: impl FnOnce(&mut egui::Ui)) {
    let button_size = ui.spacing().interact_size.y;
    let popup_id = ui.make_persistent_id(id_salt);
    let open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    let mut response = icon_dropdown_button(ui, icon, tooltip, open, button_size);
    if !open {
        response = response.on_hover_text(tooltip);
    }

    egui::Popup::menu(&response).id(popup_id).show(menu);
}

/// One dropdown entry: icon, label and shortcut. Returns true when clicked
fn dropdown_row(ui: &mut egui::Ui, icon: &str, label: &str, shortcut: Option<&str>, selected: bool) -> bool {
    let mut button = egui::Button::new(format!("{icon}  {label}")).selected(selected);
    if let Some(shortcut) = shortcut {
        button = button.shortcut_text(shortcut);
    }

    ui.add(button).clicked()
}

/// Scroll tool controls and, in narrow viewports, the view buttons
fn scrolling_tool_controls(
    app: &mut SnipeTextureApp,
    ui: &mut egui::Ui,
    tokens: &Tokens,
    scroll_views: bool,
    warp_target: Option<WarpTarget>,
    tool_usable: bool,
) {
    let button_size = ui.spacing().interact_size.y;
    let strip_width = ui.available_width();
    let overflow_id = egui::Id::unique("tool_controls_overflow");
    let overflowing = ui.data(|data| data.get_temp::<bool>(overflow_id)).unwrap_or(false);

    // A positive delta moves the content right, revealing its start
    let arrow_scroll_step = strip_width / 2.0;
    let mut scroll_delta = 0.0;
    if overflowing && icon_button_without_tooltip(ui, ic::CARET_DOUBLE_LEFT, "Scroll left", false, button_size).clicked() {
        scroll_delta = arrow_scroll_step;
    }

    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if overflowing && icon_button_without_tooltip(ui, ic::CARET_DOUBLE_RIGHT, "Scroll right", false, button_size).clicked() {
            scroll_delta = -arrow_scroll_step;
        }

        let scroll_area = egui::ScrollArea::horizontal()
            .id_salt("tool_controls")
            .min_scrolled_width(0.0)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
        let output = ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            scroll_area.show(ui, |ui| {
                ui.scroll_with_delta(vec2(scroll_delta, 0.0));
                ui.horizontal_centered(|ui| {
                    if let Some(target) = warp_target {
                        warp_toolbar::controls(app, ui, target);
                    } else if tool_usable {
                        tool_controls(app, ui, tokens);
                    }

                    if scroll_views {
                        if warp_target.is_some() || tool_usable {
                            ui.add(egui::Separator::default().spacing(BAR_SEPARATOR_WIDTH));
                        }
                        let size = vec2(view_buttons_width(button_size, ui.spacing().item_spacing.x), ui.available_height());
                        ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| view_buttons(app, ui));
                    }
                });
            })
        });

        // The arrows take room from the strip, so measure the overflow against its full width
        let overflows_now = output.inner.content_size.x > strip_width;
        if overflows_now != overflowing {
            ui.data_mut(|data| data.insert_temp(overflow_id, overflows_now));
            ui.ctx().request_repaint();
        }
    });
}

/// A percent slider of the top bar over `range`: the value a drag, a step or typing proposed this pass
fn percent_field(ui: &mut Ui, label: &'static str, value: f32, range: RangeInclusive<f32>) -> Option<f32> {
    bar_field(ui, label, value, range, "%")
}

/// A slider and number on one line, as the top bar shows its settings, in `unit`
fn bar_field(ui: &mut Ui, label: &'static str, value: f32, range: RangeInclusive<f32>, unit: &'static str) -> Option<f32> {
    let range = f64::from(*range.start())..=f64::from(*range.end());
    let edit = SliderField::new(label, Bind::given(f64::from(value)), range).layout(SliderFieldLayout::Inline).short(true).unit(unit).show(ui);
    // The engine keeps brush settings in f32
    edit.value().map(|value| *value as f32)
}

/// The selected tool's icon and its settings
fn tool_controls(app: &mut SnipeTextureApp, ui: &mut egui::Ui, tokens: &Tokens) {
    const DEFAULT_LAZY_DISTANCE_PX: f32 = 20.0;
    const TOOL_ICON_SIZE: f32 = 15.0;

/// The selected tool's icon and its settings; every edit runs a tool command
pub(crate) fn tool_controls(app: &mut TextureCraftApp, ui: &mut Ui) {
    use texturecraft_engine::brush_ranges::{FRACTION_PERCENT, LAZY_DISTANCE_PX, MAX_BRUSH_SIZE, PERCENT, SIZE_PERCENT, SPACING_PERCENT};

    let tool = app.session.tool.tool;
    // A labelled icon shows its label as its tooltip
    Icon::new(IconSpec::svg(tool_icon(tool))).label(tr(tool.label())).show(ui);

    match tool {
        Tool::Paint | Tool::Eraser | Tool::Projection | Tool::Smudge | Tool::Clone | Tool::Path => {
            let brush = app.session.tool.brush.clone();
            if let Some(size) = percent_field(ui, tr("Size"), brush.size / MAX_BRUSH_SIZE * PERCENT, SIZE_PERCENT) {
                app.run("tool.brush", json!({"size": size}));
            }
            if let Some(flow) = percent_field(ui, tr("Flow"), brush.flow * PERCENT, FRACTION_PERCENT) {
                app.run("tool.brush", json!({"flow": flow}));
            }
            if let Some(opacity) = percent_field(ui, tr("Stroke opacity"), brush.opacity * PERCENT, FRACTION_PERCENT) {
                app.run("tool.brush", json!({"opacity": opacity}));
            }
            if let Some(spacing) = percent_field(ui, tr("Spacing"), brush.spacing * PERCENT, SPACING_PERCENT) {
                app.run("tool.brush", json!({"spacing": spacing}));
            }

            Divider::vertical().show(ui);
            let lazy_on = brush.lazy > 0.0;
            let lazy = ToggleButton::new(tr("Lazy mouse"), Bind::given(lazy_on)).icon(IconId::new("scribble")).icon_only().show(ui);
            if lazy.edit.value().is_some() {
                app.run("tool.brush", json!({"lazy": toggled_lazy_distance(brush.lazy)}));
            }
            if lazy_on && let Some(distance) = bar_field(ui, tr("Distance"), brush.lazy, LAZY_DISTANCE_PX, "px") {
                app.run("tool.brush", json!({"lazy": distance}));
            }

            if crate::symmetry::applies_to(tool) {
                Divider::vertical().show(ui);
                crate::symmetry::toolbar_controls(app, ui);
            }

            if tool == Tool::Smudge {
                Divider::vertical().show(ui);
                let strength = app.session.tool.smudge_strength * PERCENT;
                if let Some(strength) = percent_field(ui, tr("Strength"), strength, FRACTION_PERCENT) {
                    app.run("tool.brush", json!({"smudgeStrength": strength}));
                }
            }

            if tool == Tool::Clone && app.session.tool.clone_source.is_none() {
                Divider::vertical().show(ui);
                Text::new(tr("Hold V and click the mesh to set the clone source")).shade(Shade::Muted).show(ui);
            }

            if tool == Tool::Path {
                Divider::vertical().show(ui);
                path_controls(app, ui);
            }
        }
        Tool::PolygonFill => {
            fill_modes(app, ui);
            Divider::vertical().show(ui);
            crate::symmetry::toolbar_controls(app, ui);
        }
        Tool::ColorPicker => {
            Text::new(tr("Click the mesh to pick its material into the brush")).shade(Shade::Muted).show(ui);
        }
        Tool::GeometryMask => {
            Text::new(tr("Click a mesh part to show or hide the selected layer on it.")).shade(Shade::Muted).show(ui);
        }
    }
}

/// Bake, Painting and Rendering mode buttons for a right-to-left layout, so Rendering is added first
fn mode_buttons(app: &mut SnipeTextureApp, ui: &mut egui::Ui) {
    let button_size = ui.spacing().interact_size.y;
    for (mode, icon, label, command) in [
        (Mode::Rendering, ic::APERTURE, tr("Rendering (path traced)"), "ui.mode.render"),
        (Mode::Painting, ic::PALETTE, tr("Painting"), "ui.mode.paint"),
        (Mode::Baking, ic::ATOM, tr("Bake Mesh Maps"), "ui.mode.bake"),
    ] {
        // Greyed (Painting stays shown as the current mode) while no project is open
        let on = crate::menus::enabled(app, command);
        let button = ui.add_enabled_ui(on, |ui| icon_button(ui, icon, &tip(&app.ui.keymap, label, command), app.ui.mode == mode, button_size)).inner;
        if button.clicked() {
            crate::menus::invoke(app, &ui.ctx().clone(), command);
        }
    }
}

/// Polygon fill's fill modes (top bar and properties)
pub fn fill_mode_buttons(app: &mut SnipeTextureApp, ui: &mut egui::Ui) {
    use snipetexture_engine::FillMode;

    let button_size = ui.spacing().interact_size.y;
    for (fill_mode, icon, tooltip) in [
        (FillMode::Triangle, ic::TRIANGLE, tr("Triangle fill")),
        (FillMode::Polygon, ic::PARALLELOGRAM, tr("Polygon fill")),
        (FillMode::Mesh, ic::CUBE, tr("Mesh fill")),
        (FillMode::UvIsland, ic::CHECKERBOARD, tr("UV island fill")),
    ] {
        if icon_button(ui, icon, tooltip, app.session.tool.fill_mode == fill_mode, button_size).clicked() {
            app.session.tool.fill_mode = fill_mode;
        }
    }
}

/// Path tool options and actions (top bar and properties)
pub fn path_controls(app: &mut SnipeTextureApp, ui: &mut egui::Ui) {
    let button_size = ui.spacing().interact_size.y;
    let path = &app.session.tool.path;
    let (closed, fill) = (path.closed, path.fill);
    let selected = path.selected.is_some_and(|i| i < path.points.len());
    let has_points = !path.points.is_empty();
    let corner = path.selected.is_some_and(|i| path.is_corner(i));

    let closed_edit = ToggleButton::new(tr("Closed path"), Bind::given(closed)).icon(IconId::new("pentagon")).icon_only().show(ui);
    if let Some(on) = closed_edit.edit.value().copied() {
        app.run("tool.path", json!({"closed": on}));
    }

    let fill_name = if closed { tr("Fill the closed path (lasso)") } else { tr("Fill the path (close it first)") };
    let fill_edit = ToggleButton::new(fill_name, Bind::given(fill)).icon(IconId::new("paint_bucket")).icon_only().show(ui);
    if let Some(on) = fill_edit.edit.value().copied() {
        app.run("tool.path", json!({"fill": on}));
    }

    let corner_edit =
        ToggleButton::new(tr("Corner point (Shift+click places one)"), Bind::given(corner)).icon(IconId::new("angle")).icon_only().enabled(selected).show(ui);
    if corner_edit.edit.value().is_some() {
        // The command repaints an edited path and is one undo step
        app.run("path.corner", json!({}));
    }

    if IconButton::new(IconId::new("backspace")).label(tr("Remove point")).enabled(selected).show(ui).clicked() {
        app.run("path.removePoint", json!({}));
    }

    if IconButton::new(IconId::new("check")).label(tr("Apply")).enabled(has_points).show(ui).clicked() {
        app.run("tool.path", json!({"commit": true}));
    }
}

/// Shelf order of the tools; their shortcut keys follow `Tool::ALL`
const SHELF_TOOLS: [Tool; 9] =
    [Tool::Paint, Tool::Eraser, Tool::Path, Tool::Projection, Tool::PolygonFill, Tool::Smudge, Tool::Clone, Tool::ColorPicker, Tool::GeometryMask];

/// The tools Baking keeps on its shelf, greyed
const BAKING_SHELF_TOOLS: [Tool; 3] = [Tool::Paint, Tool::Eraser, Tool::PolygonFill];

/// Width of the tool shelf, in points
const SHELF_WIDTH: f32 = 40.0;

/// Size of a shelf button, in points
const SHELF_BUTTON_SIZE: f32 = 28.0;

/// Vertical gap between shelf buttons, in points
const SHELF_BUTTON_SPACING: f32 = 3.0;

/// Space on each side of the lines between shelf groups, in points
const SHELF_GROUP_GAP: f32 = 6.0;

/// Padding inside the shelf card around its buttons, in points (sides, then top and bottom)
const SHELF_PADDING: egui::Margin = egui::Margin::symmetric(3, 6);

pub fn tool_shelf(app: &mut SnipeTextureApp, ui: &mut egui::Ui) {
    let tokens = Tokens::get(ui.ctx());
    egui::Panel::left("tool_shelf").resizable(false).exact_size(SHELF_WIDTH).show_separator_line(false).frame(egui::Frame::NONE).show(ui, |ui| {
        // The tools start level with the panels' contents, below their tab strips
        let top = GUTTER + crate::docking::TAB_HEIGHT as i8;
        card(ui, &tokens, egui::Margin { left: GUTTER, right: 0, top, bottom: GUTTER }, SHELF_PADDING, |ui| {
            ui.spacing_mut().item_spacing.y = SHELF_BUTTON_SPACING;

            // Rendering has nothing to paint, so its shelf keeps only the buttons below the tools
            let tools: &[Tool] = if !app.ui.toolbar_tools {
                &[]
            } else {
                match app.ui.mode {
                    Mode::Painting => &SHELF_TOOLS,
                    Mode::Baking => &BAKING_SHELF_TOOLS,
                    Mode::Rendering => &[],
                }
            };
            if !tools.is_empty() {
                for &tool in tools {
                    let command = format!("tool.{}", tool.id());
                    let hint = tip(&app.ui.keymap, tr(tool.label()), &command);
                    let (usable, selected) = match app.ui.mode {
                        // In bake mode Paint is the cage or skew brush while one of them is being painted
                        Mode::Baking => {
                            let bake_brush = tool == Tool::Paint && app.ui.bake_paint_brush.on;
                            (bake_brush, bake_brush)
                        }
                        // A greyed tool never shows as selected, even while it stays equipped
                        _ => {
                            let usable = crate::menus::enabled(app, &command);
                            (usable, usable && app.session.tool.tool == tool)
                        }
                    };
                    let button = ui
                        .add_enabled_ui(usable, |ui| match tool {
                            Tool::ColorPicker => drawn_icon_button(ui, DrawnIcon::Pipette, &hint, selected, SHELF_BUTTON_SIZE),
                            _ => icon_button(ui, tool_icon(tool), &hint, selected, SHELF_BUTTON_SIZE),
                        })
                        .inner;
                    if button.on_disabled_hover_text(tr(tool.label())).clicked() && app.ui.mode == Mode::Painting {
                        app.run("tool.select", json!({"tool": tool.id()}));
                    }
                }

                ui.add_space(SHELF_GROUP_GAP);
                ui.separator();
                ui.add_space(SHELF_GROUP_GAP);
            }

            ui.add_enabled_ui(false, |ui| icon_button(ui, ic::HOURGLASS, tr("Snooze Autosave"), false, SHELF_BUTTON_SIZE))
                .inner
                .on_disabled_hover_text(tr(crate::unavailable::NOT_AVAILABLE));
            resources_updater_button(app, ui);
        });
    });
}

/// The shelf's Resources Updater button: opens or closes its window while a project is open
#[cfg(not(target_arch = "wasm32"))]
fn resources_updater_button(app: &mut SnipeTextureApp, ui: &mut egui::Ui) {
    let open = app.ui.windows.resources_updater.is_some();
    let label = tr("Resources Updater");
    let button = ui.add_enabled_ui(app.session.project_open, |ui| icon_button(ui, ic::ARROWS_CLOCKWISE, label, open, SHELF_BUTTON_SIZE)).inner;
    if button.on_disabled_hover_text(tr("Open a project to check its resources")).clicked() {
        crate::resources_updater::toggle(app);
    }
}

/// The shelf's Resources Updater button: opens or closes its window while a project is open. Whether it was clicked
#[cfg(not(target_arch = "wasm32"))]
fn resources_updater_button(ui: &mut Ui, project_open: bool, open: bool) -> bool {
    let label = tr("Resources Updater");
    IconButton::new(IconId::new("refresh"))
        .label(label)
        .tooltip(TooltipSpec::new(label).disabled_text(tr("Open a project to check its resources")))
        .selected(open)
        .enabled(project_open)
        .show(ui)
        .clicked()
}

/// The browser reads no files from disk, so there is nothing to update: the button stays greyed and never reports a
/// click
#[cfg(target_arch = "wasm32")]
fn resources_updater_button(_: &mut SnipeTextureApp, ui: &mut egui::Ui) {
    ui.add_enabled_ui(false, |ui| icon_button(ui, ic::ARROWS_CLOCKWISE, tr("Resources Updater"), false, SHELF_BUTTON_SIZE))
        .inner
        .on_disabled_hover_text(tr(crate::unavailable::NOT_AVAILABLE));
}

/// The status bar, the shell's status slot: the compositor mode with its reason, the running task's progress or the
/// last log line, and the cache readout with the version and the GPU at the end
pub(crate) fn status_bar(ui: &mut Ui, _: &mut BodyCx<'_>, app: &mut TextureCraftApp) {
    let mut cancel_bake = false;
    #[cfg(not(target_arch = "wasm32"))]
    let (mut cancel_load, mut focus_cancel_load) = (false, false);
    let readout_app: &TextureCraftApp = app;

/// Size of the rail's icons
const RAIL_ICON_SIZE: f32 = 26.0;

/// Gap between the rail's icons
const RAIL_ICON_GAP: f32 = 4.0;

/// Padding inside the rail's card around its icons, as the tool shelf's
const RAIL_CARD_PADDING: egui::Margin = SHELF_PADDING;

/// The icon rail: the rail panels that are not in the dock (Export first), each opening its popup
pub fn rail(app: &mut SnipeTextureApp, ui: &mut egui::Ui) {
    let tokens = Tokens::get(ui.ctx());
    egui::Panel::right("rail").resizable(false).exact_size(RAIL_WIDTH).show_separator_line(false).frame(egui::Frame::NONE).show(ui, |ui| {
        card(ui, &tokens, egui::Margin { left: 0, right: GUTTER, top: GUTTER, bottom: GUTTER }, RAIL_CARD_PADDING, |ui| {
            ui.spacing_mut().item_spacing.y = RAIL_ICON_GAP;
            crate::rail_popup::begin_rail(ui.ctx(), ui.max_rect());

            // A panel in the dock, docked or floating, leaves the rail until it is closed there
            for (panel, icon, id) in crate::rail_popup::RAIL_PANELS {
                if app.ui.dock.is_open(panel) {
                    continue;
                }

                let response = icon_button(ui, icon, &tip(&app.ui.keymap, tr(panel.name()), id), app.ui.rail_panel == Some(panel), RAIL_ICON_SIZE);
                crate::rail_popup::remember_icon(ui.ctx(), panel, response.rect);
                if response.clicked() {
                    crate::rail_popup::toggle(app, panel);
                }
            }
            cancel_load = cancel.show(ui).clicked();
            return;
        }

        if app.session.project_open {
            let (label, reason) = app.gpu.as_ref().map_or((n_("Layers: CPU"), n_("The GPU renderer is unavailable.")), |gpu| gpu.compositor_status());
            StatusMessage::new(tr(label).to_owned()).tooltip(tr(reason).to_owned()).show(ui);
        }

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(progress) = app.save_progress() {
            StatusProgress::new(tr("Saving project"), Some(progress)).show(ui);
        }

        if let Some(progress) = app.bake_progress() {
            cancel_bake |= StatusProgress::new(tr("Baking"), Some(progress)).cancel(tr("Cancel")).show(ui).cancelled;
        } else if let Some(job) = &app.resize {
            StatusProgress::new(tr("Resizing textures"), Some(job.progress.fraction())).show(ui);
        } else if app.gpu.as_ref().is_some_and(|gpu| gpu.cpu_padding_pending()) {
            StatusProgress::new(tr("CPU preparing UV padding"), None).show(ui);
        } else if let Some(progress) = app.gpu.as_ref().and_then(|gpu| gpu.composite_progress(&app.session)) {
            StatusProgress::new(tr("CPU compositing"), Some(progress)).show(ui);
            // The CPU compositor reports progress without waking the window
            ui.ctx().request_repaint();
        } else if app.gpu.as_ref().is_some_and(|gpu| gpu.gpu_composite_pending()) {
            StatusProgress::new(tr("GPU compositing"), None).show(ui);
        } else if let Some(entry) = app.session.log.last() {
            StatusMessage::new(entry.message.clone()).show(ui);
        }
    });

pub fn status_bar(app: &mut SnipeTextureApp, ui: &mut egui::Ui) {
    const PROGRESS_WIDTH_PT: f32 = 160.0;
    const PROGRESS_HEIGHT_PT: f32 = 10.0;
    const PROGRESS_TEXT_SIZE_PT: f32 = 10.0;

    #[cfg(not(target_arch = "wasm32"))]
    if cancel_load {
        app.cancel_load();
        ui.ctx().request_repaint();
    } else if focus_cancel_load && let Some(job) = app.load_job.as_mut() {
        job.cancel_focus_requested = true;
    }
}
