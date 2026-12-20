//! The header label of the last agent change to the build of the window.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Entity, EntityId, IntoElement, Pixels, SharedString, TextRun, Window, canvas, div, font,
    prelude::*, px,
};
use rubigo::Theme;

use crate::session::SessionController;

/// The narrowest the label shows, enough for `Agent:` and the start of the label. In a narrower
/// space, the label hides.
const MIN_WIDTH: Pixels = px(120.);
/// The widest the label gets. A longer label ends in an ellipsis.
const MAX_WIDTH: Pixels = px(280.);
/// The gap of the header row. The label holds the gap after it, so a hidden label leaves no gap.
const GAP: Pixels = px(8.);

/// The width that the header row gave the label in the last frame.
#[derive(Clone, Default)]
pub(super) struct AgentSlot(Rc<Cell<Pixels>>);

impl AgentSlot {
    /// Measures the slot after layout. When the label must show or hide, `header` draws again.
    fn measure(&self, min_width: Pixels, header: EntityId) -> impl IntoElement {
        let width = Rc::clone(&self.0);
        canvas(
            move |bounds, _, cx| {
                let shown = |width: Pixels| width >= min_width;
                if shown(width.replace(bounds.size.width)) != shown(bounds.size.width) {
                    cx.notify(header);
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full()
    }
}

/// Renders `Agent: <label>` for the last agent change until the next change. It takes only the
/// space that the other header controls leave, up to the width of the label: it shrinks first,
/// hides when it has less than [`MIN_WIDTH`], and never makes the build name end in an ellipsis.
pub(super) fn render_agent_activity(
    session: &Entity<SessionController>,
    slot: &AgentSlot,
    header: EntityId,
    window: &Window,
    cx: &App,
) -> Option<impl IntoElement> {
    let label: SharedString = format!("Agent: {}", session.read(cx).agent_activity()?).into();
    let theme = Theme::get(cx);
    let run = TextRun {
        len: label.len(),
        font: font(theme.text.family.clone()),
        color: theme.colors.text_muted,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let text_width = window
        .text_system()
        .shape_line(label.clone(), theme.text.compact, &[run], None)
        .width
        .ceil();
    let max_width = text_width.min(MAX_WIDTH) + GAP;
    let min_width = max_width.min(MIN_WIDTH + GAP);
    let shown = slot.0.get() >= min_width;
    Some(
        div()
            .id("header-agent-slot")
            .debug_selector(|| "header-agent-slot".to_owned())
            .relative()
            .mr(-GAP)
            .flex_basis(px(0.))
            .flex_grow(1.)
            .min_w_0()
            .max_w(max_width)
            .overflow_hidden()
            .child(slot.measure(min_width, header))
            .when(shown, |slot| {
                slot.child(
                    div()
                        .id("header-agent-activity")
                        .debug_selector(|| "header-agent-activity".to_owned())
                        .mr(GAP)
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_size(theme.text.compact)
                        .text_color(theme.colors.text_muted)
                        .child(label),
                )
            }),
    )
}
