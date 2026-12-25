//! Updates a packaged pobrs from its GitHub releases.
//!
//! Verifies `latest.json` against [`RELEASE_PUBLIC_KEY`], downloads split program/data parts with
//! size and SHA-256 checks (reusing or patching the installed `data/`), and stages updates in the
//! background. Installs run only on restart: macOS swaps the verified `.app` bundle, and Windows
//! runs `pobrs-update.exe` from `<install_dir>/.update/<version>/` (falling back to the NSIS
//! installer when parts cannot be staged). [`Updater`] runs synchronously on the calling thread.

mod archive;
mod data_patch;
mod download;
mod engine;
mod error;
mod macos;
mod manifest;
mod stage;
mod staging;
#[cfg(test)]
pub(crate) mod tests;
mod transport;
mod windows;

use std::fmt;
use std::io;
use std::path::Path;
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

/// Which release payloads the updater chose to download for an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadChoice {
    /// Downloaded the full release payload.
    Full {
        /// Size of the full payload in bytes.
        bytes: u64,
    },
    /// Downloaded only the program part and reused the installed `data/` folder.
    ProgramOnly {
        /// Size of the program part in bytes.
        program_bytes: u64,
        /// Size of the skipped data part in bytes.
        reused_data_bytes: u64,
    },
    /// Downloaded the program part and a patch for the installed `data/` folder.
    ProgramAndPatch {
        /// Size of the program part in bytes.
        program_bytes: u64,
        /// Size of the data patch in bytes.
        patch_bytes: u64,
    },
    /// Downloaded both the program part and the data part.
    ProgramAndData {
        /// Size of the program part in bytes.
        program_bytes: u64,
        /// Size of the data part in bytes.
        data_bytes: u64,
    },
    /// Staging split parts failed, so the updater fell back to the full payload.
    FallbackToFull {
        /// Size of the full payload in bytes.
        bytes: u64,
    },
}

impl fmt::Display for DownloadChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Full { bytes } => write!(f, "full payload ({bytes} bytes)"),
            Self::ProgramOnly {
                program_bytes,
                reused_data_bytes,
            } => write!(
                f,
                "parts: program ({program_bytes} bytes), data reused ({reused_data_bytes} bytes skipped)"
            ),
            Self::ProgramAndPatch {
                program_bytes,
                patch_bytes,
            } => write!(
                f,
                "parts: program ({program_bytes} bytes) + data patch ({patch_bytes} bytes)"
            ),
            Self::ProgramAndData {
                program_bytes,
                data_bytes,
            } => write!(
                f,
                "parts: program ({program_bytes} bytes) + data ({data_bytes} bytes)"
            ),
            Self::FallbackToFull { bytes } => {
                write!(f, "fallback to full payload ({bytes} bytes)")
            }
        }
    }
}

/// Verifies a staged macOS app bundle before it can be marked ready to install. Tests provide a
/// stub so unit tests do not depend on the macOS keychain or signed test bundles.
pub trait BundleVerifier: Send + Sync {
    /// Checks the code signature of `bundle`.
    ///
    /// # Errors
    ///
    /// Returns an error message when verification fails or the verifier cannot run.
    fn verify(&self, bundle: &Path) -> Result<(), String>;
}

/// Verifies a macOS app bundle with `codesign --verify --deep --strict`.
#[derive(Debug, Default)]
pub struct CodesignVerifier;

impl BundleVerifier for CodesignVerifier {
    fn verify(&self, bundle: &Path) -> Result<(), String> {
        macos::verify_bundle_signature(bundle)
    }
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
