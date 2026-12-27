//! The toasts of the updates. Update ready shows once for each version in a launch, whatever
//! starts it. A check by the user always shows its result (Update available, Up to date, manual
//! install, or error). An automatic check that fails shows nothing, and the About dialog shows
//! its error.

use gpui::App;
use rubigo::{ToastAction, ToastId, Toasts};
use rustc_hash::FxHashSet;
use semver::Version;

use super::super::toast_window;
use super::{AppUpdates, current_version, text};
use crate::dialogs::about::RELEASES_URL;
use crate::install::updater::UpdateStatus;

/// The kinds of toast that show once for each version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Notice {
    Ready,
    ManualInstall,
}

/// The toasts that showed in this launch.
#[derive(Default)]
pub(super) struct Shown {
    notices: FxHashSet<(Notice, Version)>,
    available: Option<ToastId>,
}

/// Hides the "Update available" toast when a download or another check makes its action stale.
pub(super) fn clear_available(cx: &mut App) {
    let Some(id) = cx
        .try_global::<AppUpdates>()
        .and_then(|updates| updates.notices.available)
    else {
        return;
    };
    cx.global_mut::<AppUpdates>().notices.available = None;
    Toasts::remove(id, cx);
}

/// Shows the toast of a check or a download that ended with `status`.
pub(super) fn show_result(status: &UpdateStatus, user_initiated: bool, cx: &mut App) {
    match status {
        UpdateStatus::ReadyToRestart { version, .. } => {
            if record(Notice::Ready, version, cx) {
                show(
                    text::ready_toast(version),
                    Some(ToastAction::new("Restart", |_, cx| {
                        super::restart_to_update(cx);
                    })),
                    cx,
                );
            }
        }
        UpdateStatus::ManualInstallRequired {
            version, reason, ..
        } => {
            if record(Notice::ManualInstall, version, cx) || user_initiated {
                show(
                    text::manual_install_toast(version, reason),
                    Some(open_releases()),
                    cx,
                );
            }
        }
        UpdateStatus::Available { version, .. } if user_initiated => {
            clear_available(cx);
            let id = show(
                text::available_toast(version),
                Some(ToastAction::new("Download", |_, cx| super::download(cx))),
                cx,
            );
            cx.global_mut::<AppUpdates>().notices.available = id;
        }
        UpdateStatus::Idle if user_initiated => {
            if let Some(current) = current_version(cx) {
                show(text::up_to_date_toast(&current), None, cx);
            }
        }
        UpdateStatus::Error {
            message,
            user_initiated: true,
        } => show_failure(message, cx),
        UpdateStatus::Idle
        | UpdateStatus::Checking
        | UpdateStatus::Available { .. }
        | UpdateStatus::Downloading { .. }
        | UpdateStatus::Error { .. } => {}
    }
}

/// Shows that an install failed. The releases page has the installers.
pub(super) fn show_install_failure(message: &str, cx: &mut App) {
    show(text::failure_toast(message), Some(open_releases()), cx);
}

/// Shows that the settings file did not take the Automatic Updates setting.
pub(super) fn show_setting_failure(message: &str, cx: &mut App) {
    show(text::setting_failure_toast(message), None, cx);
}

/// Shows that a step that the user started failed.
fn show_failure(message: &str, cx: &mut App) {
    show(text::failure_toast(message), None, cx);
}

/// Records `notice` for `version`, and returns `true` the first time in this launch. Without a
/// window it records nothing, so that the notice can show later.
fn record(notice: Notice, version: &Version, cx: &mut App) -> bool {
    if toast_window(cx).is_none() {
        return false;
    }
    cx.global_mut::<AppUpdates>()
        .notices
        .notices
        .insert((notice, version.clone()))
}

fn open_releases() -> ToastAction {
    ToastAction::new("Open Releases", |_, cx| cx.open_url(RELEASES_URL))
}

/// Shows `message` in the active window of the app, or in its first window.
fn show(message: String, action: Option<ToastAction>, cx: &mut App) -> Option<ToastId> {
    let window = toast_window(cx)?;
    let id = match action {
        Some(action) => Toasts::add_with_action(window, message, action, cx),
        None => Toasts::add(window, message, cx),
    };
    Some(id)
}
