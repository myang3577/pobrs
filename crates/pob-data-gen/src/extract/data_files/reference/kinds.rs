//! The category and the kind of an item that the currency exchange does not have. The exchange
//! names the kinds of the other items.

use pob_core::Game;

use crate::reference::ReferenceCategory;
use crate::reference::ReferenceCategory::{Currency, Fragments};

/// The start of an item ID after `Metadata/Items/`, and the kind of its items. The first match
/// counts.
type Kinds = &'static [(&'static str, ReferenceCategory, &'static str)];

/// The class of the keys of the Reliquary.
pub(super) const VAULT_KEY: &str = "VaultKey";
pub(super) const RELIQUARY_KEYS: &str = "Reliquary Keys";

/// The end of the title of a kind that the game no longer has. These kinds come last.
pub(super) const LEGACY: &str = "(legacy)";

/// The title of the scarabs, which no longer drop.
pub(super) const SCARABS: &str = "Scarabs (legacy)";

/// The title of the Bestiary lures, whose IDs start as the one of a scarab.
const LURES: &str = "Lures";

const POE1: Kinds = &[
    ("Scarabs/ScarabBeasts4a", Fragments, LURES),
    ("Scarabs/ScarabBeasts4b", Fragments, LURES),
    ("Scarabs/ScarabBeasts4c", Fragments, LURES),
    ("Scarabs/ScarabBeasts4d", Fragments, LURES),
    ("Scarabs/", Fragments, SCARABS),
    ("MapFragments/Maven/", Fragments, "Invitations"),
    ("MapFragments/Primordial/", Fragments, "Invitations"),
    ("MapFragments/Breach", Fragments, "Breachstones"),
    ("MapFragments/CurrencyBreach", Fragments, "Breachstones"),
    ("UniqueFragments/", Fragments, "Unique Item Pieces"),
    ("MemoryLines/", Fragments, "Memories"),
    ("AtlasUpgrades/", Fragments, "Watchstones"),
    ("Leaguestones/", Fragments, "Leaguestones"),
    ("Classic/", Fragments, "Leaguestones"),
    ("Expedition/ExpeditionLogbook", Fragments, "Expedition"),
    ("Expedition/", Currency, "Expedition Artifacts"),
    ("Currency/Bestiary/", Currency, "Nets"),
    ("Currency/ScoutingReports/", Currency, "Scouting Reports"),
    ("Currency/SanctumCurrency", Currency, "Invocations"),
    ("Currency/CurrencyIncursionVial", Currency, "Vials"),
    ("Currency/KalguuranRune", Currency, "Kalguuran Runes"),
    ("Currency/AncestralOmen", Currency, "Omens"),
    ("Currency/Astrolabe", Currency, "Astrolabes"),
    ("Currency/CurrencyAfflictionOrb", Currency, "Delirium Orbs"),
    ("Currency/CurrencyBreachUpgrade", Currency, "Breach"),
    ("Currency/CurrencyBreach", Fragments, "Breachstones"),
    ("Currency/CurrencyStackedScarab", Currency, "Threads"),
    (
        "Currency/SentinelCurrency",
        Currency,
        "Recombinators and Power Cores",
    ),
    ("Chayula/", Currency, "Wombgifts"),
    ("Deepwater/", Currency, "Deepwater"),
    ("MapFragments/", Fragments, "Other Fragments"),
    ("Sanctum/SanctumKey", Fragments, "Other Fragments"),
    ("Incursion/", Fragments, "Other Fragments"),
    ("Ultimatum/", Fragments, "Other Fragments"),
    ("Lake/", Fragments, "Other Fragments"),
];

/// The `PoE` 2 client still has many items of `PoE` 1, so only these items without trade count.
const POE2: Kinds = &[
    (
        "Expedition/ExpeditionVendorCurrency",
        Currency,
        "Expedition Artifacts",
    ),
    ("Currency/CurrencyRefreshExpedition", Currency, "Expedition"),
    ("Currency/CurrencyExpeditionShard", Fragments, "Expedition"),
    ("Currency/CurrencyRitualShard", Fragments, "Ritual"),
    ("Currency/CurrencySetKalguuranSkillGem", Currency, "Fluxes"),
    ("Currency/CurrencyVerisiumMetal", Currency, "Verisium"),
    ("Currency/ConquerorsReforge", Currency, "Conquerors"),
    ("Currency/OmenRecombination", Currency, "Omens"),
    ("Currency/Atlas/VaalAtlasKey", Fragments, "Other Fragments"),
    ("Brequel/Fruit", Currency, "Wombgifts"),
    ("Sanctum/SanctumKey", Fragments, "Trial Keys"),
    ("Sanctum/SanctumBronzeKey", Fragments, "Trial Keys"),
    ("Sanctum/SanctumSilverKey", Fragments, "Trial Keys"),
    ("Sanctum/SanctumGoldKey", Fragments, "Trial Keys"),
    ("Pinnacle/", Fragments, "Pinnacle Fragments"),
    ("TowerAugment/", Fragments, "Tablets"),
    (
        "Ultimatum/UltimatumKeyNew",
        Fragments,
        "Ultimatum Fragments",
    ),
];

/// The kind of a divination card without trade.
pub(super) const OTHER_CARDS: &str = "Other Divination Cards";

/// The kind of the divination cards that the game has turned off.
pub(super) const DISABLED_CARDS: &str = "Divination Cards (legacy)";

/// The category and the kind of the item `id` of `game`, which the currency exchange does not have.
/// `None` for an item that the page does not show.
pub(super) fn untraded_kind(
    game: Game,
    id: &str,
    class: &str,
) -> Option<(ReferenceCategory, &'static str)> {
    let id = id.strip_prefix("Metadata/Items/")?;
    let kinds = match game {
        Game::Poe1 => POE1,
        Game::Poe2 => POE2,
    };
    if game == Game::Poe1 && class == VAULT_KEY {
        return Some((Fragments, RELIQUARY_KEYS));
    }
    let known = kinds.iter().find(|(start, ..)| id.starts_with(start));
    if let Some((_, category, kind)) = known {
        return Some((*category, *kind));
    }
    match (game, class) {
        (Game::Poe1, "Incubator" | "IncubatorStackable") => Some((Currency, "Incubators")),
        (Game::Poe1, "StackableCurrency") => Some((Currency, "Other Currency")),
        _ => None,
    }
}
