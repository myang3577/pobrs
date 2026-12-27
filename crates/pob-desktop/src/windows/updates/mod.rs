//! The updates of a packaged app in its windows. [`start`] makes the [`AppUpdates`] global:
//! it removes old update files at startup, and with automatic updates on it checks once at launch
//! right after cleanup, and at each Open pobrs in the tray menu, and downloads a newer release in
//! the background. With them off, it uses the network only when the user checks. Restart to Update
//! quits through the unsaved-changes prompts of every window, and only then installs the release
//! (see [`super::quit`]). A development build has no [`AppUpdates`].

mod notices;
#[cfg(test)]
mod tests;
pub mod text;

use std::time::Duration;

use gpui::{App, AppContext, BorrowAppContext, Global, Task};
use pob_session::Sessions;
use semver::Version;

use super::quit::{self, QuitPurpose};
use super::{WindowSessions, with_window};
use crate::actions::{
    CheckForUpdates, DownloadUpdate, OpenReleases, RestartToUpdate, ToggleAutomaticUpdates,
};
use crate::dialogs::about::RELEASES_URL;
use crate::install::updater::{CheckTrigger, UpdateError, UpdateStatus, Updater};
use text::UpdateCommand;

/// How often the windows read the progress of a running check or download.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

/// The updater of the app and the state that the windows show.
pub struct AppUpdates {
    updater: Updater,
    /// The state of the updater when the windows last read it.
    status: UpdateStatus,
    /// Whether a check finished in this launch, so `Idle` means up to date.
    checked: bool,
    /// Whether the last error came from a failed install, so About offers Open Releases.
    install_failed: bool,
    /// The toasts that show, and the versions whose toast showed in this launch.
    notices: notices::Shown,
    /// Whether the user started the running step, or checked while it runs, so a window shows its
    /// progress and its result.
    followed: bool,
    /// Reads the progress while a check or a download runs.
    progress: Option<Task<()>>,
    /// Startup cleanup when manual mode did not chain a launch check after it.
    cleanup: Option<Task<()>>,
}

impl Global for AppUpdates {}

/// Starts the updates of the app with `updater`: it removes the files of older updates, registers
/// the update actions, and in automatic mode checks once right after cleanup. Call it after
/// [`super::init`].
pub fn start(updater: Updater, cx: &mut App) {
    let sessions = cx
        .try_global::<WindowSessions>()
        .map(|state| state.sessions.clone());
    let auto = sessions.as_ref().is_some_and(Sessions::auto_update);
    let cleanup = if auto {
        None
    } else {
        let cleaner = updater.clone();
        // A failed removal leaves files that the next launch removes.
        Some(cx.background_spawn(async move {
            let _ = cleaner.remove_old_files();
        }))
    };
    cx.set_global(AppUpdates {
        status: updater.status(),
        updater,
        checked: false,
        install_failed: false,
        notices: notices::Shown::default(),
        followed: false,
        progress: None,
        cleanup,
    });
    cx.on_action(|_: &CheckForUpdates, cx| check_now(cx));
    cx.on_action(|_: &DownloadUpdate, cx| download(cx));
    cx.on_action(|_: &RestartToUpdate, cx| restart_to_update(cx));
    cx.on_action(|_: &OpenReleases, cx| cx.open_url(RELEASES_URL));
    cx.on_action(|_: &ToggleAutomaticUpdates, cx| {
        let enabled = !is_automatic(cx);
        set_automatic(enabled, cx);
    });
    super::menus::refresh(cx);
    if let Some(sessions) = sessions.filter(|_| auto) {
        // Run cleanup first, then the launch check, in one background task so they never race
        // for the update lock; a cleanup failure must not stop the check.
        run_step(
            false,
            move |updater| {
                let _ = updater.remove_old_files();
                sessions
                    .auto_update()
                    .then(|| updater.check(CheckTrigger::Automatic, || sessions.auto_update()))
            },
            cx,
        );
    }
}

