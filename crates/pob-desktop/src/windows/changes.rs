//! The changes that agents make to the builds of the windows.

use gpui::App;
use pob_build::PreviewStatDelta;
use pob_session::{ChangeSource, SessionChange, SessionId, Sessions};

use super::WindowSessions;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use super::overlay;
use crate::app::DesktopApp;

/// Shows each change that an agent makes to the build of a window in that window at once, until
/// the app quits.
pub(super) fn show_agent_changes(sessions: &Sessions, cx: &App) {
    let changes = sessions.changes();
    cx.spawn(async move |cx| {
        while let Ok(change) = changes.recv().await {
            if let SessionChange::Build {
                id,
                source: ChangeSource::Agent { label, changes },
            } = change
            {
                cx.update(|cx| show_in_window(id, label, changes, cx));
            }
        }
    })
    .detach();
}

/// Refreshes the window of session `id`, records the activity entry, and shows a short toast. When
/// the user sees the documents of the session over the game, that window does it.
fn show_in_window(id: SessionId, label: String, changes: Vec<PreviewStatDelta>, cx: &mut App) {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if overlay::documents::are_over_game(id, cx)
        && let Some(window) = overlay::documents::window_over_game(cx)
    {
        let _ = window.update(cx, |view, window, cx| {
            view.show_agent_change(label, changes, window, cx);
        });
        return;
    }
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if let Some(session) = overlay::documents::own_session(cx)
        && session.read(cx).build_session().id() == id
    {
        session.update(cx, |session, cx| {
            session.show_agent_change(label, changes, cx);
        });
        return;
    }
    let Some(window) = cx
        .global::<WindowSessions>()
        .windows
        .iter()
        .find_map(|(window, session)| (*session == id).then_some(*window))
    else {
        return;
    };
    let handle = cx
        .windows()
        .into_iter()
        .filter(|handle| handle.window_id() == window)
        .find_map(|handle| handle.downcast::<DesktopApp>());
    if let Some(handle) = handle {
        let _ = handle.update(cx, |app, window, cx| {
            app.on_agent_change(label, changes, window, cx);
        });
    }
}
