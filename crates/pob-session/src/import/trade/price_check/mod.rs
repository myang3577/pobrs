//! The price check of an item that the game copied: the trade search of items like it, with one
//! filter for each fact and each total of its mods.
//!
//! The rules for the filters follow the price check of Awakened `PoE` Trade and Exiled Exchange 2.

mod category;
mod facts;
mod filter;
mod lower_is_better;
mod mods;
mod properties;
mod query;
#[cfg(test)]
mod tests;
mod totals;

use pob_build::trade::TradeData;
use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;

use self::category::{category, is_searched_by_base};
pub use self::filter::{PriceBound, PriceFilter};
use self::mods::ItemMods;
use self::query::ItemSearch;
use super::matching::StatIndex;
use crate::views::items::clipboard::game_item::{
    GameItem, GameItemModKind, GameItemRarity, GameItemState,
};
use crate::{SessionError, Sessions};

/// The kind of an item for the price check. It selects the rules of the first filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceItemKind {
    /// A magic or rare item: its category, the totals of its mods, and its DPS or defences.
    Gear,
    /// A unique item: its name and the mods that can roll.
    Unique,
    /// A gem: its name, level, quality, and corruption.
    Gem,
    /// A normal item as a crafting base: its base, item level, and influence.
    Base,
    /// A map, a waystone, or a tablet: its type and tier.
    Map,
    /// Currency and each other item that has only a name.
    Named,
}

impl PriceItemKind {
    fn of(game: Game, item: &GameItem) -> Self {
        match (item.class.as_str(), item.rarity) {
            (_, GameItemRarity::Gem) => Self::Gem,
            ("Maps" | "Waystones" | "Tablet", _) => Self::Map,
            (_, GameItemRarity::Unique) => Self::Unique,
            (_, GameItemRarity::Magic | GameItemRarity::Rare) => Self::Gear,
            (_, GameItemRarity::Normal) if category(game, item).is_some() => Self::Base,
            (_, GameItemRarity::Normal | GameItemRarity::Other) => Self::Named,
        }
    }
}

/// The reason why an item needs no trade search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoSearch {
    /// The mods of the item are hidden, and its price depends on them.
    Unidentified,
    /// The in-game exchange has the item and its price.
    OnExchange,
}

impl NoSearch {
    /// What the user can do. An item on the exchange needs no action.
    #[must_use]
    pub const fn hint(self) -> Option<&'static str> {
        match self {
            Self::Unidentified => Some("Identify this item first"),
            Self::OnExchange => None,
        }
    }
}

/// The price check of an item. A change of [`Self::filters`] changes the next
/// [`Self::query`].
#[derive(Debug, Clone, PartialEq)]
pub struct PriceCheck {
    /// The game of the item.
    pub game: Game,
    /// The kind of the item.
    pub kind: PriceItemKind,
    /// The name of an identified rare or unique item, else the base type.
    pub name: String,
    /// The base type, or the name of a gem or another item.
    pub base_type: String,
    /// The rarity.
    pub rarity: GameItemRarity,
    /// The item level.
    pub item_level: Option<u32>,
    /// The filters in the order of the popup.
    pub filters: Vec<PriceFilter>,
    /// The mod lines that the trade data of pobrs does not have. The search leaves them out.
    pub unknown: Vec<String>,
    /// Why the item needs no search. It has no filters then.
    pub no_search: Option<NoSearch>,
    search: ItemSearch,
}

impl PriceCheck {
    /// The price check of `item`. `data` finds the normal gem of a transfigured gem and the mods
    /// of a unique item that can roll. `on_exchange` tells that the in-game exchange has the item.
    #[must_use]
    pub fn new(
        game: Game,
        item: &GameItem,
        trade: &TradeData,
        data: Option<&GameDataBundle>,
        on_exchange: bool,
    ) -> Self {
        let kind = PriceItemKind::of(game, item);
        let no_search = if item.facts.has(GameItemState::Unidentified) {
            Some(NoSearch::Unidentified)
        } else if on_exchange {
            Some(NoSearch::OnExchange)
        } else {
            None
        };
        let (filters, unknown) = if no_search.is_some() {
            Default::default()
        } else {
            let mods = ItemMods::find(item, &StatIndex::new(trade), data);
            first_filters(game, kind, item, mods)
        };
        Self {
            game,
            kind,
            name: item.title.as_ref().unwrap_or(&item.base_type).clone(),
            base_type: item.base_type.clone(),
            rarity: item.rarity,
            item_level: item.facts.item_level,
            filters,
            unknown,
            no_search,
            search: ItemSearch::new(game, kind, item, data),
        }
    }
}

/// The first filters of an item, and its unknown mod lines.
fn first_filters(
    game: Game,
    kind: PriceItemKind,
    item: &GameItem,
    mut mods: ItemMods,
) -> (Vec<PriceFilter>, Vec<String>) {
    let category = category(game, item);
    // The enchantments of a cluster jewel tell what the jewel is.
    let is_cluster = category == Some("jewel.cluster");
    let mut filters = match kind {
        PriceItemKind::Gear => {
            let mut filters = properties::property_filters(game, item, true);
            let in_properties = properties::mods_in_properties(item);
            mods.remove(&in_properties);
            filters.extend(totals::take_totals(game, &mut mods.known));
            filters
        }
        PriceItemKind::Map => properties::map_filters(game, item),
        _ => facts::first_filters(game, kind, item),
    };
    // Without a total, such as for a jewel or a wand, the mods themselves are the value.
    let has_no_total = !filters.iter().any(|filter| filter.on);
    filters.extend(mods.known.into_iter().map(|found| {
        let on = match (kind, found.kind) {
            (PriceItemKind::Unique, GameItemModKind::Explicit) => found.rolls,
            (PriceItemKind::Gear, GameItemModKind::Explicit) => has_no_total,
            (PriceItemKind::Gear | PriceItemKind::Base, GameItemModKind::Enchant) => is_cluster,
            _ => false,
        };
        found.into_filter(on)
    }));
    if kind == PriceItemKind::Unique {
        filters.extend(properties::property_filters(game, item, false));
    }
    filters.extend(facts::last_filters(game, kind, item));
    (filters, mods.unknown)
}

impl Sessions {
    /// The price check of `item` of `game`. `on_exchange` tells that the in-game exchange has the
    /// item. It needs no open build.
    ///
    /// # Errors
    ///
    /// Returns an error if the game data is not loaded or its trade data cannot be read.
    pub fn price_check(
        &self,
        game: Game,
        item: &GameItem,
        on_exchange: bool,
    ) -> Result<PriceCheck, SessionError> {
        let game_data = self.game_data();
        let trade = game_data.trade(game, self.assets().data_dir(game).as_deref())?;
        let games = game_data.games();
        let data = games.iter().find(|data| data.game == game);
        let data = data.map(|data| &data.data);
        Ok(PriceCheck::new(game, item, &trade, data, on_exchange))
    }
}
