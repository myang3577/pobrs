//! Quit: each window with unsaved changes asks in turn, and the app quits only when every window
//! agrees. A Cancel in any window stops the quit. An answer applies only to the build that the
//! window had when the user answered, so a window that changes later asks again.

use gpui::{App, Global, WindowHandle, WindowId};
use pob_session::settings::ClosePrompt;
use rustc_hash::FxHashMap;

use crate::actions::Quit;
use crate::app::DesktopApp;
use crate::session::BuildQuitRevision;

/// Combined revision across every tool in a window so quit approval holds only until any tool
/// in that window changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct QuitRevision {
    pub(crate) builds: BuildQuitRevision,
    pub(crate) atlas: u64,
}

/// How a window answers a quit request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuitAnswer {
    /// The window has no unsaved work, so it can close.
    Agrees,
    /// The window shows the unsaved-changes prompt and answers later.
    Asking,
    /// The window already asks whether to close, so the quit stops.
    Refuses,
}

/// A quit in progress.
enum QuitRequest {
    /// A window shows its prompt. `agreed` holds, for each window that the user answered with
    /// Save or Don't Save, the revision of its build at that time and the prompt.
    Asking {
        window: WindowHandle<DesktopApp>,
        agreed: FxHashMap<WindowId, (QuitRevision, ClosePrompt)>,
    },
    /// Every window agreed, and the app quits.
    Quitting,
}

impl Global for QuitRequest {}

/// Registers the [`Quit`] action, so that `Cmd-Q`, `Ctrl-Q`, and the Quit menu item ask every
/// window regardless of the keyboard focus.
pub(super) fn register(cx: &mut App) {
    // The window that dispatches the action is busy until the dispatch ends, and the quit
    // updates every window.
    cx.on_action(|_: &Quit, cx| cx.defer(request));
}

/// Whether every window agreed to quit, so the app quits.
#[must_use]
pub fn is_quitting(cx: &App) -> bool {
    matches!(cx.try_global::<QuitRequest>(), Some(QuitRequest::Quitting))
}

/// Starts a quit. While a window shows its quit prompt, a second request brings that window to
/// the front instead.
fn request(cx: &mut App) {
    let asked = match cx.try_global::<QuitRequest>() {
        Some(QuitRequest::Quitting) => return,
        Some(QuitRequest::Asking { window, .. }) => Some(*window),
        None => None,
    };
    if let Some(window) = asked {
        let asking = window
            .update(cx, |app, window, _| {
                let asking = app.is_asking_to_quit();
                if asking {
                    window.activate_window();
                }
                asking
            })
            .unwrap_or(false);
        if asking {
            return;
        }
    }
    ask_next(FxHashMap::default(), cx);
}

/// Asks every window in turn until one shows its prompt, and quits when all agree. A window
/// whose build changed after its answer asks again.
fn ask_next(mut agreed: FxHashMap<WindowId, (QuitRevision, ClosePrompt)>, cx: &mut App) {
    for handle in cx.windows() {
        let Some(window) = handle.downcast::<DesktopApp>() else {
            continue;
        };
        let answer = window.update(cx, |app, window, cx| {
            let id = handle.window_id();
            app.commit_party_draft(cx);
            let revision = app.quit_revision(cx);
            if agreed
                .get(&id)
                .is_some_and(|(approved, _)| *approved == revision)
            {
                return QuitAnswer::Agrees;
            }
            agreed.remove(&id);
            app.ask_to_quit(window, cx)
        });
        match answer {
            Ok(QuitAnswer::Agrees) | Err(_) => {}
            Ok(QuitAnswer::Asking) => {
                cx.set_global(QuitRequest::Asking { window, agreed });
                return;
            }
            Ok(QuitAnswer::Refuses) => {
                stop(cx);
                return;
            }
        }
    }
    for (_, prompt) in agreed.into_values() {
        prompt.close(true);
    }
    commit(cx);
}

/// Starts app shutdown after the last window closes or every window agrees to quit.
pub(super) fn commit(cx: &mut App) {
    if is_quitting(cx) {
        return;
    }
    super::stop_launches(cx);
    cx.set_global(QuitRequest::Quitting);
    cx.quit();
}

/// Records that the user answered the quit prompt `prompt` of window `id` with Save or Don't
/// Save, when its build had `revision`, and asks the other windows again.
pub(crate) fn agree(id: WindowId, revision: QuitRevision, prompt: ClosePrompt, cx: &mut App) {
    if !matches!(
        cx.try_global::<QuitRequest>(),
        Some(QuitRequest::Asking { window, .. }) if window.window_id() == id
    ) {
        return;
    }
    if let QuitRequest::Asking { mut agreed, .. } = cx.remove_global::<QuitRequest>() {
        agreed.insert(id, (revision, prompt));
        ask_next(agreed, cx);
    }
}

/// Stops the quit. The windows that agreed still ask before they close.
pub(crate) fn stop(cx: &mut App) {
    if matches!(
        cx.try_global::<QuitRequest>(),
        Some(QuitRequest::Asking { .. })
    ) {
        cx.remove_global::<QuitRequest>();
    }
}
