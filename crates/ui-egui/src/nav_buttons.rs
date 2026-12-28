//! Orbit, pan and zoom buttons in the corner of the 3D and 2D views. Pressing one with the primary button (mouse or pen tip) and
//! dragging moves the view like the mouse shortcuts do, without painting, so a pen and tablet can navigate without a keyboard or wheel.

use crate::SnipeTextureApp;
use crate::i18n::tr;
pub use crate::nav_button::NavButton;
pub use crate::nav_view::NavView;
use crate::viewport::DRAG_ZOOM_PER_POINT;
use craft::behavior::canvas::zoom;
use craft::behavior::kurbo::Size;
use craft::behavior::{CanvasView, GesturePhase};
use craft::ui::canvas_controls::{NavColumn, NavColumnButton, NavColumnOutput, NavDrag};
use craft::ui::layout::Placed;

/// The 2D zoom a drag changes per point, as an exponent: four wheel steps of 0.002 per point, a gesture speed. The
/// exponential keeps a long drag down from turning the zoom's sign.
const UV_DRAG_ZOOM_PER_POINT: f32 = 0.008;

/// Distance from the view's top edge to the first button: below the row of pickers that sits at the top centre, so the two never overlap
const TOP_OFFSET: f32 = 40.0;

/// Room kept below the column for the 2D view's axis gizmo (bottom right) and the view's own corner
const BOTTOM_ROOM: f32 = 64.0;

/// Narrowest a view may be and still show the column
const MIN_VIEW_WIDTH: f32 = BUTTON_SIZE + 2.0 * EDGE_MARGIN + 20.0;

/// The 2D zoom a drag changes per point, as a multiple of the wheel's (the 3D drag zoom is also a few times its wheel's)
const UV_DRAG_ZOOM_PER_WHEEL: f32 = 4.0;

/// The column of buttons in the top right corner of a view of `rect`; `None` when the view is too small to hold it without covering other things
fn strip_rect(rect: Rect, view: NavView) -> Option<Rect> {
    let count = view.buttons().len() as f32;
    let size = vec2(BUTTON_SIZE, count * BUTTON_SIZE + (count - 1.0) * BUTTON_GAP);
    let fits = rect.width() >= MIN_VIEW_WIDTH && rect.height() >= TOP_OFFSET + size.y + BOTTOM_ROOM;
    fits.then(|| Rect::from_min_size(pos2(rect.right() - EDGE_MARGIN - BUTTON_SIZE, rect.top() + TOP_OFFSET), size))
}

/// Where `button` sits in a view of `rect`; `None` when the view has no such button or is too small
pub fn button_rect(rect: Rect, view: NavView, button: NavButton) -> Option<Rect> {
    let index = view.buttons().iter().position(|candidate| *candidate == button)?;
    let strip = strip_rect(rect, view)?;
    Some(Rect::from_min_size(strip.min + vec2(0.0, index as f32 * (BUTTON_SIZE + BUTTON_GAP)), vec2(BUTTON_SIZE, BUTTON_SIZE)))
}

/// Whether `point` is over the shown buttons of a view of `rect`
pub(crate) fn covers(app: &SnipeTextureApp, rect: Rect, view: NavView, point: egui::Pos2) -> bool {
    app.ui.nav_buttons && strip_rect(rect, view).is_some_and(|strip| strip.expand(BUTTON_GAP).contains(point))
}

/// Draws the buttons over the view `rect` and applies a drag on one to the view's camera
pub(crate) fn show(app: &mut SnipeTextureApp, ui: &Ui, rect: Rect, view: NavView) {
    if !app.ui.nav_buttons {
        return None;
    }
    // Owned: `Placed` keeps the column past this function
    let (zoom_axis, invert_zoom) = (app.ui.prefs.zoom_axis, view == NavView::Scene && app.ui.prefs.zoom_inverse);
    let buttons: Vec<NavColumnButton> =
        view.buttons().iter().map(|button| NavColumnButton::new(button.icon(), tr(button.tooltip(zoom_axis, invert_zoom)))).collect();
    Some(Placed::with_output(("nav_buttons", view), NavColumn::new(tr("Navigation"), buttons), out))
}

/// Moves the view by a pass's drag on `button`, at the speeds and in the directions of the mouse shortcuts. `canvas` is
/// the 2D pane's view; the 3D pane has none and moves the session camera. The pass that begins the drag moves the
/// view by its own movement too, as the views' own drags do; a release or cancel moves nothing.
pub(crate) fn apply(app: &mut TextureCraftApp, view: NavView, button: NavButton, drag: NavDrag, canvas: Option<&mut CanvasView>, pixels_per_point: f32) {
    if !matches!(drag.phase, GesturePhase::Begin | GesturePhase::Update) || drag.delta == egui::Vec2::ZERO {
        return;
    }
    let delta = drag.delta;
    match (view, button, canvas) {
        (NavView::Scene, NavButton::Orbit, _) => crate::viewport::orbit(app, delta),
        (NavView::Scene, NavButton::Pan, _) => {
            let height = app.viewport_rect.height();
            app.session.camera.pan(delta.x / height, delta.y / height);
        }
    });
}

/// Moves the view by a drag of `delta` points on `button`, at the speeds and in the directions of the mouse shortcuts
fn apply(app: &mut SnipeTextureApp, rect: Rect, view: NavView, button: NavButton, delta: Vec2) {
    let size = rect.size();
    match (view, button) {
        (NavView::Scene, NavButton::Orbit) => crate::viewport::orbit(app, delta),
        (NavView::Scene, NavButton::Pan) => app.session.camera.pan(delta.x / size.y, delta.y / size.y),
        (NavView::Scene, NavButton::Zoom) => app.session.camera.zoom(-delta.y * DRAG_ZOOM_PER_POINT * app.ui.prefs.drag_zoom_scale()),
        (NavView::Uv, NavButton::Pan) => {
            app.ui.uv_pan[0] += delta.x / size.x * 2.0;
            app.ui.uv_pan[1] -= delta.y / size.y * 2.0;
        }
        // The texture follows the pointer
        (NavView::Uv, NavButton::Pan, Some(canvas)) => canvas.center -= canvas.unmap_vec(delta),
        (NavView::Uv, NavButton::Zoom, Some(canvas)) => {
            let atlas = app.session.doc.project.texture_sets.get(app.session.ts()).map_or((1, 1), |set| set.size());
            let scheme = crate::uv_view::uv_zoom_scheme(atlas, canvas.rect, pixels_per_point);
            let factor = f64::from((app.ui.prefs.zoom_axis.zoom_in_points(delta) * UV_DRAG_ZOOM_PER_POINT).exp());
            let size = Size::new(f64::from(atlas.0), f64::from(atlas.1));
            let device = scheme.clamp(zoom::device(canvas, pixels_per_point) * factor, size);
            // About the view's centre: the wheel zooms about the cursor, which is on the button here
            let centre = canvas.rect.center();
            zoom::about(canvas, centre, device, false, pixels_per_point);
        }
        (NavView::Uv, _, _) => {}
    }
}
