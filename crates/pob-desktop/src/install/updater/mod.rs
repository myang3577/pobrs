//! Updates a packaged pobrs from its GitHub releases.
//!
//! A check reads `latest.json` and `latest.json.minisig` of the latest release and verifies the
//! signature with [`RELEASE_PUBLIC_KEY`] before it trusts a field. A newer release downloads to
//! `<app_data_dir>/updates/staging/<version>/` with a check of its size and SHA-256 digest. On
//! macOS the `.app.tar.gz` unpacks there; on Windows the NSIS installer stays there. The install
//! runs only when the user restarts to update: macOS swaps the app bundle and opens it again after
//! this process exits; Windows starts the installer with `/P /R /NS`. [`Updater`] runs each step
//! on the calling thread, so the app calls it from a background task.

mod archive;
mod download;
mod engine;
mod error;
mod macos;
mod manifest;
mod staging;
#[cfg(test)]
pub(crate) mod tests;
mod transport;
mod windows;

use std::io;
use std::process::{Command, Stdio};

use semver::Version;

pub use engine::{Updater, UpdaterSetup};
pub use error::UpdateError;
pub use macos::ManualInstallReason;
pub use manifest::Platform;
pub use transport::{Response, UpdateTransport, UreqTransport};

/// The base64 minisign public key of the release signing key (the secret `UPDATE_SIGNING_KEY`),
/// the second line of its `.pub` file: SLH-DSA key `57E267B0F09B985C`, made with minisign 2.0.1.
/// Never put a test key here.
pub const RELEASE_PUBLIC_KEY: &str = "U0xcmJvwsGfiV5CG0Txm7CKfwh79K7WOrHhAk5TxCbTxwu9Yjeasw13H";

/// The update manifest of the latest release.
const MANIFEST_URL: &str =
    "https://github.com/myang3577/pobrs/releases/latest/download/latest.json";
/// The minisign signature of [`MANIFEST_URL`].
const SIGNATURE_URL: &str =
    "https://github.com/myang3577/pobrs/releases/latest/download/latest.json.minisig";
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
/// An SLH-DSA signature file has about 11 KB, an Ed25519 one less than 1 KB.
const MAX_SIGNATURE_BYTES: u64 = 64 * 1024;

/// What started a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckTrigger {
    /// Automatic check at launch or when automatic updates are turned on.
    Automatic,
    /// The user asked for a check.
    User,
}

/// The state of the updater.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    /// No check ran, or the last check found no newer release.
    Idle,
    /// A check runs.
    Checking,
    /// A newer release is available and downloads when the user asks.
    Available {
        /// Version of the release.
        version: Version,
        /// Release notes on GitHub.
        notes_url: String,
    },
    /// The release downloads.
    Downloading {
        /// Version of the release.
        version: Version,
        /// Bytes received.
        downloaded: u64,
        /// Size of the payload.
        total: u64,
    },
    /// The release is verified and staged, and installs when the user restarts to update.
    ReadyToRestart {
        /// Version of the release.
        version: Version,
        /// Release notes on GitHub.
        notes_url: String,
    },
    /// A newer release is available, but pobrs cannot replace itself where it is.
    ManualInstallRequired {
        /// Version of the release.
        version: Version,
        /// Release notes on GitHub.
        notes_url: String,
        /// Why pobrs cannot replace itself.
        reason: ManualInstallReason,
    },
    /// The last check, download, or install failed. The installed app did not change.
    Error {
        /// What failed.
        message: String,
        /// Whether the user started the step, so the app shows the error.
        user_initiated: bool,
    },
}

/// Starts the processes of an install: the relaunch on macOS, the installer on Windows. Tests
/// record the commands instead.
pub trait Launcher: Send + Sync {
    /// Starts `command` without waiting for it.
    ///
    /// # Errors
    ///
    /// Returns an error if the process does not start.
    fn spawn(&self, command: Command) -> io::Result<()>;
}

/// Starts processes of the operating system.
#[derive(Debug, Default)]
pub struct SystemLauncher;

impl Launcher for SystemLauncher {
    fn spawn(&self, mut command: Command) -> io::Result<()> {
        // The child process continues after this process exits, without its console streams.
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        // macOS ends the process group of an app when the app quits, which killed the relaunch
        // script. A new group keeps it running, as GPUI's own restart does.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        command.spawn().map(drop)
    }
}
