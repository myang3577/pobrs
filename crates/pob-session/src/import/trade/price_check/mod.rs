//! The price check of an item that the game copied: the trade search of items like it, with one
//! filter for each fact and each total of its mods.
//!
//! The rules for the filters follow the price check of Awakened `PoE` Trade and Exiled Exchange 2.

mod area;
mod category;
mod facts;
mod filter;
mod icon;
pub(crate) mod known;
mod lower_is_better;
mod mods;
mod properties;
mod query;
#[cfg(test)]
mod tests;
mod totals;
mod unidentified;
mod unique;

use pob_build::BuildError;
use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;

use self::category::{category, is_searched_by_base};
pub use self::filter::{PriceBound, PriceFilter, PriceSlider};
pub use self::icon::FactIcon;
use self::mods::{FoundMod, ItemMods};
use self::query::ItemSearch;
use super::matching::StatIndex;
use crate::views::items::clipboard::game_item::{
    GameItem, GameItemModKind, GameItemRarity, GameItemState,
};
use crate::{SessionError, Sessions};

/// The worst tier of a mod that makes a crafting base cost more.
const LAST_GOOD_TIER: u32 = 2;

/// The kind of an item for the price check. It selects the rules of the first filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceItemKind {
    /// A magic or rare item: its category, the totals of its mods, and its DPS or defences.
    Gear,
    /// A unique item: its name and the mods that can roll.
    Unique,
    /// A gem: its name, level, quality, and corruption.
    Gem,
    /// A normal item, or an unidentified item that is not unique: its base, item level, and
    /// influence. Also a magic or rare item as a crafting base, with the mods to keep.
    Base,
    /// A map, a waystone, or a tablet: its type and tier. Also the mods of a tablet.
    Map,
    /// A magic or rare map, waystone, or tablet without its mods.
    MapBase,
    /// Each other item that opens an area, such as a contract: its area level, and what waits in
    /// the area.
    Area,
    /// A captured beast: its species. Its mods and its level do not change its price.
    Beast,
    /// A viscera (`PoE` 1): its body part and its implicit mods.
    Viscera,
    /// Currency and each other item that has only a name.
    Named,
}

