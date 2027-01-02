//! Weighted searches of the trade site for items that improve the build
//! (`TradeQueryGenerator.lua` and the ratings of `TradeQuery.lua`).
//!
//! A search tests each mod that can roll on an item of the slot, and weighs the trade stat of
//! each mod by how much it raises the weighted stats of the build. The trade site sorts the
//! listings by the weighted sum of their stats.

mod category;
mod data;
mod evaluate;
mod generate;
mod options;
mod query;
mod slot;
mod stat_weights;
mod test_item;
mod unique;

pub use category::{TradeItemCategory, TradeJewelType, trade_slot_supported};
pub use data::{QueryMod, TradeData, TradeStat};
pub use evaluate::{TradeItemBase, TradeListingRating, TradeListingSnapshot};
pub use generate::{TradeQuery, TradeQuerySnapshot};
pub use options::{
    EldritchMods, TradeModGroup, TradeModsMode, TradePriceFilter, TradeQueryOptions,
    TradeResultMods, TradeStatFilter, TradeStatus,
};
pub use query::TradeModWeight;
pub(super) use slot::evaluate_in_slot;
pub use slot::{TradeSlot, TradeTarget};
pub use stat_weights::{
    TradeStatChange, TradeStatWeight, default_trade_stat_weights, score_percent,
};
pub use unique::{TradeUnique, added_notable};

#[cfg(test)]
mod tests;
