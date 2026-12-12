//! The affixes of items: the pools that they roll from, their matches in item text, and crafts that
//! add them.

mod apply;
pub(super) mod identity;
pub(super) mod matching;
pub(super) mod pool;

pub(super) use apply::affix_line_prefix;
pub(super) use apply::comparison_slot;
pub use apply::{ApplyAffixRequest, ItemAffixPreviews};
