//! The filters for the values that the game computes: the DPS of a weapon, the defences of
//! armour, and the properties of a map.

use pob_core::Game;

use super::super::matching::StatIndex;
use super::filter::{FilterKey, FilterTarget, PriceFilter};
use super::mods::FoundMod;
use crate::views::items::clipboard::game_item::{GameItem, GameItemState};

/// The trade site compares weapons and armour as if they have at least this quality.
const SITE_QUALITY: u32 = 20;

/// The property that only a weapon has.
const ATTACK_SPEED: &str = "Attacks per Second";

/// The mods that raise the attack damage of a weapon itself.
const WEAPON_DAMAGE_MODS: [&str; 6] = [
    "adds # to # physical damage",
    "adds # to # fire damage",
    "adds # to # cold damage",
    "adds # to # lightning damage",
    "adds # to # chaos damage",
    "#% increased physical damage",
];

/// The other mods that the DPS, the attack speed, and the critical hit chance of a weapon already
/// have in them.
const WEAPON_OTHER_MODS: [&str; 4] = [
    "#% increased attack speed",
    "#% increased critical strike chance",
    "#% increased critical hit chance",
    "#% to critical hit chance",
];

/// The mods that the defences of armour already have in them.
const ARMOUR_MODS: [&str; 15] = [
    "# to armour",
    "# to evasion rating",
    "# to armour and evasion rating",
    "# to maximum energy shield",
    "# to ward",
    "# to maximum runic ward",
    "#% increased armour",
    "#% increased evasion rating",
    "#% increased energy shield",
    "#% increased armour and evasion",
    "#% increased armour and energy shield",
    "#% increased evasion and energy shield",
    "#% increased armour, evasion and energy shield",
    "#% increased ward",
    "#% increased runic ward",
];

/// The mods that the spirit of a sceptre already has in it.
const SPIRIT_MODS: [&str; 1] = ["#% increased spirit"];

const ELEMENTAL_DAMAGE: [&str; 4] = [
    "Elemental Damage",
    "Fire Damage",
    "Cold Damage",
    "Lightning Damage",
];

/// The defences: the label of the game, the name for the user, and the key of the trade site.
const DEFENCES: [(&str, &str, &str); 5] = [
    ("Armour", "Armour", "ar"),
    ("Evasion Rating", "Evasion rating", "ev"),
    ("Energy Shield", "Energy shield", "es"),
    ("Ward", "Ward", "ward"),
    ("Runic Ward", "Runic ward", "ward"),
];

/// The properties of a map: the label of the game, the name for the user, and the key.
const POE1_MAP: [(&str, &str, &str); 4] = [
    ("Item Quantity", "Item quantity", "map_iiq"),
    ("Item Rarity", "Item rarity", "map_iir"),
    ("Monster Pack Size", "Pack size", "map_packsize"),
    ("Atlas Drops", "Atlas drops", "map_bonus"),
];
const POE2_MAP: [(&str, &str, &str); 6] = [
    ("Item Rarity", "Item rarity", "map_iir"),
    ("Pack Size", "Pack size", "map_packsize"),
    (
        "Monster Effectiveness",
        "Monster effectiveness",
        "map_magic_monsters",
    ),
    ("Monster Rarity", "Monster rarity", "map_rare_monsters"),
    ("Waystone Drop Chance", "Waystone drop chance", "map_bonus"),
    ("Revives Available", "Revives", "map_revives"),
];

/// The pseudo stats of a `PoE` 1 map: the label of the game, the name for the user, and whether
/// the filter starts on.
const POE1_MAP_STATS: [(&str, &str, bool); 4] = [
    ("More Maps", "More maps", false),
    ("More Threads", "More threads", true),
    ("More Currency", "More currency", true),
    ("More Divination Cards", "More divination cards", true),
];

/// The pseudo stat texts of `POE1_MAP_STATS`.
#[cfg(test)]
pub(super) fn map_stat_texts() -> impl Iterator<Item = String> {
    POE1_MAP_STATS
        .into_iter()
        .map(|(label, ..)| format!("{label}: #%"))
}

