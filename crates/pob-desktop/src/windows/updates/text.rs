//! The words of the update controls: the app menu item, the About dialog row, and the toasts.

use semver::Version;

use crate::install::updater::UpdateStatus;

/// What the update item of the app menu, or the button of the About dialog, does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateCommand {
    /// Check for a newer release.
    Check,
    /// Download the newer release.
    Download,
    /// Quit and install the downloaded release.
    Restart,
    /// Open the releases page, because pobrs cannot install the release itself.
    OpenReleases,
    /// Nothing while a check or a download runs.
    Wait,
}

/// The app menu item of `status`: its label and its command.
#[must_use]
pub fn menu_item(status: &UpdateStatus) -> (String, UpdateCommand) {
    match status {
        UpdateStatus::Idle | UpdateStatus::Error { .. } => {
            ("Check for Updates…".to_owned(), UpdateCommand::Check)
        }
        UpdateStatus::Checking => ("Checking for Updates…".to_owned(), UpdateCommand::Wait),
        UpdateStatus::Available { version, .. } => (
            format!("Download Update v{version}…"),
            UpdateCommand::Download,
        ),
        UpdateStatus::Downloading {
            version,
            downloaded,
            total,
        } => (
            format!(
                "Downloading Update v{version} ({}%)…",
                percent(*downloaded, *total)
            ),
            UpdateCommand::Wait,
        ),
        UpdateStatus::ReadyToRestart { version, .. } => (
            format!("Restart to Update to v{version}"),
            UpdateCommand::Restart,
        ),
        UpdateStatus::ManualInstallRequired { version, .. } => (
            format!("Download v{version} from GitHub…"),
            UpdateCommand::OpenReleases,
        ),
    }
}

/// The status line of the About dialog. `checked` tells whether a check ran in this launch.
#[must_use]
pub fn about_status(status: &UpdateStatus, checked: bool) -> String {
    match status {
        UpdateStatus::Idle if checked => "pobrs is up to date.".to_owned(),
        UpdateStatus::Idle => "Haven't checked for updates yet.".to_owned(),
        UpdateStatus::Checking => "Checking for updates…".to_owned(),
        UpdateStatus::Available { version, .. } => format!("v{version} is available."),
        UpdateStatus::Downloading {
            version,
            downloaded,
            total,
        } if downloaded >= total => format!("Getting v{version} ready…"),
        UpdateStatus::Downloading {
            version,
            downloaded,
            total,
        } => format!(
            "Downloading v{version} ({} / {} MB)…",
            megabytes(*downloaded),
            megabytes(*total)
        ),
        UpdateStatus::ReadyToRestart { version, .. } => {
            format!("v{version} is ready to install.")
        }
        UpdateStatus::ManualInstallRequired {
            version, reason, ..
        } => format!("v{version} is available, but {reason}."),
        UpdateStatus::Error { message, .. } => format!("Update failed: {message}"),
    }
}

/// The primary button of the About dialog: its label and its command. After a failed install,
/// the About backdrop blocks the toast, so About offers Open Releases directly.
#[must_use]
pub fn about_button(status: &UpdateStatus, install_failed: bool) -> (String, UpdateCommand) {
    match status {
        UpdateStatus::Error { .. } if install_failed => {
            ("Open Releases".to_owned(), UpdateCommand::OpenReleases)
        }
        UpdateStatus::Idle | UpdateStatus::Error { .. } | UpdateStatus::Checking => {
            ("Check for Updates".to_owned(), command(status))
        }
        UpdateStatus::Available { version, .. } | UpdateStatus::Downloading { version, .. } => {
            (format!("Download v{version}"), command(status))
        }
        UpdateStatus::ReadyToRestart { .. } => ("Restart to Update".to_owned(), command(status)),
        UpdateStatus::ManualInstallRequired { .. } => ("Open Releases".to_owned(), command(status)),
    }
}

fn command(status: &UpdateStatus) -> UpdateCommand {
    menu_item(status).1
}

/// The toast of a downloaded release.
#[must_use]
pub fn ready_toast(version: &Version) -> String {
    format!("Update ready\npobrs v{version} will install when you restart.")
}

/// The toast of a running download and its progress in percent, or `None` in another state. After
/// the last byte, the updater still unpacks and checks the release.
#[must_use]
pub fn progress_toast(status: &UpdateStatus) -> Option<(String, u8)> {
    let UpdateStatus::Downloading {
        version,
        downloaded,
        total,
    } = status
    else {
        return None;
    };
    let message = if downloaded >= total {
        format!("Downloading update\nGetting pobrs v{version} ready…")
    } else {
        format!(
            "Downloading update\npobrs v{version}: {} of {} MB",
            megabytes(*downloaded),
            megabytes(*total)
        )
    };
    Some((message, percent(*downloaded, *total)))
}

/// The toast of a newer release that a check by the user found.
#[must_use]
pub fn available_toast(version: &Version) -> String {
    format!("Update available\npobrs v{version} is available.")
}

/// The toast of a check by the user that found no newer release.
#[must_use]
pub fn up_to_date_toast(current: &Version) -> String {
    format!("Up to date\npobrs v{current} is the latest version.")
}

/// The toast of a newer release that the user must install from the releases page.
#[must_use]
pub fn manual_install_toast(version: &Version, reason: &impl std::fmt::Display) -> String {
    format!("Update available\npobrs v{version} can't install automatically: {reason}.")
}

/// The toast of a check, a download, or an install by the user that failed.
#[must_use]
pub fn failure_toast(message: &str) -> String {
    format!("Update failed\n{message}")
}

/// The toast of a settings file that did not take the Automatic Updates setting. The setting still
/// applies to this launch.
#[must_use]
pub fn setting_failure_toast(message: &str) -> String {
    format!("Couldn't save update setting\n{message}")
}

fn percent(done: u64, total: u64) -> u8 {
    let percent = done.saturating_mul(100).checked_div(total).unwrap_or(0);
    u8::try_from(percent.min(100)).unwrap_or(100)
}

fn megabytes(bytes: u64) -> u64 {
    bytes / 1_000_000
}
