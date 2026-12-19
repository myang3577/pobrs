//! The changes that agents make to the builds of the windows.

use gpui::App;
use pob_session::{ChangeSource, SessionChange, SessionId, Sessions};

use super::WindowSessions;
use crate::app::DesktopApp;

/// Shows each change that an agent makes to the build of a window in that window at once, until
/// the app quits.
pub(super) fn show_agent_changes(sessions: &Sessions, cx: &App) {
    let changes = sessions.changes();
    cx.spawn(async move |cx| {
        while let Ok(change) = changes.recv().await {
            if let SessionChange::Build {
                id,
                source: ChangeSource::Agent { label },
            } = change
            {
                cx.update(|cx| show_in_window(id, label, cx));
            }
        }
    })
    .detach();
}

/// Reads the build of the window of the session `id` again, after the edits in its queue, and
/// shows `label`, what the agent did.
fn show_in_window(id: SessionId, label: String, cx: &mut App) {
    let Some(window) = cx
        .global::<WindowSessions>()
        .windows
        .iter()
        .find_map(|(window, session)| (*session == id).then_some(*window))
    else {
        return;
    };
    let controller = cx
        .windows()
        .into_iter()
        .filter(|handle| handle.window_id() == window)
        .find_map(|handle| handle.downcast::<DesktopApp>())
        .and_then(|handle| handle.read(cx).ok())
        .map(|app| app.session().clone());
    if let Some(controller) = controller {
        controller.update(cx, |controller, cx| controller.show_agent_change(label, cx));
    }
}
