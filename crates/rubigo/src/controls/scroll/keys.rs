use gpui::{Keystroke, Pixels, ScrollHandle, px};

/// A vertical scroll position change of a focused pane.
#[derive(Clone, Copy, Debug)]
pub(super) enum PaneScroll {
    PageUp,
    PageDown,
    Top,
    Bottom,
}

impl PaneScroll {
    /// Returns the change for `keystroke`. Space and Shift+Space scroll only when the pane itself
    /// has focus, because a focused control in the pane uses them.
    pub(super) fn for_key(keystroke: &Keystroke, pane_focused: bool) -> Option<Self> {
        let modifiers = keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
            return None;
        }
        match (keystroke.key.as_str(), modifiers.shift) {
            ("pageup", false) => Some(Self::PageUp),
            ("pagedown", false) => Some(Self::PageDown),
            ("home", false) => Some(Self::Top),
            ("end", false) => Some(Self::Bottom),
            ("space", true) if pane_focused => Some(Self::PageUp),
            ("space", false) if pane_focused => Some(Self::PageDown),
            _ => None,
        }
    }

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
