//! Import of builds from pasted text and from links to build sites, and upload of builds to
//! pobb.in.

pub(crate) mod build_import;
mod download;
mod transfer_error;
pub use transfer_error::TransferError;
/// Build link inspection and download.
pub mod link;
mod opened_links;

pub use opened_links::OpenedLinks;
mod summary;
mod transport;
mod upload;

pub use summary::BuildImportSummary;
pub use upload::{SHARE_SITE, share_build_code};
