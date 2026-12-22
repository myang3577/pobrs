//! Read-only access to the files of a local Path of Exile install.
//!
//! The game stores its files in bundles (`Bundles2/*.bundle.bin`) that a bundle index
//! (`Bundles2/_.index.bin`) maps to file paths. The standalone client keeps `Bundles2` inside the
//! `Content.ggpk` pack; the Steam client keeps it as a folder. [`GameFiles`] reads both.
//!
//! The Oodle decompressor (`oozextract`) is a port of GPL code with an unclear license, so only
//! the export tool (`pob-data-gen`) uses this crate. The app does not link it.

mod bundle;
mod client;
mod dat;
mod error;
mod ggpk;
mod index;
mod psg;
mod reader;
mod schema;
mod source;
#[cfg(feature = "test-support")]
pub mod testing;

pub use client::client_build;
pub use dat::{ColumnType, DatColumn, DatRow, DatTable, Value};
pub use error::Error;
pub use psg::{GraphConnection, GraphGroup, GraphNode, PassiveGraph};
pub use schema::{SchemaColumn, SchemaColumnOverride, SchemaOverrides, SpecSchema};
pub use source::GameFiles;