/// The state of the updates, or `None` in a development build.
#[must_use]
pub fn status(cx: &App) -> Option<UpdateStatus> {
    cx.try_global::<AppUpdates>()
        .map(|updates| updates.status.clone())
}

/// Whether a check finished in this launch.
#[must_use]
pub fn has_checked(cx: &App) -> bool {
    cx.try_global::<AppUpdates>()
        .is_some_and(|updates| updates.checked)
}

/// Whether the last update error came from a failed install.
#[must_use]
pub fn install_failed(cx: &App) -> bool {
    cx.try_global::<AppUpdates>()
        .is_some_and(|updates| updates.install_failed)
}

/// Whether the app checks for updates and downloads them without a request: the `auto_update`
/// setting of the user folder.
#[must_use]
pub fn is_automatic(cx: &App) -> bool {
    cx.try_global::<WindowSessions>()
        .is_some_and(|state| state.sessions.auto_update())
}

/// Turns automatic updates on or off and remembers it in the settings file. A failed write
/// shows a toast; the change still applies to this launch. Turning it on starts an automatic
/// check at once; turning it off does not cancel a running download.
pub fn set_automatic(enabled: bool, cx: &mut App) {
    let Some(state) = cx.try_global::<WindowSessions>() else {
        return;
    };
    if let Err(err) = state.sessions.set_auto_update(enabled) {
        let message = err.to_string();
        with_window(move |cx| notices::show_setting_failure(&message, cx), cx);
    }
    // The windows and the menus show the setting.
    if cx.has_global::<AppUpdates>() {
        cx.update_global(|_: &mut AppUpdates, _| {});
    }
    super::menus::refresh(cx);
    if enabled {
        check(CheckTrigger::Automatic, cx);
    }
}

/// Runs `command`, the command of an update menu item or button.
pub fn run(command: UpdateCommand, cx: &mut App) {
    match command {
        UpdateCommand::Check => check_now(cx),
        UpdateCommand::Download => download(cx),
        UpdateCommand::Restart => restart_to_update(cx),
        UpdateCommand::OpenReleases => cx.open_url(RELEASES_URL),
        UpdateCommand::Wait => {}
    }
}

/// Checks for a newer release because the user asked. With automatic updates on, a newer release
/// downloads at once. A window shows the progress of the download and the result.
pub fn check_now(cx: &mut App) {
    with_window(|cx| check(CheckTrigger::User, cx), cx);
}

/// Checks for a newer release with automatic updates on. With them off, it does nothing.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(super) fn check_automatically(cx: &mut App) {
    if is_automatic(cx) {
        check(CheckTrigger::Automatic, cx);
    }
}

/// Downloads the newer release that a check found. Ignored unless a release is `Available`. A
/// window shows the progress and the result.
pub fn download(cx: &mut App) {
    if !matches!(status(cx), Some(UpdateStatus::Available { .. })) {
        return;
    }
    with_window(
        |cx| run_step(true, |updater| Some(updater.download()), cx),
        cx,
    );
}

/// Quits through the unsaved-changes prompts of every window, then installs the downloaded
/// release. A Cancel keeps the app running and the release ready.
pub fn restart_to_update(cx: &mut App) {
    if !matches!(status(cx), Some(UpdateStatus::ReadyToRestart { .. })) {
        return;
    }
    // The quit updates every window, and the window that sends the request is busy until the
    // dispatch ends.
    cx.defer(|cx| quit::request(QuitPurpose::RestartToUpdate, cx));
}

/// Installs the downloaded release after every window agreed to quit. After `Ok` the app must
/// quit at once. An error shows a toast, updates About's row, and keeps the app running.
pub(super) fn install(cx: &mut App) -> Result<(), UpdateError> {
    let Some(updates) = cx.try_global::<AppUpdates>() else {
        return Err(UpdateError::NotPackaged);
    };
    let result = updates.updater.install();
    if let Err(err) = &result {
        cx.update_global(|updates: &mut AppUpdates, _| updates.install_failed = true);
        let message = err.to_string();
        with_window(move |cx| notices::show_install_failure(&message, cx), cx);
    }
    sync(cx);
    result
}

