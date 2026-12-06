//! Effects of jewels and items on the passive tree: radius jewels, timeless jewels, and the
//! annotations that show them in the tree view.

mod annotations;
mod radius;
mod radius_funcs;
mod radius_geometry;
mod radius_resist;
mod radius_tables;
mod timeless;
mod timeless_abyss;

pub use annotations::passive_tree_annotations;
pub(super) use radius::RadiusJewels;
pub(super) use timeless::Conquests;
