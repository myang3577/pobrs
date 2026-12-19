//! The header label of the last agent change to the build of the window.

use gpui::{App, Entity, IntoElement, div, prelude::*, px};
use rubigo::Theme;

use crate::session::SessionController;

/// The narrowest the label gets, enough for `Agent:` and the start of the label.
const MIN_WIDTH: f32 = 120.;
/// The widest the label gets. A longer label ends in an ellipsis.
const MAX_WIDTH: f32 = 280.;

/// Renders `Agent: <label>` for the last agent change until the next change. It is a flex item of
/// the header row, so it takes its own space and does not cover a control. When the header is
/// narrow, it shrinks with the build name.
pub(super) fn render_agent_activity(
    session: &Entity<SessionController>,
    cx: &App,
) -> Option<impl IntoElement> {
    let label = session.read(cx).agent_activity()?;
    let theme = Theme::get(cx);
    Some(
        div()
            .id("header-agent-activity")
            .debug_selector(|| "header-agent-activity".to_owned())
            .min_w(px(MIN_WIDTH))
            .max_w(px(MAX_WIDTH))
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap()
            .text_size(theme.text.compact)
            .text_color(theme.colors.text_muted)
            .child(format!("Agent: {label}")),
    )
}
