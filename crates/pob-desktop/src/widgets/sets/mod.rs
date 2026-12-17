//! Reusable build set selector widgets, item set tooltips, and shared drag preview helpers.

pub mod item_tooltip;
pub mod selector;

use gpui::{Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};
use rubigo::Theme;

pub use item_tooltip::{item_set_tooltip_lines, render_item_set_tooltip};
pub use selector::BuildSetSelector;

/// Maximum character length accepted by set and loadout name inputs.
pub const MAX_NAME_CHARS: usize = 100;

/// Returns `"Default"` when `title` is blank or whitespace-only.
#[must_use]
pub fn set_title(title: &str) -> &str {
    if title.trim().is_empty() {
        "Default"
    } else {
        title
    }
}

/// Truncates `text` to at most `max_chars` Unicode scalar values, returning `Some` only when it
/// exceeded the limit.
#[must_use]
pub fn clamp_max_chars(text: &str, max_chars: usize) -> Option<String> {
    let mut chars = text.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    chars.next().map(|_| prefix)
}

/// Floating label rendered under the cursor during GPUI drag-and-drop operations.
pub struct DragGhost(pub SharedString);

impl Render for DragGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::get(cx);
        div()
            .px(px(8.))
            .py(px(3.))
            .bg(theme.colors.surface)
            .border_1()
            .border_color(theme.colors.border_strong)
            .text_size(theme.text.compact)
            .text_color(theme.colors.text)
            .child(self.0.clone())
    }
}