/// The mods of all tables.
#[cfg(test)]
pub(super) fn local_mods() -> impl Iterator<Item = &'static str> {
    WEAPON_DAMAGE_MODS
        .into_iter()
        .chain(WEAPON_OTHER_MODS)
        .chain(ARMOUR_MODS)
        .chain(SPIRIT_MODS)
}

/// Whether `mods` has a mod that raises the attack damage of a weapon itself.
pub(super) fn has_attack_damage_mod(mods: &[FoundMod]) -> bool {
    mods.iter()
        .any(|found| WEAPON_DAMAGE_MODS.contains(&found.stat.pattern.as_str()))
}

/// The patterns of the mods that the properties of `item` already have in them.
pub(super) fn mods_in_properties(item: &GameItem) -> Vec<&'static str> {
    let has = |label: &str| item.property(label).is_some();
    let mut mods = Vec::new();
    if has(ATTACK_SPEED) {
        mods.extend(WEAPON_DAMAGE_MODS);
        mods.extend(WEAPON_OTHER_MODS);
    }
    if DEFENCES.iter().any(|(label, ..)| has(label)) {
        mods.extend(ARMOUR_MODS);
    }
    if has("Spirit") {
        mods.extend(SPIRIT_MODS);
    }
    mods
}

/// The filters for the DPS or the defences of `item`. `selected` tells whether pobrs selects the
/// main defences and spirit, and `select_dps` tells whether it selects `Total DPS`.
pub(super) fn property_filters(
    game: Game,
    item: &GameItem,
    selected: bool,
    select_dps: bool,
) -> Vec<PriceFilter> {
    let mut filters = weapon_filters(game, item, selected, select_dps);
    let group = match game {
        Game::Poe1 => "armour_filters",
        Game::Poe2 => "equipment_filters",
    };
    let quality = quality_factor(game, item);
    for (label, text, key) in DEFENCES {
        if let Some(value) = property(item, label) {
            let key = FilterKey(group, key);
            // The trade site has whole numbers for the defences. A product such as 400 × 1.2 can be
            // a little less than its whole number.
            let value = (value * quality + 1e-6).floor();
            filters.push(as_good_as(text, selected, value, key));
        }
    }
    for label in ["Chance to Block", "Block chance"] {
        if let Some(value) = property(item, label) {
            let key = FilterKey(group, "block");
            filters.push(as_good_as("Block chance", false, value, key));
        }
    }
    filters
}

fn weapon_filters(
    game: Game,
    item: &GameItem,
    selected: bool,
    select_dps: bool,
) -> Vec<PriceFilter> {
    let group = match game {
        Game::Poe1 => "weapon_filters",
        Game::Poe2 => "equipment_filters",
    };
    let mut filters = Vec::new();
    // A sceptre of `PoE` 2 has no attack.
    if let Some(spirit) = property(item, "Spirit") {
        let key = FilterKey(group, "spirit");
        filters.push(as_good_as("Spirit", selected, spirit, key));
    }
    let Some(speed) = property(item, ATTACK_SPEED) else {
        return filters;
    };
    let physical = damage(item, "Physical Damage") * quality_factor(game, item) * speed;
    let elemental: f64 = ELEMENTAL_DAMAGE
        .iter()
        .map(|label| damage(item, label))
        .sum();
    let elemental = elemental * speed;
    let total = physical + elemental + damage(item, "Chaos Damage") * speed;
    let mut push = |text: &str, on: bool, value: f64, key: &'static str| {
        filters.push(as_good_as(text, on, value, FilterKey(group, key)));
    };
    push("Total DPS", select_dps, total, "dps");
    for (text, value, key) in [
        ("Physical DPS", physical, "pdps"),
        ("Elemental DPS", elemental, "edps"),
    ] {
        // A part that is the whole DPS says nothing more.
        if value > 0.0 && value < total {
            push(text, false, value, key);
        }
    }
    let critical = match game {
        Game::Poe1 => ("Critical Strike Chance", "Critical strike chance"),
        Game::Poe2 => ("Critical Hit Chance", "Critical hit chance"),
    };
    if let Some(chance) = property(item, critical.0) {
        let target = FilterTarget::Property(FilterKey(group, "crit"));
        filters.push(PriceFilter::with_decimals(
            critical.1, false, chance, false, target,
        ));
    }
    let target = FilterTarget::Property(FilterKey(group, "aps"));
    filters.push(PriceFilter::with_decimals(
        "Attacks per second",
        false,
        speed,
        false,
        target,
    ));
    if let Some(time) = property(item, "Reload Time") {
        let target = FilterTarget::Property(FilterKey(group, "reload_time"));
        filters.push(PriceFilter::with_decimals(
            "Reload time",
            false,
            time,
            true,
            target,
        ));
    }
    filters
}

