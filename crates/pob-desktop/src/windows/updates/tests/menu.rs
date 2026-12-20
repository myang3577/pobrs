//! The update item of the app menu follows the state of the updates.

use gpui::TestAppContext;
use semver::Version;

use super::super::text::{UpdateCommand, menu_item};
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

#[cfg(target_os = "macos")]
#[gpui::test]
fn the_app_menu_shows_the_update_item_and_the_setting(cx: &mut TestAppContext) {
    let result = check_app_menu(cx);
    assert!(result.is_ok(), "{result:?}");
}

/// The items of the app menu after About, until the separator: name, checked, disabled.
#[cfg(target_os = "macos")]
fn update_items(cx: &mut TestAppContext) -> Vec<(String, bool, bool)> {
    use gpui::MenuItem;

    cx.update(|cx| {
        let menus = crate::windows::menus::menus(cx);
        let Some(app_menu) = menus.into_iter().next() else {
            return Vec::new();
        };
        app_menu
            .items
            .into_iter()
            .skip(1)
            .map_while(|item| match item {
                MenuItem::Action {
                    name,
                    checked,
                    disabled,
                    ..
                } => Some((name.to_string(), checked, disabled)),
                _ => None,
            })
            .collect()
    })
}

#[cfg(target_os = "macos")]
fn check_app_menu(cx: &mut TestAppContext) -> super::TestResult {
    use super::{UpdateApp, open_app_window, wait_for_first_check};
    use crate::actions::ToggleAutomaticUpdates;

    let _app = UpdateApp::start("updates_menu", true, |release| release.updater(), cx)?;
    let window = open_app_window(cx)?;
    let item = |name: &str, checked: bool, disabled: bool| (name.to_owned(), checked, disabled);
    assert_eq!(
        update_items(cx),
        [
            item("Check for Updates…", false, false),
            item("Automatic Updates", true, false),
        ]
    );

    wait_for_first_check(cx);
    window.cx.dispatch_action(ToggleAutomaticUpdates);
    window.cx.run_until_parked();
    assert_eq!(
        update_items(cx),
        [
            item("Restart to Update to v0.3.0", false, false),
            item("Automatic Updates", false, false),
        ]
    );
    Ok(())
}
