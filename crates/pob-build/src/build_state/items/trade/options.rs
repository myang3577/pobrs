//! The options of a weighted trade search (the query options popup of
//! `TradeQueryGenerator:RequestQuery`).

use super::category::TradeJewelType;
use super::stat_weights::{TradeStatWeight, default_trade_stat_weights};

/// Which listings a search finds, by how the seller trades.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TradeStatus {
    /// Instant buyout.
    #[default]
    Securable,
    /// Instant buyout and in person.
    Available,
    /// In person, from sellers online in the league.
    OnlineLeague,
    /// In person, from sellers online.
    Online,
    /// Any, also from sellers offline.
    Any,
}

impl TradeStatus {
    /// The `status` option of the trade site.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Securable => "securable",
            Self::Available => "available",
            Self::OnlineLeague => "onlineleague",
            Self::Online => "online",
            Self::Any => "any",
        }
    }
}

/// The eldritch implicits that a search of a `PoE` 1 helmet, body armour, gloves, boots, or
/// amulet weighs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EldritchMods {
    /// No eldritch implicit.
    #[default]
    Ignore,
    /// The eldritch implicits without the conditions of a pinnacle or unique boss.
    KeepRegular,
    /// All eldritch implicits.
    KeepWithPresence,
}

/// A mod group that a search weighs besides the explicit and implicit mods.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TradeModGroup {
    /// The implicits of corruptions.
    Corrupted,
    /// Scourge mods (`PoE` 1).
    Scourge,
    /// The talisman enchantments of amulets (`PoE` 1).
    Talisman,
    /// The mods of augments (`PoE` 2).
    Runes,
}

/// The highest price of a search.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeMaxPrice {
    /// The amount.
    pub amount: f64,
    /// Short trade ID of the currency, such as `divine`. `None` is the equivalent value in the
    /// base currency of the game.
    pub currency: Option<String>,
}

/// A trade stat that a search requires or blocks.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeStatFilter {
    /// ID of the trade stat.
    pub trade_id: String,
    /// The lowest value of the stat.
    pub min: Option<f64>,
}

/// The options of a weighted trade search.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeQueryOptions {
    /// The stats that rate the items.
    pub stat_weights: Vec<TradeStatWeight>,
    /// The kind of jewel of a jewel search.
    pub jewel_type: TradeJewelType,
    /// The mod groups that the search also weighs.
    pub extra_mods: Vec<TradeModGroup>,
    /// The eldritch implicits that the search weighs (`PoE` 1).
    pub eldritch: EldritchMods,
    /// Finds mirrored items too.
    pub include_mirrored: bool,
    /// How the sellers trade.
    pub status: TradeStatus,
    /// The highest price.
    pub max_price: Option<TradeMaxPrice>,
    /// The highest required level.
    pub max_level: Option<u32>,
    /// The number of sockets (`PoE` 1), or the lowest number of augment sockets (`PoE` 2).
    pub sockets: Option<u32>,
    /// The number of linked sockets (`PoE` 1).
    pub links: Option<u32>,
    /// Finds only the items of this account.
    pub account: Option<String>,
    /// Trade stats that each result has.
    pub required_mods: Vec<TradeStatFilter>,
    /// Trade stats that no result has.
    pub blocked_mods: Vec<TradeStatFilter>,
}

impl Default for TradeQueryOptions {
    /// The defaults of upstream: corrupted implicits and mirrored items are in.
    fn default() -> Self {
        Self {
            stat_weights: default_trade_stat_weights(),
            jewel_type: TradeJewelType::default(),
            extra_mods: vec![TradeModGroup::Corrupted],
            eldritch: EldritchMods::default(),
            include_mirrored: true,
            status: TradeStatus::default(),
            max_price: None,
            max_level: None,
            sockets: None,
            links: None,
            account: None,
            required_mods: Vec::new(),
            blocked_mods: Vec::new(),
        }
    }
}
