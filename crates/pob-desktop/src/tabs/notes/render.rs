//! The layout of the Notes tab: one text column with the toolbar above the notes.

use std::cmp::Ordering;

use gpui::{
    Context, DispatchPhase, IntoElement, Render, ScrollEvent, Window, canvas, div, prelude::*, px,
    relative,
};
use rubigo::Theme;

use super::zoom::Zoom;
use super::{NOTES_CONTEXT, NotesTab, ZoomIn, ZoomOut, ZoomReset};
use crate::widgets::form::muted;

/// Greatest width of the text column, so that a line stays easy to read.
const COLUMN_WIDTH: f32 = 860.;
/// Lowest height of the notes.
const MIN_NOTES_HEIGHT: f32 = 160.;

impl NotesTab {
    /// Ctrl or Cmd and the wheel zoom the notes, before the text area scrolls.
    fn wheel_zoom(cx: &Context<Self>) -> impl IntoElement {
        let tab = cx.weak_entity();
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let tab = tab.clone();
                window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                    let zooms = event.modifiers.control || event.modifiers.platform;
                    if phase != DispatchPhase::Capture
                        || !zooms
                        || !bounds.contains(&event.position)
                    {
                        return;
                    }
                    let delta = event.delta.pixel_delta(window.line_height()).y;
                    let zoom = match delta.partial_cmp(&px(0.)) {
                        Some(Ordering::Greater) => Zoom::In,
                        Some(Ordering::Less) => Zoom::Out,
                        _ => return,
                    };
                    let _ = tab.update(cx, |tab, cx| tab.zoom(zoom, cx));
                    cx.stop_propagation();
                });
            },
        )
        .absolute()
        .inset_0()
    }
}

impl Render for NotesTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_build = self.session.read(cx).build().is_some();
        let theme = Theme::get(cx);
        let page = div()
            .id("notes-tab")
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .flex()
            .flex_1()
            .flex_col()
            .items_center()
            .p(px(16.))
            .min_h_0()
            .overflow_y_scroll();
        if !has_build {
            return page.child(muted("Import a build to edit its notes.", cx));
        }
        let text = div()
            .debug_selector(|| "notes-text".to_owned())
            .key_context(NOTES_CONTEXT)
            .relative()
            .flex()
            .flex_1()
            .min_h(px(MIN_NOTES_HEIGHT))
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.zoom(Zoom::In, cx)))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.zoom(Zoom::Out, cx)))
            .on_action(cx.listener(|this, _: &ZoomReset, _, cx| this.zoom(Zoom::Reset, cx)))
            .child(self.area.clone())
            .child(Self::wheel_zoom(cx));
        page.child(
            div()
                .debug_selector(|| "notes-column".to_owned())
                .flex()
                .flex_1()
                .flex_col()
                .w_full()
                .max_w(px(COLUMN_WIDTH))
                .rounded(theme.border.panel_radius)
                .border(theme.border.width)
                .border_color(theme.colors.hairline)
                .bg(theme.colors.surface)
                .child(self.render_toolbar(cx))
                .child(text)
                .child(self.render_hints(cx)),
        )
    }
}
