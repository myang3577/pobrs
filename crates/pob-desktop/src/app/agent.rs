//! Agent change handling in [`DesktopApp`]: records activity in the session controller and shows
//! a short per-window toast whose `View` action opens the Agent tab.

use std::time::Duration;

use gpui::{Context, Window};
use pob_build::PreviewStatDelta;
use rubigo::{ToastAction, Toasts};

use super::DesktopApp;
use crate::rail::ToolId;
use crate::tabs::TabId;

/// Auto-dismiss duration for the short per-window agent change toast.
const AGENT_TOAST_DURATION: Duration = Duration::from_secs(5);

impl DesktopApp {
    /// Refreshes the build after an agent change, records the activity entry for this window, and
    /// shows a short per-window toast `Agent: <label> · View`.
    pub(crate) fn on_agent_change(
        &mut self,
        label: String,
        changes: Vec<PreviewStatDelta>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let toast_message = format!("Agent: {label}");
        self.session.update(cx, |controller, cx| {
            controller.show_agent_change(label, changes, cx);
        });

        if let Some((previous, _)) = self.agent_toast.take() {
            Toasts::remove(previous, cx);
        }

        let app_weak = cx.entity().downgrade();
        let action = ToastAction::new("View", move |window, cx| {
            let _ = app_weak.update(cx, |app, cx| {
                app.select_tool(ToolId::Builds, window, cx);
                app.select_tab(TabId::Agent, cx);
            });
        });
        let window_id = window.window_handle().window_id();
        let id = Toasts::add_with_action(window_id, toast_message, action, cx);
        let dismiss = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(AGENT_TOAST_DURATION).await;
            let _ = this.update(cx, |app, cx| {
                if app.agent_toast.as_ref().is_some_and(|(cur, _)| *cur == id) {
                    app.agent_toast = None;
                }
                Toasts::remove(id, cx);
            });
        });
        self.agent_toast = Some((id, dismiss));
    }
}
