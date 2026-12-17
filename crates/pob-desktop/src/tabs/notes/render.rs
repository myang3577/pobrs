//! The layout of the Notes tab: the description, the colour buttons, and the notes.

use std::cmp::Ordering;

use gpui::{
    Context, DispatchPhase, Focusable, IntoElement, Render, ScrollEvent, Window, canvas, div,
    prelude::*, px, relative, rgb,
};
use pob_workbench::edit::notes::COLOR_BUTTONS;
use rubigo::{Button, Theme};

use super::zoom::Zoom;
use super::{NOTES_CONTEXT, NotesRedo, NotesTab, NotesUndo, ZoomIn, ZoomOut, ZoomReset};
use crate::widgets::form::muted;

/// The text of upstream above the colour buttons.
const DESCRIPTION: [&str; 3] = [
    "You can use Ctrl +/- (or Ctrl+Scroll) to zoom in and out and Ctrl+0 to reset.",
    "This field also supports different colors.  Using the caret symbol (^) followed by a Hex code \
     or a number (0-9) will set the color.",
    "Below are some common color codes PoB uses:",
];
/// Width of a colour button (`8rem`).
const COLOR_BUTTON_WIDTH: f32 = 128.;
/// Colour buttons in each row, as upstream.
const BUTTONS_PER_ROW: usize = 4;
/// Lowest height of the notes (`16rem`).
const MIN_NOTES_HEIGHT: f32 = 256.;

impl NotesTab {
    fn render_toolbar(&self, cx: &Context<Self>) -> impl IntoElement {
        let rows = COLOR_BUTTONS.chunks(BUTTONS_PER_ROW).map(|row| {
            div().flex().gap(px(5.6)).children(row.iter().map(|button| {
                let code = button.code;
                Button::new(button.label, button.label)
                    .w(px(COLOR_BUTTON_WIDTH))
                    .text_color(rgb(button.color))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.color_selection(code, window, cx);
                    }))
            }))
        });
        let toggle = if self.show_codes {
            "Hide Color Codes"
        } else {
            "Show Color Codes"
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(5.6))
            .child(div().flex().flex_col().gap(px(5.6)).children(rows))
            .child(
                Button::new("notes-toggle-codes", toggle)
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_codes(window, cx))),
            )
    }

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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.focus_requested {
            self.focus_requested = false;
            let handle = self.area.read(cx).focus_handle(cx);
            window.defer(cx, move |window, cx| window.focus(&handle, cx));
        }
        let has_build = self.store.read(cx).build().is_some();
        let theme = Theme::get(cx);
        let panel = div()
            .id("notes-tab")
            .text_size(theme.text.size)
            .line_height(relative(theme.text.line_height))
            .flex()
            .flex_1()
            .flex_col()
            .gap(px(12.))
            .p(px(16.))
            .min_h_0()
            .overflow_y_scroll();
        if !has_build {
            return panel.child(muted("Import a build to edit its notes.", cx));
        }
        panel
            .child(div().flex().flex_col().children(DESCRIPTION))
            .child(self.render_toolbar(cx))
            .child(
                div()
                    .debug_selector(|| "notes-text".to_owned())
                    .key_context(NOTES_CONTEXT)
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h(px(MIN_NOTES_HEIGHT))
                    .on_action(cx.listener(|this, _: &NotesUndo, window, cx| {
                        this.step_history(false, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &NotesRedo, window, cx| {
                        this.step_history(true, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.zoom(Zoom::In, cx)))
                    .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.zoom(Zoom::Out, cx)))
                    .on_action(cx.listener(|this, _: &ZoomReset, _, cx| this.zoom(Zoom::Reset, cx)))
                    .child(self.area.clone())
                    .child(Self::wheel_zoom(cx)),
            )
    }
}
