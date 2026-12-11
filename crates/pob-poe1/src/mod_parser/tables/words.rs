//! Small lookup tables: damage types, suffixes, penetration, and resources.

use crate::mod_parser::scan::Entry;

/// Returns the stat prefix of a damage type word (`dmgTypes`).
pub(in crate::mod_parser) fn damage_type(word: &str) -> Option<&'static str> {
    Some(match word {
        "physical" => "Physical",
        "lightning" => "Lightning",
        "cold" => "Cold",
        "fire" => "Fire",
        "chaos" => "Chaos",
        _ => return None,
    })
}

/// Every damage type.
pub(in crate::mod_parser) const DAMAGE_TYPES: [&str; 5] =
    ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// Stat name suffixes that follow a value (`suffixTypes`).
pub(in crate::mod_parser) static SUFFIXES: &[Entry<&str>] = &[
    ("as extra lightning damage", "GainAsLightning"),
    ("added as lightning damage", "GainAsLightning"),
    ("gained as extra lightning damage", "GainAsLightning"),
    ("as extra cold damage", "GainAsCold"),
    ("added as cold damage", "GainAsCold"),
    ("gained as extra cold damage", "GainAsCold"),
    ("as extra fire damage", "GainAsFire"),
    ("added as fire damage", "GainAsFire"),
    ("gained as extra fire damage", "GainAsFire"),
    ("as extra chaos damage", "GainAsChaos"),
    ("added as chaos damage", "GainAsChaos"),
    ("gained as extra chaos damage", "GainAsChaos"),
    ("converted to lightning", "ConvertToLightning"),
    ("converted to lightning damage", "ConvertToLightning"),
    ("converted to cold damage", "ConvertToCold"),
    ("converted to fire damage", "ConvertToFire"),
    ("converted to fire", "ConvertToFire"),
    ("converted to chaos damage", "ConvertToChaos"),
    ("added as energy shield", "GainAsEnergyShield"),
    ("as extra maximum energy shield", "GainAsEnergyShield"),
    ("converted to energy shield", "ConvertToEnergyShield"),
    ("as extra armour", "GainAsArmour"),
    ("as physical damage", "AsPhysical"),
    ("as lightning damage", "AsLightning"),
    ("as cold damage", "AsCold"),
    ("as fire damage", "AsFire"),
    ("as fire", "AsFire"),
    ("as chaos damage", "AsChaos"),
    ("leeched as life and mana", "Leech"),
    ("leeched as life", "LifeLeech"),
    ("is leeched as life", "LifeLeech"),
    ("leeched as mana", "ManaLeech"),
    ("is leeched as mana", "ManaLeech"),
    ("leeched as energy shield", "EnergyShieldLeech"),
    ("is leeched as energy shield", "EnergyShieldLeech"),
];

/// Penetration targets (`penTypes`).
pub(in crate::mod_parser) static PENETRATION: &[Entry<&str>] = &[
    ("lightning resistance", "LightningPenetration"),
    ("cold resistance", "ColdPenetration"),
    ("fire resistance", "FirePenetration"),
    ("elemental resistance", "ElementalPenetration"),
    ("elemental resistances", "ElementalPenetration"),
    ("chaos resistance", "ChaosPenetration"),
];

/// Resources of a regeneration, loss, or cost, without `maximum ` (`resourceTypes`).
static RESOURCES: &[(&str, &[&str])] = &[
    ("life", &["Life"]),
    ("mana", &["Mana"]),
    ("energy shield", &["EnergyShield"]),
    ("life and mana", &["Life", "Mana"]),
    ("life and energy shield", &["Life", "EnergyShield"]),
    ("life, mana and energy shield", ALL),
    ("life, energy shield and mana", ALL),
    ("mana and life", &["Life", "Mana"]),
    ("mana and energy shield", &["Mana", "EnergyShield"]),
    ("mana, life and energy shield", ALL),
    ("mana, energy shield and life", ALL),
    ("energy shield and life", &["Life", "EnergyShield"]),
    ("energy shield and mana", &["Mana", "EnergyShield"]),
    ("energy shield, life and mana", ALL),
    ("energy shield, mana and life", ALL),
    ("rage", &["Rage"]),
];

const ALL: &[&str] = &["Life", "Mana", "EnergyShield"];

/// Stat names of a resource, with or without `maximum `.
pub(in crate::mod_parser) fn resources(text: &str) -> Option<&'static [&'static str]> {
    let text = text.strip_prefix("maximum ").unwrap_or(text);
    RESOURCES.iter().find(|(k, _)| *k == text).map(|(_, v)| *v)
}

/// Finds the first resource that a cost line names.
pub(in crate::mod_parser) static COSTS: &[Entry<&[&str]>] = RESOURCES;
