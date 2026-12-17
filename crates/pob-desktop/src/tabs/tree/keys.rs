//! The keys of the focused tree canvas: zoom, reset, pan, and Escape.

use gpui::{App, Context, KeyBinding, Window, actions};

use super::TreeTab;
use super::view::PAN_STEP;

/// Key context of the tree canvas.
pub const TREE_CONTEXT: &str = "TreeCanvas";

actions!(
    tree,
    [
        /// Zoom the tree in one step about the view center.
        ZoomIn,
        /// Zoom the tree out one step about the view center.
        ZoomOut,
        /// Fit the whole tree in the view.
        ResetView,
        /// Move the tree left.
        PanLeft,
        /// Move the tree right.
        PanRight,
        /// Hide the hover marks and the tooltip.
        ClearPointer,
    ]
);

/// Binds the keys of the tree canvas, as the current app: `+`, `=`, and Page Up zoom in; `-`
/// and Page Down zoom out; `0` fits the tree; the left and right arrows pan.
pub fn bind_keys(cx: &mut App) {
    let context = Some(TREE_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("+", ZoomIn, context),
        KeyBinding::new("shift-=", ZoomIn, context),
        KeyBinding::new("=", ZoomIn, context),
        KeyBinding::new("pageup", ZoomIn, context),
        KeyBinding::new("-", ZoomOut, context),
        KeyBinding::new("pagedown", ZoomOut, context),
        KeyBinding::new("0", ResetView, context),
        KeyBinding::new("left", PanLeft, context),
        KeyBinding::new("right", PanRight, context),
        KeyBinding::new("escape", ClearPointer, context),
    ]);
}

impl TreeTab {
    pub(super) fn zoom_in(&mut self, _: &ZoomIn, _: &mut Window, cx: &mut Context<Self>) {
        self.view.zoom_in();
        self.set_hover(None, cx);
    }

    pub(super) fn zoom_out(&mut self, _: &ZoomOut, _: &mut Window, cx: &mut Context<Self>) {
        self.view.zoom_out();
        self.set_hover(None, cx);
    }

    pub(super) fn reset_view(&mut self, _: &ResetView, _: &mut Window, cx: &mut Context<Self>) {
        self.view.reset();
        self.set_hover(None, cx);
    }

    pub(super) fn pan_left(&mut self, _: &PanLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.view.pan(PAN_STEP, 0.0);
        self.set_hover(None, cx);
    }

    pub(super) fn pan_right(&mut self, _: &PanRight, _: &mut Window, cx: &mut Context<Self>) {
        self.view.pan(-PAN_STEP, 0.0);
        self.set_hover(None, cx);
    }

    pub(super) fn clear_pointer(
        &mut self,
        _: &ClearPointer,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_hover(None, cx);
    }
}
