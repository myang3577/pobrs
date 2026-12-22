//! Import of builds from pasted text and from links to build sites, upload of builds to
//! pobb.in, and the trade search with its HTTPS transport.

pub(crate) mod build_import;
mod download;
mod transfer_error;
pub use transfer_error::TransferError;
/// Build link inspection and download.
pub mod link;
mod mobalytics;
mod opened_links;

pub use opened_links::OpenedLinks;
mod summary;
/// The trade search of the active build and the searches of similar items.
pub mod trade;
pub(crate) mod transport;
mod upload;

pub use summary::BuildImportSummary;
pub use trade::TradeHttps;
pub use upload::{SHARE_SITE, share_build_code};
