//! Choices on passive nodes that replace the node: attributes and tattoos.

mod attributes;
#[cfg(test)]
mod attributes_tests;
mod tattoos;
#[cfg(test)]
mod tattoos_tests;

pub use attributes::{PassiveAttribute, is_attribute_node};
pub(super) use attributes::{choose_attribute, clear_attributes};
pub use tattoos::{accepts_tattoos, node_tattoos};
