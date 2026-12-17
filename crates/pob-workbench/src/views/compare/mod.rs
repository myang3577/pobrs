//! View models of the Compare tab of upstream `CompareTab.lua`: the names of both builds and the
//! rows of each view, computed from the view of the active build and the compared build.

/// The rows of the Items view.
pub mod items;
mod labels;

pub use labels::primary_label;
