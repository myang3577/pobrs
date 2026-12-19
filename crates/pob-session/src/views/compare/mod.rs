//! View models of the Compare tab of upstream `CompareTab.lua`: the names of both builds and the
//! rows of each view, computed from the view of the active build and the compared build.

pub mod calcs;
pub mod config;
/// The rows of the Items view.
pub mod items;
mod labels;
mod number;
pub mod power;
pub mod skills;
pub mod summary;
mod tree;

pub use labels::primary_label;
pub use number::{grouped_number, signed_change};
pub use tree::compare_tree_diff;
