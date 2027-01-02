//! The affixes of items: the pools that they roll from, their matches in item text, and crafts that
//! add them.

mod apply;
mod base;
pub(super) mod identity;
mod lookup;
pub(super) mod matching;
pub(super) mod pool;
mod rolls;
#[cfg(test)]
mod rolls_tests;
mod slots;
#[cfg(test)]
mod slots_tests;

pub(super) use apply::affix_line_prefix;
pub(super) use apply::comparison_slot;
pub use apply::{ApplyAffixRequest, ItemAffixPreviews};
pub use base::{BaseAffixes, base_affixes, source_affixes};
pub use matching::families_overlap;
pub use slots::{AffixSlotPatch, ItemAffixSlot};
