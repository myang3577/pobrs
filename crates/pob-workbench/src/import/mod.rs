//! Import of builds from pasted text and from links to build sites.

pub(crate) mod build_import;
mod download;
mod download_error;
pub use download_error::DownloadError;
/// Build link inspection and download.
pub mod link;
mod opened_links;

pub use opened_links::OpenedLinks;
mod summary;

pub use summary::BuildImportSummary;
