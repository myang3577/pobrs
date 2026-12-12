//! Import of builds from pasted text and from links to build sites.

pub(crate) mod build_import;
mod download;
pub(crate) mod link;
mod summary;

pub use summary::BuildImportSummary;
