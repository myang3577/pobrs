//! The updates of a packaged app in its windows. [`start`] makes the [`AppUpdates`] global: with
//! automatic updates on, it checks 10 seconds after the launch and every 6 hours, and downloads a
//! newer release in the background. With them off, it uses the network only when the user checks.
//! Restart to Update quits through the unsaved-changes prompts of every window, and only then
//! installs the release (see [`super::quit`]). A development build has no [`AppUpdates`].

mod notices;
#[cfg(test)]
mod tests;
pub mod text;

use std::time::Duration;

use gpui::{App, AppContext, BorrowAppContext, Global, Task};
use semver::Version;

use super::WindowSessions;
use super::quit::{self, QuitPurpose};
use crate::actions::{
    CheckForUpdates, DownloadUpdate, OpenReleases, RestartToUpdate, ToggleAutomaticUpdates,
};
use crate::dialogs::about::RELEASES_URL;
use crate::install::updater::{CheckTrigger, UpdateError, UpdateStatus, Updater};
use text::UpdateCommand;

/// The wait after the launch before the first automatic check, so the check does not compete with
/// the load of the game data and the first frames.
const FIRST_CHECK_DELAY: Duration = Duration::from_secs(10);
/// The wait between two automatic checks.
const CHECK_INTERVAL: Duration = Duration::from_hours(6);
/// How often the windows read the progress of a running check or download.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

/// The updater of the app and the state that the windows show.
pub struct AppUpdates {
    updater: Updater,
    /// The state of the updater when the windows last read it.
    status: UpdateStatus,
    /// Whether a check finished in this launch, so `Idle` means up to date.
    checked: bool,
    /// The versions whose toast showed in this launch.
    notices: notices::Shown,
    /// Reads the progress while a check or a download runs.
    progress: Option<Task<()>>,
    /// The automatic checks.
    _schedule: Task<()>,
}

impl Global for AppUpdates {}

/// Starts the updates of the app with `updater`: it removes the files of older updates, registers
/// the update actions, and starts the automatic checks. Call it after [`super::init`].
pub fn start(updater: Updater, cx: &mut App) {
    let cleanup = updater.clone();
    // A failed removal leaves files that the next launch removes.
    cx.background_spawn(async move { cleanup.remove_old_files() })
        .detach();
    let schedule: Task<()> = cx.spawn(async move |cx| {
        cx.background_executor().timer(FIRST_CHECK_DELAY).await;
        loop {
            cx.update(|cx| {
                if is_automatic(cx) {
                    check(CheckTrigger::Automatic, cx);
                }
            });
            cx.background_executor().timer(CHECK_INTERVAL).await;
        }
    });
    cx.set_global(AppUpdates {
        status: updater.status(),
        updater,
        checked: false,
        notices: notices::Shown::default(),
        progress: None,
        _schedule: schedule,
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

/// Whether the app checks for updates and downloads them without a request: the `auto_update`
/// setting of the user folder.
#[must_use]
pub fn is_automatic(cx: &App) -> bool {
    cx.try_global::<WindowSessions>()
        .is_some_and(|state| state.sessions.auto_update())
}

/// Turns automatic updates on or off and remembers it in the settings file. A failed write
/// shows a toast; the change still applies to this launch.
pub fn set_automatic(enabled: bool, cx: &mut App) {
    let Some(state) = cx.try_global::<WindowSessions>() else {
        return;
    };
    if let Err(err) = state.sessions.set_auto_update(enabled) {
        notices::show_setting_failure(&err.to_string(), cx);
    }
    // The windows and the menus show the setting.
    if cx.has_global::<AppUpdates>() {
        cx.update_global(|_: &mut AppUpdates, _| {});
    }
    super::menus::refresh(cx);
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
/// downloads at once.
pub fn check_now(cx: &mut App) {
    let download = is_automatic(cx);
    check(CheckTrigger::User { download }, cx);
}

/// Downloads the newer release that a check found.
pub fn download(cx: &mut App) {
    run_step(true, Updater::download, cx);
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
/// quit at once. An error shows a toast, and the app keeps running.
pub(super) fn install(cx: &mut App) -> Result<(), UpdateError> {
    let Some(updates) = cx.try_global::<AppUpdates>() else {
        return Err(UpdateError::NotPackaged);
    };
    let result = updates.updater.install();
    if let Err(err) = &result {
        notices::show_install_failure(err, cx);
    }
    sync(cx);
    result
}

fn check(trigger: CheckTrigger, cx: &mut App) {
    let user_initiated = matches!(trigger, CheckTrigger::User { .. });
    run_step(user_initiated, move |updater| updater.check(trigger), cx);
}

/// Runs `step` of the updater in the background and reads its progress until it ends. While a
/// step runs, another one does not start.
fn run_step(
    user_initiated: bool,
    step: impl FnOnce(&Updater) -> UpdateStatus + Send + 'static,
    cx: &mut App,
) {
    let Some(updates) = cx.try_global::<AppUpdates>() else {
        return;
    };
    if updates.progress.is_some() {
        return;
    }
    let runner = updates.updater.clone();
    let work = cx.background_spawn(async move { step(&runner) });
    let progress = cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(PROGRESS_INTERVAL).await;
            cx.update(sync);
        }
    });
    cx.global_mut::<AppUpdates>().progress = Some(progress);
    cx.spawn(async move |cx| {
        let status = work.await;
        cx.update(|cx| finish_step(&status, user_initiated, cx));
    })
    .detach();
}

fn finish_step(status: &UpdateStatus, user_initiated: bool, cx: &mut App) {
    cx.update_global(|updates: &mut AppUpdates, _| {
        updates.progress = None;
        updates.checked |= matches!(status, UpdateStatus::Idle);
        updates.status = updates.updater.status();
    });
    super::menus::refresh(cx);
    notices::show_result(status, user_initiated, cx);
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
}

/// The version of the running app.
fn current_version(cx: &App) -> Option<Version> {
    cx.try_global::<AppUpdates>()
        .map(|updates| updates.updater.current_version().clone())
}
