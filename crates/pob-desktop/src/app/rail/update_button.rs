//! The update button of the game rail: Restart to update when a release is ready, and
//! Update vX when a check of the user found one with automatic updates off.

use gpui::App;
use rubigo::{Button, IconName};
use semver::Version;

use crate::install::updater::UpdateStatus;
use crate::windows::updates;

/// The update button of the game rail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) enum UpdateButton {
    /// Restart to install the downloaded release.
    Restart(Version),
    /// Download the release that a check of the user found.
    Download(Version),
}

impl UpdateButton {
    /// The button of the current updates, or `None` when no update waits for the user.
    pub(in crate::app) fn current(cx: &App) -> Option<Self> {
        match updates::status(cx)? {
            UpdateStatus::ReadyToRestart { version, .. } => Some(Self::Restart(version)),
            UpdateStatus::Available { version, .. } => Some(Self::Download(version)),
            UpdateStatus::Idle
            | UpdateStatus::Checking
            | UpdateStatus::Downloading { .. }
            | UpdateStatus::ManualInstallRequired { .. }
            | UpdateStatus::Error { .. } => None,
        }
    }

    pub(super) fn render(&self) -> Button {
        match self {
            Self::Restart(version) => icon_button(format!("Restart pobrs to install v{version}"))
                .on_click(|_, _, cx| updates::restart_to_update(cx)),
            Self::Download(version) => icon_button(format!("Download pobrs v{version}"))
                .on_click(|_, _, cx| updates::download(cx)),
        }
    }
}

fn icon_button(label: String) -> Button {
    Button::new("rail-update", label)
        .icon_only(IconName::Download)
        .primary()
}
