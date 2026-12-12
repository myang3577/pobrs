//! Choices on passive nodes: attributes and tattoos, which replace the node, and notes.

mod attributes;
#[cfg(test)]
mod attributes_tests;
mod notes;
#[cfg(test)]
mod notes_tests;
mod tattoos;
#[cfg(test)]
mod tattoos_tests;

pub use attributes::{PassiveAttribute, is_attribute_node};
pub(super) use attributes::{choose_attribute, clear_attributes};
pub use tattoos::{accepts_tattoos, node_tattoos};
