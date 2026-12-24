//! The affixes of items: the pools that they roll from, their matches in item text, and crafts that
//! add them.

mod apply;
mod crafting;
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
pub use crafting::{
    CraftedItem, crafted_mod_lines, crafted_roll_count, read_crafted_item, write_crafted_item,
};
pub use slots::{AffixSlotPatch, ItemAffixSlot};
