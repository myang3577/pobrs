//! Writers of synthetic game files for tests: an install with a bundle index, `.datc64` tables,
//! and `spec.lua` text. The bundles hold stored (uncompressed) Oodle blocks.

mod dat;
mod install;

pub use dat::{datc64, spec_lua};
pub use install::{Layout, write_install};
