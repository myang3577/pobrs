//! The error dialog of the window, as upstream `launch:ShowErrMsg`: the error text, Copy, and
//! Dismiss. Enter or Escape dismisses it, and Mod+C copies the crash log.

use gpui::{App, ClipboardItem, Context, IntoElement, KeyDownEvent, Window, div, prelude::*, px};
use rubigo::{Button, Modal, Theme};

use super::DesktopApp;
use crate::windows::crash::{CrashReport, PendingCrashes};

impl DesktopApp {
    /// Shows the next pending report when the window is active and shows none. While no window is
    /// active, any window of the app takes it, but not the overlay, whose window can be hidden.
    pub(super) fn take_crash(&mut self, window: &Window, cx: &mut Context<Self>) {
        let may_take =
            window.is_window_active() || (self.frame.is_window() && cx.active_window().is_none());
        if self.crash.is_some() || !may_take {
            return;
        }
        if let Some(report) = PendingCrashes::take(cx) {
            self.crash = Some(report);
            cx.notify();
        }
    }

    /// The report that the error dialog shows.
    #[must_use]
    pub const fn crash(&self) -> Option<&CrashReport> {
        self.crash.as_ref()
    }

    /// Closes the error dialog, and shows the next pending report.
    pub fn dismiss_crash(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.crash.take().is_some() {
            cx.notify();
        }
        self.take_crash(window, cx);
    }

    /// Copies the crash log of the error dialog. Returns whether the dialog is open.
    pub(super) fn copy_crash(&self, cx: &mut App) -> bool {
        let Some(report) = &self.crash else {
            return false;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(report.log.clone()));
        true
    }

    pub(super) fn render_crash_modal(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let report = self.crash.as_ref()?;
        let theme = Theme::get(cx);
        let dismiss_app = cx.entity().downgrade();
        let key_app = cx.entity().downgrade();
        let button_app = cx.entity().downgrade();
        let log = report.log.clone();
        Some(
            Modal::new("crash-modal", "Error")
                .w(px(640.))
                .close_button(false)
                .on_close(move |window, cx| {
                    let _ = dismiss_app.update(cx, |this, cx| this.dismiss_crash(window, cx));
                })
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "enter" {
                        let _ = key_app.update(cx, |this, cx| this.dismiss_crash(window, cx));
                    }
                })
                .child(div().child(report.consequence()))
                .child(
                    div()
                        .id("crash-message")
                        .max_h(px(240.))
                        .overflow_y_scroll()
                        .p(px(8.))
                        .border_1()
                        .border_color(theme.colors.hairline)
                        .font_family(theme.text.mono_family.clone())
                        .text_size(px(13.))
                        .child(report.message.clone()),
                )
                .when_some(report.log_file.as_ref(), |modal, file| {
                    modal.child(
                        div()
                            .text_size(px(13.))
                            .text_color(theme.colors.text_muted)
                            .child(format!("Crash log: {}", file.display())),
                    )
                })
                .footer(Button::new("crash-copy", "Copy").on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(log.clone()));
                }))
                .footer(
                    Button::new("crash-dismiss", "Dismiss").on_click(move |_, window, cx| {
                        let _ = button_app.update(cx, |this, cx| this.dismiss_crash(window, cx));
                    }),
                ),
        )
    }
}
