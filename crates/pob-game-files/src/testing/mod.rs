//! Writers of synthetic game files for tests: an install with a bundle index, `.datc64` tables,
//! and `spec.lua` text. The bundles hold stored (uncompressed) Oodle blocks.

mod dat;
mod install;
mod temp;

pub use dat::{datc64, spec_lua};
pub use install::{Layout, stored_bundle, write_install};
pub use temp::temp_dir;