/// The filters for the tier and the properties of a map.
pub(super) fn map_filters(game: Game, item: &GameItem, index: &StatIndex) -> Vec<PriceFilter> {
    let group = "map_filters";
    let tier = item
        .facts
        .map_tier
        .map(|tier| super::facts::map_tier(game, tier));
    let properties = match game {
        Game::Poe1 => &POE1_MAP[..],
        Game::Poe2 => &POE2_MAP[..],
    };
    let properties = properties.iter().filter_map(|(label, text, key)| {
        Some(as_good_as(
            text,
            false,
            property(item, label)?,
            FilterKey(group, key),
        ))
    });
    let stats = (game == Game::Poe1)
        .then_some(&POE1_MAP_STATS[..])
        .into_iter()
        .flatten()
        .filter_map(|(label, text, on)| {
            let value = property(item, label)?;
            let id = index.pseudo(&format!("{label}: #%"))?.to_owned();
            let target = FilterTarget::Stats {
                ids: vec![id],
                invert: false,
            };
            Some(PriceFilter::as_good_as(*text, *on, value, false, target))
        });
    // The reward of a Valdo map is a unique item with a foil look.
    let reward = item.property("Reward");
    let reward = reward.and_then(|reward| reward.strip_prefix("Foil "));
    let reward = reward.map(|reward| {
        let key = FilterKey(group, "map_completion_reward");
        let target = FilterTarget::Choice(key, reward.to_owned().into());
        PriceFilter::fixed(format!("Reward: {reward}"), true, target).fact()
    });
    tier.into_iter()
        .chain(reward)
        .chain(properties)
        .chain(stats)
        .collect()
}

fn as_good_as(text: &str, on: bool, value: f64, key: FilterKey) -> PriceFilter {
    PriceFilter::as_good_as(text, on, value, false, FilterTarget::Property(key))
}

/// How much more physical damage and defences the item has with the quality of the trade site.
/// Quality multiplies the value that the text has. A corrupted `PoE` 2 item cannot get quality.
fn quality_factor(game: Game, item: &GameItem) -> f64 {
    let quality = item.facts.quality.unwrap_or(0);
    let is_final = game == Game::Poe2 && item.facts.has(GameItemState::Corrupted);
    if is_final || item.text.contains("Quality does not increase") {
        return 1.0;
    }
    f64::from(100 + quality.max(SITE_QUALITY)) / f64::from(100 + quality)
}

/// The number of a line such as `Critical Strike Chance: 7.30% (augmented)`.
fn property(item: &GameItem, label: &str) -> Option<f64> {
    number(item.property(label)?)
}

/// The average damage of a line such as `Elemental Damage: 27-36 (fire), 1,005-1,082 (cold)`.
fn damage(item: &GameItem, label: &str) -> f64 {
    let ranges = item.property(label).unwrap_or_default().split(", ");
    ranges
        .filter_map(|range| {
            let (low, high) = range.split_once('-')?;
            Some(f64::midpoint(number(low)?, number(high)?))
        })
        .sum()
}

/// The number at the start of `text`.
fn number(text: &str) -> Option<f64> {
    let digits: String = text
        .trim_start_matches('+')
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
        .filter(|c| *c != ',')
        .collect();
    digits.parse().ok()
}
