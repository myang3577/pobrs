//! Restart to Update: the unsaved-changes prompts of every window come first, and the install
//! runs only when every window agrees.

use gpui::TestAppContext;

use super::super::text::{self, UpdateCommand};
use super::{TestResult, UpdateApp, is_quitting, is_ready, open_app_window, update_status};
use crate::actions::{Quit, RestartToUpdate, ToggleAbout};
use crate::install::updater::UpdateStatus;
use crate::windows::updates;

fn start_dirty_restart(
    label: &str,
    cx: &mut TestAppContext,
) -> Result<(UpdateApp, super::AppWindow), Box<dyn std::error::Error>> {
    let (app, mut window) = UpdateApp::start(label, true, |release, _| release.updater(), cx)?;
    cx.run_until_parked();
    assert!(is_ready(cx));
    window.make_dirty("Unsaved");

    window.cx.dispatch_action(RestartToUpdate);
    window.cx.run_until_parked();
    assert!(window.prompt_open(), "the unsaved build asks first");
    assert_eq!(app.installs(), Vec::<Vec<String>>::new());
    assert!(!is_quitting(cx));
    Ok((app, window))
}

#[gpui::test]
fn restart_with_an_unsaved_build_asks_and_cancel_keeps_the_update(cx: &mut TestAppContext) {
    let result = check_cancel(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_cancel(cx: &mut TestAppContext) -> TestResult {
    let (app, mut window) = start_dirty_restart("updates_restart_cancel", cx)?;

    window.cancel();
    assert!(!is_quitting(cx), "Cancel keeps the app running");
    assert!(is_ready(cx), "the update stays ready");
    assert_eq!(app.installs(), Vec::<Vec<String>>::new());
    Ok(())
}

#[gpui::test]
fn quit_during_a_restart_prompt_still_installs_after_dont_save(cx: &mut TestAppContext) {
    let result = check_quit_keeps_restart(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_quit_keeps_restart(cx: &mut TestAppContext) -> TestResult {
    let (app, mut window) = start_dirty_restart("updates_restart_quit", cx)?;

    // Pressing Cmd-Q / Ctrl-Q while the prompt is open must keep the pending restart.
    window.cx.dispatch_action(Quit);
    window.cx.run_until_parked();
    assert!(window.prompt_open());
    assert!(!is_quitting(cx));
    assert_eq!(app.installs(), Vec::<Vec<String>>::new());

    window.discard();
    assert_eq!(app.installs().len(), 1);
    assert!(is_quitting(cx));
    Ok(())
}

#[gpui::test]
fn the_update_installs_only_after_every_window_agrees(cx: &mut TestAppContext) {
    let result = check_every_window_agrees(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_every_window_agrees(cx: &mut TestAppContext) -> TestResult {
    let (app, mut first) = UpdateApp::start(
        "updates_restart_windows",
        true,
        |release, _| release.updater(),
        cx,
    )?;
    let mut second = open_app_window(cx)?;
    cx.run_until_parked();
    assert!(is_ready(cx));
    first.make_dirty("Unsaved");
    second.make_dirty("Unsaved");

    first.cx.dispatch_action(RestartToUpdate);
    cx.run_until_parked();
    assert!(first.prompt_open());
    assert!(!second.prompt_open(), "one prompt at a time");

    first.discard();
    assert!(second.prompt_open());
    assert_eq!(
        app.installs(),
        Vec::<Vec<String>>::new(),
        "the second window did not agree"
    );
    assert!(!is_quitting(cx));

    second.discard();
    let installs = app.installs();
    assert_eq!(installs.len(), 1, "{installs:?}");
    let command = installs.first().map_or(&[][..], Vec::as_slice);
    assert!(
        command
            .first()
            .is_some_and(|program| program.ends_with("pobrs_0.3.0_x64-setup.exe")),
        "{command:?}"
    );
    assert_eq!(
        command.get(1..),
        Some(&["/P", "/R", "/NS"].map(str::to_owned)[..])
    );
    assert!(is_quitting(cx));
    Ok(())
}

#[gpui::test]
fn a_failed_install_shows_open_releases_in_about_and_keeps_the_app_running(
    cx: &mut TestAppContext,
) {
    let result = check_failed_install(cx);
    assert!(result.is_ok(), "{result:?}");
}

fn check_failed_install(cx: &mut TestAppContext) -> TestResult {
    let (_app, mut window) = UpdateApp::start(
        "updates_restart_failed",
        true,
        |release, _| {
            release.launcher.fail = true;
            release.updater()
        },
        cx,
    )?;
    cx.run_until_parked();
    assert!(is_ready(cx));

    window.cx.dispatch_action(ToggleAbout);
    window.cx.dispatch_action(RestartToUpdate);
    window.cx.run_until_parked();
    assert!(!is_quitting(cx), "the app keeps running");
    let status = update_status(cx).ok_or("update status")?;
    assert!(matches!(
        status,
        UpdateStatus::Error {
            user_initiated: true,
            ..
        }
    ));
    let failed = cx.update(|cx| updates::install_failed(cx));
    assert!(failed);
    assert!(text::about_status(&status, false).starts_with("The update failed: "));
    assert_eq!(
        text::about_button(&status, failed),
        ("Open Releases".to_owned(), UpdateCommand::OpenReleases)
    );
    let toasts = window.toasts();
    assert_eq!(toasts.len(), 2, "{toasts:?}");
    assert!(
        toasts
            .last()
            .is_some_and(|toast| toast.starts_with(&text::failure_toast(""))),
        "{toasts:?}"
    );
    Ok(())
}
