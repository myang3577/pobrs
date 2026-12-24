//! The update button of the sidebar footer: Restart to update when a release is ready, and
//! Update vX when a check of the user found one with automatic updates off.

use gpui::{App, prelude::*, px};
use rubigo::Button;
use semver::Version;

use crate::install::updater::UpdateStatus;
use crate::windows::updates;

/// The update button of the footer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum UpdateButton {
    /// Restart to install the downloaded release.
    Restart(Version),
    /// Download the release that a check of the user found.
    Download(Version),
}

impl UpdateButton {
    /// The button of the current updates, or `None` when no update waits for the user.
    pub(super) fn current(cx: &App) -> Option<Self> {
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
        let button = match self {
            Self::Restart(version) => Button::new("sidebar-update", "Restart to update")
                .primary()
                .tooltip(format!("Restart pobrs to install v{version}"))
                .on_click(|_, _, cx| updates::restart_to_update(cx)),
            Self::Download(version) => Button::new("sidebar-update", format!("Update v{version}"))
                .tooltip(format!("Download pobrs v{version}"))
                .on_click(|_, _, cx| updates::download(cx)),
        };
        button.compact().text_size(px(13.))
    }
}
