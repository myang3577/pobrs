//! The search field of every list and long drop-down.

use gpui::{Context, SharedString, Window};

use super::TextInput;

impl TextInput {
    /// Create an empty search field. Its tooltip is the help of the search syntax of
    /// `pob_format::search`, which every search uses.
    pub fn search(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::new(window, cx)
            .placeholder("Search")
            .tooltip(pob_format::search::SYNTAX_HELP)
    }

    /// Show `text` in a tooltip while the pointer is on the field.
    #[must_use]
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }
}
