//! Read-only access to the files of a local Path of Exile install.
//!
//! The game stores its files in bundles (`Bundles2/*.bundle.bin`) that a bundle index
//! (`Bundles2/_.index.bin`) maps to file paths. The standalone client keeps `Bundles2` inside the
//! `Content.ggpk` pack; the Steam client keeps it as a folder. [`GameFiles`] reads both.

mod bundle;
mod dat;
mod error;
mod ggpk;
mod index;
mod schema;
mod source;

pub use dat::{ColumnType, DatColumn, DatRow, DatTable, Value};
pub use error::Error;
pub use ggpk::Ggpk;
pub use index::{BundleIndex, FileLocation};
pub use schema::{SchemaColumn, SpecSchema};
pub use source::{GameFiles, Source};