impl PriceItemKind {
    fn of(game: Game, item: &GameItem) -> Self {
        match (item.class.as_str(), item.rarity) {
            (_, GameItemRarity::Gem) => Self::Gem,
            _ if item.is_beast() => Self::Beast,
            ("Viscera", _) if game == Game::Poe1 => Self::Viscera,
            (_, GameItemRarity::Unique) => Self::Unique,
            ("Maps" | "Waystones" | "Tablet", _) => Self::Map,
            _ if area::opens_area(game, item) => Self::Area,
            ("Misc Map Items", _) if game == Game::Poe1 => Self::Named,
            (_, GameItemRarity::Magic | GameItemRarity::Rare)
                if item.facts.has(GameItemState::Unidentified) =>
            {
                Self::Base
            }
            (_, GameItemRarity::Magic | GameItemRarity::Rare) => Self::Gear,
            (_, GameItemRarity::Normal) if category(game, item).is_some() => Self::Base,
            (_, GameItemRarity::Normal | GameItemRarity::Other) => Self::Named,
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
    /// The name of an identified rare or unique item, else the base type. A beast has its species
    /// here.
    pub name: String,
    /// The base type, or the name of a gem or another item.
    pub base_type: String,
    /// The rarity.
    pub rarity: GameItemRarity,
    /// The filters in the order of the popup.
    pub filters: Vec<PriceFilter>,
    /// The mod lines that the trade data of pobrs does not have. The search leaves them out.
    pub unknown: Vec<String>,
    search: ItemSearch,
}

impl PriceCheck {
    /// The price check of `item`. `data` finds the normal gem of a transfigured gem and the mods
    /// of a unique item that can roll.
    #[must_use]
    pub(super) fn new(
        game: Game,
        item: &GameItem,
        index: &StatIndex,
        data: Option<&GameDataBundle>,
    ) -> Self {
        Self::of_kind(PriceItemKind::of(game, item), game, item, index, data)
    }

    /// The price check of `item` as a base: the same base with the mods to keep. `None` for an item
    /// that cannot change, and for an item without known mods, which [`Self::new`] already finds by
    /// its base.
    #[must_use]
    pub(super) fn of_base(
        game: Game,
        item: &GameItem,
        index: &StatIndex,
        data: Option<&GameDataBundle>,
    ) -> Option<Self> {
        let has_known_mods = matches!(item.rarity, GameItemRarity::Magic | GameItemRarity::Rare)
            && !item.facts.has(GameItemState::Unidentified);
        let kind = match PriceItemKind::of(game, item) {
            PriceItemKind::Gear => PriceItemKind::Base,
            PriceItemKind::Map => PriceItemKind::MapBase,
            _ => return None,
        };
        (has_known_mods && mods::can_craft(item))
            .then(|| Self::of_kind(kind, game, item, index, data))
    }

    fn of_kind(
        kind: PriceItemKind,
        game: Game,
        item: &GameItem,
        index: &StatIndex,
        data: Option<&GameDataBundle>,
    ) -> Self {
        let title = item.title.as_ref();
        let name = title.filter(|_| kind != PriceItemKind::Beast);
        let mods = ItemMods::find(game, kind, item, index, data);
        let (filters, unknown) = first_filters(game, kind, item, mods, index);
        Self {
            game,
            kind,
            name: name.unwrap_or(&item.base_type).clone(),
            base_type: item.base_type.clone(),
            rarity: item.rarity,
            filters,
            unknown,
            search: ItemSearch::new(game, kind, item, index, data),
        }
    }

    /// Whether a filter that is on searches for the trade stat `stat`, such as
    /// `explicit.stat_3299347043`, by itself or in a total.
    #[must_use]
    pub fn searches_for(&self, stat: &str) -> bool {
        let stat = stat.strip_prefix("stat.").unwrap_or(stat);
        if stat.is_empty() {
            return false;
        }
        self.filters
            .iter()
            .filter(|filter| filter.on && filter.has_effect())
            .any(|filter| filter.matches_stat(self.game, stat))
    }
}

/// Whether a player who buys `item` as a crafting base pays for its mod `found`.
fn is_worth_keeping(game: Game, item: &GameItem, found: &FoundMod) -> bool {
    let category = category(game, item);
    let is_cluster = category == Some("jewel.cluster");
    match found.kind {
        GameItemModKind::Fractured => true,
        // The enchantments of a cluster jewel tell what the jewel is, except the constant socket.
        GameItemModKind::Enchant => is_cluster && found.stat.pattern != mods::CLUSTER_JEWEL_SOCKET,
        GameItemModKind::Implicit => item.facts.has(GameItemState::Synthesised),
        GameItemModKind::Explicit => {
            // A craft of a rare `PoE` 1 item, or of an item with a fractured mod or synthesis
            // implicits, starts with new mods.
            let can_keep = item.rarity == GameItemRarity::Magic || game == Game::Poe2;
            // The stats search of an item such as a flask already has its base and its mods.
            can_keep
                && !category.is_some_and(|category| is_searched_by_base(game, category))
                && !item.facts.has(GameItemState::Fractured)
                && !item.facts.has(GameItemState::Synthesised)
                && found.tier.is_some_and(|tier| tier <= LAST_GOOD_TIER)
        }
        GameItemModKind::Crafted
        | GameItemModKind::Desecrated
        | GameItemModKind::Rune
        | GameItemModKind::Scourge => false,
    }
}

/// Which explicit mods of gear start on in the first search.
#[derive(Clone, Copy)]
enum GearExplicits {
    /// Every explicit mod starts on.
    All,
    /// Only the notable passives of a cluster jewel start on.
    ClusterNotables,
    /// No explicit mod starts on; totals or DPS lead the search.
    None,
}

/// The rule for whether each mod of an item starts on in the first search.
struct ModRule {
    kind: PriceItemKind,
    is_cluster: bool,
    is_tablet: bool,
    gear_explicits: GearExplicits,
}

impl ModRule {
    fn starts_on(&self, game: Game, item: &GameItem, found: &FoundMod) -> bool {
        match (self.kind, found.kind) {
            (PriceItemKind::Unique, kind) if kind.is_explicit() => found.rolls,
            (PriceItemKind::Unique, GameItemModKind::Implicit) => self.is_tablet || found.rolls,
            (PriceItemKind::Gear, kind) if kind.is_explicit() => match self.gear_explicits {
                GearExplicits::All => true,
                GearExplicits::ClusterNotables => {
                    found.stat.pattern.starts_with(mods::CLUSTER_NOTABLE)
                }
                GearExplicits::None => false,
            },
            (PriceItemKind::Gear, GameItemModKind::Enchant) => {
                self.is_cluster && found.stat.pattern != mods::CLUSTER_JEWEL_SOCKET
            }
            (PriceItemKind::Base, _) => is_worth_keeping(game, item, found),
            (PriceItemKind::Map, kind) if self.is_tablet && kind.is_explicit() => true,
            // Map implicits and enchantments carry guardian, influence, and delirium value, except
            // blighted maps whose implicits belong to every map of that type.
            (PriceItemKind::Map, GameItemModKind::Implicit | GameItemModKind::Enchant) => {
                !is_blighted_map(item)
            }
            // The number of uses is in the implicit mod.
            (PriceItemKind::MapBase, GameItemModKind::Implicit) => self.is_tablet,
            // The enchantment tells the targets of a blueprint; the implicits set a viscera.
            (PriceItemKind::Area, GameItemModKind::Enchant)
            | (PriceItemKind::Viscera, GameItemModKind::Implicit) => true,
            _ => false,
        }
    }
}

/// The first filters of an item, and its unknown mod lines.
fn first_filters(
    game: Game,
    kind: PriceItemKind,
    item: &GameItem,
    mut mods: ItemMods,
    index: &StatIndex,
) -> (Vec<PriceFilter>, Vec<String>) {
    if kind == PriceItemKind::Beast {
        return (Vec::new(), Vec::new());
    }
    let category = category(game, item);
    let is_caster = category::is_caster_or_minion_gear(game, category)
        && !properties::has_attack_damage_mod(&mods.known);
    let mut filters = leading_filters(game, kind, item, &mut mods, index, !is_caster);
    if kind == PriceItemKind::Named {
        return (filters, Vec::new());
    }
    let is_cluster = category == Some("jewel.cluster");
    let keeps_all_explicits = is_caster
        || matches!(category, Some("jewel" | "jewel.abyss"))
        || (game == Game::Poe1 && item.class == "Grafts");
    // Without a total, the mods themselves are the value.
    let has_no_total = !filters.iter().any(|filter| filter.on);
    let gear_explicits = if is_cluster && has_cluster_notable(&mods.known) {
        GearExplicits::ClusterNotables
    } else if keeps_all_explicits || has_no_total {
        GearExplicits::All
    } else {
        GearExplicits::None
    };
    let rule = ModRule {
        kind,
        is_cluster,
        is_tablet: item.class == "Tablet",
        gear_explicits,
    };
    let duplicates = mods.duplicate_legacies();
    let mut keeps_mod = false;
    filters.extend(mods.known.into_iter().map(|found| {
        let on = rule.starts_on(game, item, &found);
        keeps_mod |= on && found.kind == GameItemModKind::Explicit;
        found.into_filter(on)
    }));
    filters.extend(duplicates);
    append_trailing_filters(game, kind, item, keeps_mod, &mut filters);
    (filters, mods.unknown)
}

fn leading_filters(
    game: Game,
    kind: PriceItemKind,
    item: &GameItem,
    mods: &mut ItemMods,
    index: &StatIndex,
    select_dps: bool,
) -> Vec<PriceFilter> {
    match kind {
        PriceItemKind::Gear => {
            let mut filters = properties::property_filters(game, item, true, select_dps);
            let in_properties = properties::mods_in_properties(item);
            mods.remove(&in_properties);
            filters.extend(totals::take_totals(game, &mut mods.known, index));
            filters
        }
        PriceItemKind::Map => properties::map_filters(game, item, index),
        PriceItemKind::MapBase => {
            let mut filters = properties::map_filters(game, item, index);
            for filter in filters.iter_mut().filter(|filter| !filter.is_fact) {
                filter.on = false;
                filter.selected = false;
            }
            filters
        }
        PriceItemKind::Area => {
            mods.unknown
                .retain(|line| !area::is_part_of_logbook(line, index));
            area::area_filters(game, item, index)
        }
        _ => {
            let facts = facts::first_filters(game, kind, item).into_iter();
            let facts = facts.map(PriceFilter::fact);
            facts.chain(facts::stored_experience(game, item)).collect()
        }
    }
}

fn has_cluster_notable(mods: &[FoundMod]) -> bool {
    mods.iter().any(|found| {
        found.kind.is_explicit() && found.stat.pattern.starts_with(mods::CLUSTER_NOTABLE)
    })
}

fn append_trailing_filters(
    game: Game,
    kind: PriceItemKind,
    item: &GameItem,
    keeps_mod: bool,
    filters: &mut Vec<PriceFilter>,
) {
    if kind == PriceItemKind::Unique {
        filters.extend(properties::property_filters(game, item, false, false));
    }
    if kind == PriceItemKind::Gear {
        filters.extend(mods::room_for_mod(game, item));
    }
    if kind == PriceItemKind::Base {
        filters.extend(facts::magic(game, item, keeps_mod));
    } else if mods::has_veiled(item) {
        // A buyer pays for the mod to choose, and not for the mods that the item has, while
        // keeping facts such as the tier of a waystone.
        for filter in filters.iter_mut().filter(|filter| !filter.is_fact) {
            filter.on = false;
            filter.selected = false;
        }
    }
    let facts = facts::last_filters(game, kind, item).into_iter();
    filters.extend(facts.map(PriceFilter::fact));
}

fn is_blighted_map(item: &GameItem) -> bool {
    item.base_type.contains("Blighted Map") || item.base_type.contains("Blight-ravaged Map")
}

impl Sessions {
    /// The price check of `item` of `game`. It needs no open build.
    ///
    /// # Errors
    ///
    /// Returns an error if the game data is not loaded or its trade data cannot be read.
    pub fn price_check(&self, game: Game, item: &GameItem) -> Result<PriceCheck, SessionError> {
        self.check_with(game, |index, data| {
            PriceCheck::new(game, item, index, Some(data))
        })
    }

    /// The price check of `item` of `game` as a base. `None` for an item without known mods and
    /// for one that cannot change.
    ///
    /// # Errors
    ///
    /// Returns an error if the game data is not loaded or its trade data cannot be read.
    pub fn base_price_check(
        &self,
        game: Game,
        item: &GameItem,
    ) -> Result<Option<PriceCheck>, SessionError> {
        self.check_with(game, |index, data| {
            PriceCheck::of_base(game, item, index, Some(data))
        })
    }

    /// The result of `check` with the trade stats and the data of `game`.
    fn check_with<T>(
        &self,
        game: Game,
        check: impl FnOnce(&StatIndex, &GameDataBundle) -> T,
    ) -> Result<T, SessionError> {
        let game_data = self.game_data();
        let index = game_data.trade_stats(game, self.assets().data_dir(game).as_deref())?;
        let games = game_data.games();
        let data = games.iter().find(|data| data.game == game);
        let data = data.ok_or(BuildError::GameDataNotLoaded(game))?;
        Ok(check(&index, &data.data))
    }
}
