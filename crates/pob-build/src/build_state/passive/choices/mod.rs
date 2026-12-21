//! Choices on passive nodes: attributes, variants, and tattoos, which replace the node, notes,
//! mastery effects, and the exclusive multiple-choice options.

mod attributes;
#[cfg(test)]
mod attributes_tests;
mod mastery;
mod notes;
#[cfg(test)]
mod notes_tests;
mod options;
#[cfg(test)]
mod options_tests;
mod tattoos;
#[cfg(test)]
mod tattoos_tests;
mod variants;
#[cfg(test)]
mod variants_tests;

pub(in crate::build_state) use attributes::choose_attribute;
pub use attributes::{PassiveAttribute, is_attribute_node};
pub(super) use attributes::{clear_attributes, clear_locked_attributes};
pub(super) use options::other_options;
pub use tattoos::{accepts_tattoos, node_tattoos};
pub(crate) use variants::settle_loaded_choices;
pub(super) use variants::{
    choose_first_variants, clear_variants, ensure_allocatable, restore_variants_from_allocations,
    settle_choices,
};
