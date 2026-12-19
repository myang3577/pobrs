use gpui::{App, KeyBinding, Pixels, ScrollHandle, actions, px};

actions!(
    scroll,
    [
        /// Scroll a focused pane up by one viewport.
        ScrollPageUp,
        /// Scroll a focused pane down by one viewport.
        ScrollPageDown,
        /// Scroll a focused pane to its top.
        ScrollToTop,
        /// Scroll a focused pane to its bottom.
        ScrollToBottom,
    ]
);

/// Key context of a pane that [`super::ScrollArea::scroll_keys`] makes focusable.
pub(super) const CONTEXT: &str = "ScrollPane";

pub(in crate::controls) fn bind_keys(cx: &mut App) {
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("pageup", ScrollPageUp, context),
        KeyBinding::new("pagedown", ScrollPageDown, context),
        KeyBinding::new("shift-space", ScrollPageUp, context),
        KeyBinding::new("space", ScrollPageDown, context),
        KeyBinding::new("home", ScrollToTop, context),
        KeyBinding::new("end", ScrollToBottom, context),
    ]);
}

/// A vertical scroll position change of a focused pane.
#[derive(Clone, Copy, Debug)]
pub(super) enum PaneScroll {
    PageUp,
    PageDown,
    Top,
    Bottom,
}

impl PaneScroll {
    /// Applies this change to the vertical offset of `handle`.
    pub(super) fn apply(self, handle: &ScrollHandle) {
        let max = handle.max_offset().y;
        let page = handle.bounds().size.height;
        let position = -handle.offset().y;
        let target: Pixels = match self {
            Self::PageUp => position - page,
            Self::PageDown => position + page,
            Self::Top => px(0.),
            Self::Bottom => max,
        };
        let mut offset = handle.offset();
        offset.y = -target.clamp(px(0.), max);
        handle.set_offset(offset);
    }
}
