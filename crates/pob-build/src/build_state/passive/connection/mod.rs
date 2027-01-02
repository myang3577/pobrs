//! How allocated nodes hold to the tree: the nodes that a load unallocates because they have no
//! path, the nodes that jewels let the spec allocate without a path, and the nodes that an
//! unallocated node takes with it.

mod dependents;
#[cfg(test)]
mod dependents_tests;
mod disconnected;
#[cfg(test)]
mod disconnected_tests;
mod unconnected;
#[cfg(test)]
mod unconnected_tests;

pub(super) use dependents::{UnallocationGraph, unallocate_node, unallocate_nodes};
pub use disconnected::drop_disconnected_nodes;
pub(in crate::build_state) use disconnected::drop_disconnected_spec_nodes;
pub(super) use unconnected::{allocation_unconnected_nodes, toggle_unconnected_nodes};
