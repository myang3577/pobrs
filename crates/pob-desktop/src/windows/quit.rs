//! Quit: each window with unsaved changes asks in turn, and the app quits only when every window
//! agrees. A Cancel in any window stops the quit.

use std::collections::VecDeque;

use gpui::{App, Global, WindowHandle};
use pob_session::settings::ClosePrompt;

use crate::actions::Quit;
use crate::app::DesktopApp;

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
    /// A window shows its prompt. The windows in `remaining` are not asked yet, and `agreed`
    /// holds the prompts that the user answered with Save or Don't Save.
    Asking {
        window: WindowHandle<DesktopApp>,
        remaining: VecDeque<WindowHandle<DesktopApp>>,
        agreed: Vec<ClosePrompt>,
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
    let remaining = cx
        .windows()
        .into_iter()
        .filter_map(|window| window.downcast::<DesktopApp>())
        .collect();
    ask_next(remaining, Vec::new(), cx);
}

/// Asks the windows in `remaining` in turn until one shows its prompt, and quits when all agree.
fn ask_next(
    mut remaining: VecDeque<WindowHandle<DesktopApp>>,
    agreed: Vec<ClosePrompt>,
    cx: &mut App,
) {
    while let Some(window) = remaining.pop_front() {
        // A window that closed in the meantime has nothing to save.
        match window.update(cx, DesktopApp::ask_to_quit) {
            Ok(QuitAnswer::Agrees) | Err(_) => {}
            Ok(QuitAnswer::Asking) => {
                cx.set_global(QuitRequest::Asking {
                    window,
                    remaining,
                    agreed,
                });
                return;
            }
            Ok(QuitAnswer::Refuses) => {
                stop(cx);
                return;
            }
        }
    }
    for prompt in agreed {
        prompt.close(true);
    }
    cx.set_global(QuitRequest::Quitting);
    cx.quit();
}

/// Records that the user answered the quit prompt `prompt` with Save or Don't Save, and asks the
/// next window.
pub(crate) fn agree(prompt: ClosePrompt, cx: &mut App) {
    if !matches!(
        cx.try_global::<QuitRequest>(),
        Some(QuitRequest::Asking { .. })
    ) {
        return;
    }
    if let QuitRequest::Asking {
        remaining,
        mut agreed,
        ..
    } = cx.remove_global::<QuitRequest>()
    {
        agreed.push(prompt);
        ask_next(remaining, agreed, cx);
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
