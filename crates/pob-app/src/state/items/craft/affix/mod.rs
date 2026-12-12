//! The affixes of items: the pools that they roll from, their matches in item text, and crafts that
//! add them.

mod apply;
pub(super) mod identity;
pub(super) mod matching;
pub(super) mod pool;

pub use apply::ApplyAffixRequest;
pub(super) use apply::affix_line_prefix;
