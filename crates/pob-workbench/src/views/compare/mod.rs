//! View models of the Compare tab of upstream `CompareTab.lua`: the names of both builds and the
//! rows of each view, computed from the view of the active build and the compared build.

pub mod config;
mod labels;
pub mod skills;

pub use labels::primary_label;
