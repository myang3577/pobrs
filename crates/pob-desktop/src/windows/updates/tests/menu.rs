//! The update item of the app menu and the About update button follow the state of the updates.

use semver::Version;

use super::super::text::{UpdateCommand, about_button, menu_item};
use crate::install::updater::{ManualInstallReason, UpdateStatus};

fn release() -> Version {
    Version::new(0, 3, 0)
}

const NOTES: &str = "https://github.com/myang3577/pobrs/releases/tag/v0.3.0";

#[test]
fn the_update_item_follows_the_state() {
    let cases = [
        (
            UpdateStatus::Idle,
            "Check for Updates…",
            UpdateCommand::Check,
        ),
        (
            UpdateStatus::Checking,
            "Checking for Updates…",
            UpdateCommand::Wait,
        ),
        (
            UpdateStatus::Available {
                version: release(),
                notes_url: NOTES.to_owned(),
            },
            "Download Update v0.3.0…",
            UpdateCommand::Download,
        ),
        (
            UpdateStatus::Downloading {
                version: release(),
                downloaded: 42,
                total: 100,
            },
            "Downloading Update v0.3.0 (42%)…",
            UpdateCommand::Wait,
        ),
        (
            UpdateStatus::ReadyToRestart {
                version: release(),
                notes_url: NOTES.to_owned(),
            },
            "Restart to Update to v0.3.0",
            UpdateCommand::Restart,
        ),
        (
            UpdateStatus::ManualInstallRequired {
                version: release(),
                notes_url: NOTES.to_owned(),
                reason: ManualInstallReason::Translocated,
            },
            "Download v0.3.0 from GitHub…",
            UpdateCommand::OpenReleases,
        ),
        (
            UpdateStatus::Error {
                message: "offline".to_owned(),
                user_initiated: false,
            },
            "Check for Updates…",
            UpdateCommand::Check,
        ),
    ];
    for (status, label, command) in cases {
        assert_eq!(
            menu_item(&status),
            (label.to_owned(), command),
            "{status:?}"
        );
    }
}

#[test]
fn the_about_button_offers_open_releases_after_an_install_failure() {
    let error = UpdateStatus::Error {
        message: "no shell".to_owned(),
        user_initiated: true,
    };
    assert_eq!(
        about_button(&error, false),
        ("Check for Updates".to_owned(), UpdateCommand::Check)
    );
    assert_eq!(
        about_button(&error, true),
        ("Open Releases".to_owned(), UpdateCommand::OpenReleases)
    );
}

#[cfg(target_os = "macos")]
mod macos {
    use gpui::{Action, OwnedMenuItem, TestAppContext};

    use super::super::super::AppUpdates;
    use super::super::{TestResult, UpdateApp};
    use super::release;
    use crate::actions::{CheckForUpdates, ToggleAutomaticUpdates, UpdateInProgress};
    use crate::install::updater::UpdateStatus;
    use crate::windows::menus;

    #[gpui::test]
    fn the_installed_app_menu_updates_after_a_check_and_a_toggle(cx: &mut TestAppContext) {
        let result = check_app_menu(cx);
        assert!(result.is_ok(), "{result:?}");
    }

    /// The items of the installed app menu after About, until the separator:
    /// (name, action name, checked, disabled).
    fn installed_update_items(cx: &mut TestAppContext) -> Vec<(String, String, bool, bool)> {
        cx.update(|cx| {
            let Some(app_menu) = cx.get_menus().and_then(|menus| menus.into_iter().next()) else {
                return Vec::new();
            };
            app_menu
                .items
                .into_iter()
                .skip(1)
                .map_while(|item| match item {
                    OwnedMenuItem::Action {
                        name,
                        action,
                        checked,
                        disabled,
                        ..
                    } => Some((name, action.name().to_owned(), checked, disabled)),
                    _ => None,
                })
                .collect()
        })
    }

    fn item(
        name: &str,
        action: &dyn Action,
        checked: bool,
        disabled: bool,
    ) -> (String, String, bool, bool) {
        (name.to_owned(), action.name().to_owned(), checked, disabled)
    }

    fn check_app_menu(cx: &mut TestAppContext) -> TestResult {
        let (_app, window) =
            UpdateApp::start("updates_menu", false, |release, _| release.updater(), cx)?;
        cx.run_until_parked();
        assert_eq!(
            installed_update_items(cx),
            [
                item("Check for Updates…", &CheckForUpdates, false, false),
                item("Automatic Updates", &ToggleAutomaticUpdates, false, false),
            ]
        );

        // Manual check updates the installed menu to Download.
        window.cx.dispatch_action(CheckForUpdates);
        window.cx.run_until_parked();
        assert_eq!(
            installed_update_items(cx),
            [
                item(
                    "Download Update v0.3.0…",
                    &crate::actions::DownloadUpdate,
                    false,
                    false
                ),
                item("Automatic Updates", &ToggleAutomaticUpdates, false, false),
            ]
        );

        // Toggling Automatic Updates on downloads the release and updates the installed menu;
        // toggling it off unchecks Automatic Updates while keeping Restart to Update.
        for checked in [true, false] {
            window.cx.dispatch_action(ToggleAutomaticUpdates);
            window.cx.run_until_parked();
            assert_eq!(
                installed_update_items(cx),
                [
                    item(
                        "Restart to Update to v0.3.0",
                        &crate::actions::RestartToUpdate,
                        false,
                        false
                    ),
                    item("Automatic Updates", &ToggleAutomaticUpdates, checked, false),
                ]
            );
        }

        // Progress items use an unhandled action so macOS AppKit keeps them disabled.
        for (status, label) in [
            (UpdateStatus::Checking, "Checking for Updates…"),
            (
                UpdateStatus::Downloading {
                    version: release(),
                    downloaded: 42,
                    total: 100,
                },
                "Downloading Update v0.3.0 (42%)…",
            ),
        ] {
            cx.update(|cx| {
                cx.global_mut::<AppUpdates>().status = status;
                menus::refresh(cx);
            });
            assert_eq!(
                installed_update_items(cx),
                [
                    item(label, &UpdateInProgress, false, true),
                    item("Automatic Updates", &ToggleAutomaticUpdates, false, false),
                ]
            );
            assert!(
                window
                    .cx
                    .update(|window, cx| !window.is_action_available(&UpdateInProgress, cx)),
                "progress action must have no handler"
            );
        }
        Ok(())
    }
}
