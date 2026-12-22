//! Why an update check, download, or install failed.

use std::io;

use super::ManualInstallReason;

/// Why the updater cannot run, or why a check, download, or install failed. None of these
/// changes the installed app.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// A development build never updates itself.
    #[error("automatic updates are only available in packaged builds")]
    NotPackaged,
    /// No update payload exists for this operating system and processor.
    #[error("updates are not available for this platform")]
    UnsupportedPlatform,
    /// The public key is not a valid minisign public key.
    #[error("invalid update signing key: {0}")]
    InvalidKey(String),
    /// A request or a download failed.
    #[error("couldn't download {url}: {source}")]
    Network {
        /// The address of the request.
        url: String,
        /// The transport error.
        source: io::Error,
    },
    /// A response is larger than the limit for its kind.
    #[error("response from {0} exceeded the size limit")]
    TooLarge(String),
    /// The signature of the update manifest is missing, invalid, or from another key.
    #[error("invalid update manifest signature: {0}")]
    Signature(String),
    /// The signed update manifest is not valid.
    #[error("invalid update manifest: {0}")]
    Manifest(String),
    /// The downloaded payload does not have the size of the manifest.
    #[error("downloaded update size ({actual} bytes) doesn't match manifest ({expected} bytes)")]
    SizeMismatch {
        /// Size in the manifest.
        expected: u64,
        /// Size of the download.
        actual: u64,
    },
    /// The downloaded payload does not have the SHA-256 digest of the manifest.
    #[error("downloaded update failed SHA-256 verification")]
    ChecksumMismatch,
    /// The macOS update archive is not valid or contains an unsafe entry.
    #[error("invalid update archive: {0}")]
    Archive(String),
    /// The staged macOS app bundle failed code signature verification.
    #[error("update bundle failed code signature verification: {0}")]
    Verification(String),
    /// Another check, download, or install holds the update lock.
    #[error("an update is already in progress")]
    Busy,
    /// No verified update is ready to install.
    #[error("no update is ready to install")]
    NothingStaged,
    /// pobrs cannot replace itself at its location.
    #[error("{0}")]
    ManualInstall(ManualInstallReason),
    /// The app was replaced, but the relaunch did not start.
    #[error(
        "pobrs updated successfully, but couldn't relaunch automatically ({0}). Please reopen \
         pobrs manually."
    )]
    Relaunch(io::Error),
    /// A file operation failed.
    #[error("{context}: {source}")]
    Io {
        /// What the updater tried to do.
        context: &'static str,
        /// The file system error.
        source: io::Error,
    },
}

/// Adds the context of a file operation to its error.
pub(super) trait IoContext<T> {
    /// Maps the error to [`UpdateError::Io`] with `context`.
    fn context(self, context: &'static str) -> Result<T, UpdateError>;
}

impl<T> IoContext<T> for io::Result<T> {
    fn context(self, context: &'static str) -> Result<T, UpdateError> {
        self.map_err(|source| UpdateError::Io { context, source })
    }
}
