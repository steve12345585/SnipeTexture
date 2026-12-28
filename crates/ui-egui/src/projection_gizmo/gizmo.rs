use std::fmt::Debug;
use std::hash::Hash;

use craft::behavior::{CursorIcon, HitPriority, HitShape};
use craft::keymap::Mods;
use craft::ui::canvas::CanvasSpace;
use craft::ui::primitives::Draw;
use craft::ui::style::{StateSet, StyleCx};
use egui::Pos2;
use serde_json::Value;

use crate::SnipeTextureApp;

/// A projection gizmo whose handles a drag edits: the handles are parts of the canvas's arena, so a press on one is
/// the gizmo's and never the tool's
// PLAN: the contract bound is `Clone + Send + 'static`; the start of a drag lives in a framework memory slot, which
// takes only `Send + Sync` values, so `Sync` is added (both gizmos are plain data)
pub(crate) trait Gizmo: Clone + Send + Sync + 'static {
    /// What a drag on one of its handles does
    type Grab: Copy + Eq + Hash + Debug + Send + Sync + 'static;

    /// The gizmo of the selected fill's projection on the canvas `space` shows
    fn of(app: &SnipeTextureApp, space: &CanvasSpace) -> Option<Self>;

    /// Its handles in screen points: what a press on each grabs, where it is hit and its rank against the others
    fn handles(&self) -> Vec<(Self::Grab, HitShape, HitPriority)>;

    /// Whether `other` shows the same projection: a drag goes on only while the projection it began on shows
    fn same_projection(&self, other: &Self) -> bool;

    /// The command and params a drag of `grab` from `from` to `to` runs
    fn edit(&self, app: &SnipeTextureApp, rect: Rect, grab: Self::Grab, from: Pos2, to: Pos2) -> Option<(&'static str, Value)>;

    /// As [`Gizmo::edit`], the drag snapping to the tool bar's steps while `snapping` (a gizmo with none ignores it)
    fn edit_with_snap(&self, app: &SnipeTextureApp, rect: Rect, grab: Self::Grab, from: Pos2, to: Pos2, _snapping: bool) -> Option<(&'static str, Value)> {
        self.edit(app, rect, grab, from, to)
    }

    /// The cursor over `grab`, or dragging it
    fn cursor(&self, grab: Self::Grab, dragging: bool) -> CursorIcon;

    /// Paints the gizmo, each handle in `state_of` its grab: the arena's own hover and press of that handle's part
    fn paint(&self, draw: &Draw<'_>, style: &StyleCx<'_>, state_of: impl Fn(Self::Grab) -> StateSet);
}
