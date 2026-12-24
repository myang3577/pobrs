//! The data of the selected skill group of the Skills tab: the item sockets of its slot and
//! Optimize Sockets (`PoE` 1), the gem that the gem combobox of a gem slot chooses, the error of
//! each gem, and the stat changes of a group or gem edit.

mod chosen;
#[cfg(test)]
mod chosen_tests;
mod gem_errors;
mod preview;
#[cfg(test)]
pub(in crate::build_state::gems) mod preview_tests;
mod slot_sockets;
mod sockets;

pub(crate) use chosen::{chosen_gem_spec, place_gem, unplace_gem};
pub use gem_errors::gem_error;
pub use preview::SkillEditPreview;
pub use slot_sockets::{GroupSockets, ItemSockets, group_sockets};
pub use sockets::{OptimizeSockets, optimize_sockets_states};
