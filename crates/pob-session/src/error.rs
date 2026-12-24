//! Session errors.

use std::io;
use std::path::PathBuf;

use pob_build::BuildError;

use crate::BuildRevision;
use crate::assets::AssetError;
use crate::import::TransferError;
use crate::library::build_planner::BuildPlannerWriteError;

/// The reason a desktop operation failed.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    /// The build session or calculation engine rejected the operation.
    #[error(transparent)]
    Build(#[from] BuildError),
    /// An atlas tree document failed validation, JSON serialization, or link decoding.
    #[error(transparent)]
    Atlas(#[from] pob_build::atlas::AtlasError),
    /// The crafting bench rejected the item.
    #[error(transparent)]
    Bench(#[from] crate::crafting::bench::BenchError),
    /// An edit of a batch of edits failed, so the batch changed nothing.
    #[error("edit {number} ({op}) failed, so no changes were applied: {source}")]
    BuildEdit {
        /// 1-based position of the edit in the batch.
        number: usize,
        /// Name of the edit.
        op: &'static str,
        /// Why the edit failed.
        source: BuildError,
    },
    /// The build changed after the version that an edit expected.
    #[error(
        "the build changed (expected generation {}, revision {}, but it's now at generation {}, \
         revision {})",
        expected.generation,
        expected.revision,
        current.generation,
        current.revision
    )]
    BuildChanged {
        /// The version that the edit expected.
        expected: BuildRevision,
        /// The version of the build.
        current: BuildRevision,
    },
    /// Another build replaced the build that the operation was for, so the operation did not
    /// run.
    #[error("another build was loaded before this operation could run")]
    BuildReplaced,
    /// An internal error (a panic) stopped the operation. The message is that of the panic.
    #[error("internal error: {0}")]
    Internal(String),
    /// The application bundle resource directory is unavailable.
    #[error("couldn't locate the app resource directory: {0}")]
    ResourceDirectory(String),
    /// The result could not be written to a build planner file.
    #[error(transparent)]
    PlannerWrite(#[from] BuildPlannerWriteError),
    /// The build file could not be read.
    #[error("failed to read {}: {source}", path.display())]
    ReadBuildFile {
        /// File to read.
        path: PathBuf,
        /// File system error.
        source: io::Error,
    },
    /// The build file could not be written.
    #[error("failed to write {}: {source}", path.display())]
    WriteBuildFile {
        /// File to write.
        path: PathBuf,
        /// File system error.
        source: io::Error,
    },
    /// The build file's parent directory could not be created.
    #[error("failed to create {}: {source}", path.display())]
    CreateBuildDirectory {
        /// Directory to create.
        path: PathBuf,
        /// File system error.
        source: io::Error,
    },
    /// An item requires nonempty item text.
    #[error("item text is empty")]
    EmptyItemText,
    /// The shared item ID does not exist.
    #[error("shared item {0} not found")]
    SharedItemMissing(u32),
    /// An asset could not be read.
    #[error(transparent)]
    Asset(#[from] AssetError),
    /// The supplied text does not identify a build site link.
    #[error("not a recognized build link")]
    NotBuildLink,
    /// The settings file could not be written.
    #[error("couldn't save settings: {0}")]
    WriteSettings(#[source] io::Error),
    /// Download of a build from a supported site failed.
    #[error("{site}: {source}")]
    Download {
        /// Name of the build site.
        site: &'static str,
        /// Reason the download failed.
        source: TransferError,
    },
    /// Upload of a build to the share site failed.
    #[error("{site}: {source}")]
    Upload {
        /// Name of the build site.
        site: &'static str,
        /// Reason the upload failed.
        source: TransferError,
    },
    /// A folder cannot hold the user data.
    #[error("couldn't use folder {}: {source}", path.display())]
    UserFolder {
        /// The folder or the file in it that failed.
        path: PathBuf,
        /// File system error.
        source: io::Error,
    },
    /// The file that names the user folder cannot be read or written.
    #[error("cannot {action} {}: {message}", path.display())]
    UserFolderLocation {
        /// `read` or `write`.
        action: &'static str,
        /// The location file.
        path: PathBuf,
        /// Why it failed.
        message: String,
    },
}
