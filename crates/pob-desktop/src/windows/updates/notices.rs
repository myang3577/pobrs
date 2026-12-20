//! The toasts of the updates. A result of an automatic check shows once for each version in a
//! launch; a result of a check by the user always shows. An automatic check that fails shows
//! nothing, and the About dialog shows its error.

use gpui::App;
use rubigo::{ToastAction, Toasts};
use rustc_hash::FxHashSet;
use semver::Version;

use super::super::toast_window;
use super::{AppUpdates, current_version, text};
use crate::dialogs::about::RELEASES_URL;
use crate::install::updater::{UpdateError, UpdateStatus};

/// The kinds of toast that show once for each version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Notice {
    Ready,
    ManualInstall,
}

/// The toasts that showed in this launch.
#[derive(Default)]
pub(super) struct Shown(FxHashSet<(Notice, Version)>);

/// Shows the toast of a check or a download that ended with `status`.
pub(super) fn show_result(status: &UpdateStatus, user_initiated: bool, cx: &mut App) {
    match status {
        UpdateStatus::ReadyToRestart { version, .. } => {
            if first_time(Notice::Ready, version, user_initiated, cx) {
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
            if first_time(Notice::ManualInstall, version, user_initiated, cx) {
                show(
                    text::manual_install_toast(version, reason),
                    Some(open_releases()),
                    cx,
                );
            }
        }
        UpdateStatus::Available { version, .. } if user_initiated => show(
            text::available_toast(version),
            Some(ToastAction::new("Download", |_, cx| super::download(cx))),
            cx,
        ),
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
pub(super) fn show_install_failure(err: &UpdateError, cx: &mut App) {
    show(
        text::failure_toast(&err.to_string()),
        Some(open_releases()),
        cx,
    );
}

/// Shows that the settings file did not take the Automatic Updates setting.
pub(super) fn show_setting_failure(message: &str, cx: &mut App) {
    show(text::setting_failure_toast(message), None, cx);
}

/// Shows that a step that the user started failed.
fn show_failure(message: &str, cx: &mut App) {
    show(text::failure_toast(message), None, cx);
}

/// Records the toast `notice` of `version`, and returns whether it shows: always for a step of the
/// user, else only the first time in this launch.
fn first_time(notice: Notice, version: &Version, user_initiated: bool, cx: &mut App) -> bool {
    let first = cx
        .global_mut::<AppUpdates>()
        .notices
        .0
        .insert((notice, version.clone()));
    first || user_initiated
}

fn open_releases() -> ToastAction {
    ToastAction::new("Open Releases", |_, cx| cx.open_url(RELEASES_URL))
}

/// Shows `message` in the active window of the app, or in its first window.
fn show(message: String, action: Option<ToastAction>, cx: &mut App) {
    let Some(window) = toast_window(cx) else {
        return;
    };
    match action {
        Some(action) => {
            Toasts::add_with_action(window, message, action, cx);
        }
        None => {
            Toasts::add(window, message, cx);
        }
    }
}
