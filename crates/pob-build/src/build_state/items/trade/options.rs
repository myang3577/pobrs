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
    /// The statuses, in the order of the drop-down.
    pub const ALL: [Self; 5] = [
        Self::Securable,
        Self::Available,
        Self::OnlineLeague,
        Self::Online,
        Self::Any,
    ];

    /// The name of the status for the user.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Securable => "Instant buyout",
            Self::Available => "Instant buyout and in person",
            Self::OnlineLeague => "In person (online in league)",
            Self::Online => "In person (online)",
            Self::Any => "Any (includes offline)",
        }
    }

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
/// amulet weighs when the listings keep them ([`TradeResultMods::added`] is
/// [`TradeModsMode::Keep`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EldritchMods {
    /// The eldritch implicits without the conditions of a pinnacle or unique boss.
    #[default]
    Regular,
    /// All eldritch implicits.
    WithPresence,
}

/// What a search does with a kind of mods that the buyer can change on the listings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TradeModsMode {
    /// The listings get the mods of the equipped item, when it has them. The search does not
    /// weigh them.
    #[default]
    CopyCurrent,
    /// The listings keep their mods.
    Keep,
    /// The listings lose the mods. The search does not weigh them.
    Remove,
}

impl TradeModsMode {
    /// The modes, in the order of the drop-down.
    pub const ALL: [Self; 3] = [Self::CopyCurrent, Self::Keep, Self::Remove];

    /// The name of the mode for the user.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::CopyCurrent => "Copy current",
            Self::Keep => "Keep",
            Self::Remove => "Remove",
        }
    }
}

/// What a search does with the mods that the buyer can change on the listings, before it rates
/// them (the anoint, enchant, eldritch, and augment behaviours of upstream).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TradeResultMods {
    /// Anoints, and the enchantments of `PoE` 1 weapons and body armours.
    pub anoints: TradeModsMode,
    /// Eldritch implicits (`PoE` 1) or augments (`PoE` 2). The search weighs them only when the
    /// listings keep them.
    pub added: TradeModsMode,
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
}

/// The prices that a search finds.
#[derive(Debug, Clone, PartialEq)]
pub struct TradePriceFilter {
    /// The highest amount. `None` for any amount.
    pub max: Option<f64>,
    /// The `price` option of the trade site: a currency such as `divine`, or a group such as
    /// `exalted_divine`. `None` finds prices in each currency, by their equivalent value in the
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
    /// The eldritch implicits that the search weighs when the listings keep them (`PoE` 1).
    pub eldritch: EldritchMods,
    /// Finds mirrored items too.
    pub include_mirrored: bool,
    /// How the sellers trade.
    pub status: TradeStatus,
    /// The prices of the listings.
    pub price: Option<TradePriceFilter>,
    /// The highest required level.
    pub max_level: Option<u32>,
    /// The lowest Runic Ward on the item (`PoE` 2).
    pub min_ward: Option<u32>,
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
    /// What the search does with the mods that the buyer can change on the listings.
    pub result_mods: TradeResultMods,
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
            price: None,
            max_level: None,
            min_ward: None,
            sockets: None,
            links: None,
            account: None,
            required_mods: Vec::new(),
            blocked_mods: Vec::new(),
            result_mods: TradeResultMods::default(),
        }
    }
}