fn check(trigger: CheckTrigger, cx: &mut App) {
    let Some(sessions) = cx
        .try_global::<WindowSessions>()
        .map(|state| state.sessions.clone())
    else {
        return;
    };
    let user_initiated = trigger == CheckTrigger::User;
    run_step(
        user_initiated,
        move |updater| Some(updater.check(trigger, || sessions.auto_update())),
        cx,
    );
}

/// Runs `step` of the updater in the background and reads its progress until it ends. While a
/// step runs, another one does not start, and a request of the user follows the running one.
fn run_step(
    user_initiated: bool,
    step: impl FnOnce(&Updater) -> Option<UpdateStatus> + Send + 'static,
    cx: &mut App,
) {
    let Some(updates) = cx.try_global::<AppUpdates>() else {
        return;
    };
    if updates.progress.is_some() {
        if user_initiated {
            cx.global_mut::<AppUpdates>().followed = true;
            // The user can have hidden the toast of the progress.
            notices::clear_step(cx);
            show_progress(cx);
        }
        return;
    }
    let runner = updates.updater.clone();
    notices::clear_step(cx);
    let cleanup = cx.global_mut::<AppUpdates>().cleanup.take();
    let progress = cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(PROGRESS_INTERVAL).await;
            cx.update(sync);
        }
    });
    cx.update_global(|updates: &mut AppUpdates, _| {
        updates.install_failed = false;
        updates.followed = user_initiated;
        updates.progress = Some(progress);
    });
    cx.spawn(async move |cx| {
        if let Some(cleanup) = cleanup {
            cleanup.await;
        }
        let status = cx.background_spawn(async move { step(&runner) }).await;
        cx.update(|cx| finish_step(status, cx));
    })
    .detach();
}

fn finish_step(status: Option<UpdateStatus>, cx: &mut App) {
    let followed = cx.update_global(|updates: &mut AppUpdates, _| {
        updates.progress = None;
        if let Some(status) = &status {
            updates.checked |= matches!(status, UpdateStatus::Idle);
        }
        updates.status = updates.updater.status();
        std::mem::take(&mut updates.followed)
    });
    super::menus::refresh(cx);
    notices::clear_step(cx);
    let Some(status) = status else {
        return;
    };
    let show = move |cx: &mut App| notices::show_result(&status, followed, cx);
    if followed {
        // The user can close the last window while the step runs.
        with_window(show, cx);
    } else {
        show(cx);
    }
}

/// Reads the state of the updater and shows a change in the windows, and in the menus when the
/// label of the menu item changed.
fn sync(cx: &mut App) {
    let Some(updates) = cx.try_global::<AppUpdates>() else {
        return;
    };
    let status = updates.updater.status();
    if status == updates.status {
        return;
    }
    let menu_changed = text::menu_item(&status) != text::menu_item(&updates.status);
    cx.update_global(|updates: &mut AppUpdates, _| updates.status = status);
    if menu_changed {
        super::menus::refresh(cx);
    }
    show_progress(cx);
}

/// Shows the progress of a download that the user follows. A download that starts by itself shows
/// only in the About dialog and the app menu.
fn show_progress(cx: &mut App) {
    let status = cx
        .try_global::<AppUpdates>()
        .filter(|updates| updates.followed)
        .map(|updates| updates.status.clone());
    if let Some(status) = status {
        notices::show_progress(&status, cx);
    }
}

/// The version of the running app.
fn current_version(cx: &App) -> Option<Version> {
    cx.try_global::<AppUpdates>()
        .map(|updates| updates.updater.current_version().clone())
}
