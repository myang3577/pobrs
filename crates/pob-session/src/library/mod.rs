//! Saved builds, atlas trees, shared items and item sets, and build files.

/// Saved atlas passive trees in `<user folder>/atlas/`.
pub mod atlas_trees;
mod build_files;
pub mod build_planner;
pub(crate) mod saved_builds;
/// Shared item set views and edits.
pub mod shared_item_sets;
mod shared_items;
mod store;
/// The import of the user data of upstream Path of Building.
pub mod upstream;

pub use atlas_trees::{SavedAtlasEntry, SavedAtlasList};
pub use shared_items::SharedItemView;
pub use store::Library;

#[cfg(test)]
mod atlas_trees_tests;
#[cfg(test)]
mod kept_builds_tests;
#[cfg(test)]
mod saved_builds_tests;
#[cfg(test)]
mod shared_items_tests;
#[cfg(test)]
mod upstream_tests;
