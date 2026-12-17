//! View models of the Compare tab of upstream `CompareTab.lua`: the names of both builds and the
//! rows of each view, computed from the view of the active build and the compared build.

mod labels;
mod tree;

pub use labels::primary_label;
pub use tree::compare_tree_diff;
