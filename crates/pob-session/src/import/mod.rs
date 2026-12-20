//! Import of builds from pasted text and from links to build sites, upload of builds to
//! pobb.in, and the HTTPS transport of the trade search.

pub(crate) mod build_import;
mod download;
mod transfer_error;
pub use transfer_error::TransferError;
/// Build link inspection and download.
pub mod link;
mod opened_links;

pub use opened_links::OpenedLinks;
mod summary;
mod trade_transport;
mod transport;
mod upload;

pub use summary::BuildImportSummary;
pub use trade_transport::TradeHttps;
pub use upload::{SHARE_SITE, share_build_code};
