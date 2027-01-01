//! Short toasts of [`DesktopApp`]: the notices of the session, and the changes of agents. The
//! session controller records each agent change, and the toast has a `View` action that opens the
//! agent popover.

use std::time::Duration;

use gpui::{App, Context, SharedString, Window};
use pob_build::PreviewStatDelta;
use rubigo::{ToastAction, ToastId, Toasts};

use super::DesktopApp;
use crate::header::HeaderPopover;

/// How long a toast shows.
const TOAST_DURATION: Duration = Duration::from_secs(5);

impl DesktopApp {
    /// Opens the agent popover, unless a dialog is open.
    pub(super) fn open_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_open_modal(cx) {
            self.open_header_popover(HeaderPopover::Agent, window, cx);
        }
    }

    /// Refreshes the build after an agent change, records the activity entry for this window, and
    /// shows a short per-window toast `Agent: <label> · View`.
    pub(crate) fn on_agent_change(
        &mut self,
        label: String,
        changes: Vec<PreviewStatDelta>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = format!("Agent: {label}");
        self.session.update(cx, |controller, cx| {
            controller.show_agent_change(label, changes, cx);
        });
        let app = cx.entity().downgrade();
        let action = ToastAction::new("View", move |window, cx| {
            let _ = app.update(cx, |app, cx| {
                app.open_header_popover(HeaderPopover::Agent, window, cx);
            });
        });
        self.show_toast(message.into(), Some(action), window, cx);
    }

    /// Whether this window tells what happens to its documents. While the user sees them over the
    /// game, only the window there does.
    pub(crate) fn tells_messages(&self, cx: &App) -> bool {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            let id = self.session.read(cx).build_session().id();
            self.frame.is_window() != crate::windows::overlay::documents::are_over_game(id, cx)
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = cx;
            self.frame.is_window()
        }
    }

    /// Shows the notice of the last operation, if it has one.
    pub(super) fn show_notice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.tells_messages(cx) {
            return;
        }
        let notice = self.session.update(cx, |session, _| session.take_notice());
        if let Some(notice) = notice {
            self.show_toast(notice.into(), None, window, cx);
        }
    }

    /// Shows `message` in place of the previous toast.
    fn show_toast(
        &mut self,
        message: SharedString,
        action: Option<ToastAction>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((previous, _)) = self.toast.take() {
            Toasts::remove(previous, cx);
        }
        let window_id = window.window_handle().window_id();
        let id: ToastId = match action {
            Some(action) => Toasts::add_with_action(window_id, message, action, cx),
            None => Toasts::add(window_id, message, cx),
        };
        let dismiss = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TOAST_DURATION).await;
            let _ = this.update(cx, |app, cx| {
                if app.toast.as_ref().is_some_and(|(shown, _)| *shown == id) {
                    app.toast = None;
                }
                Toasts::remove(id, cx);
            });
        });
        self.toast = Some((id, dismiss));
    }
}
