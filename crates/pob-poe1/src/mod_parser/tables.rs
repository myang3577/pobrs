//! Small lookup tables: damage types, suffixes, penetration, and resources.

use super::spec::TextEntry as E;

/// Damage type words and the stat prefix they map to (`dmgTypes`).
pub(super) static DAMAGE_TYPES: &[(&str, &str)] = &[
    ("physical", "Physical"),
    ("lightning", "Lightning"),
    ("cold", "Cold"),
    ("fire", "Fire"),
    ("chaos", "Chaos"),
];

/// Returns the stat prefix of a damage type word.
pub(super) fn damage_type(word: &str) -> Option<&'static str> {
    DAMAGE_TYPES
        .iter()
        .find(|(w, _)| *w == word)
        .map(|(_, p)| *p)
}

/// Stat name suffixes that follow a value (`suffixTypes`).
pub(super) static SUFFIXES: &[E] = &[
    E("as extra lightning damage", &["GainAsLightning"]),
    E("added as lightning damage", &["GainAsLightning"]),
    E("gained as extra lightning damage", &["GainAsLightning"]),
    E("as extra cold damage", &["GainAsCold"]),
    E("added as cold damage", &["GainAsCold"]),
    E("gained as extra cold damage", &["GainAsCold"]),
    E("as extra fire damage", &["GainAsFire"]),
    E("added as fire damage", &["GainAsFire"]),
    E("gained as extra fire damage", &["GainAsFire"]),
    E(
        "as extra damage of each element",
        &["GainAsLightning", "GainAsCold", "GainAsFire"],
    ),
    E("as extra chaos damage", &["GainAsChaos"]),
    E("added as chaos damage", &["GainAsChaos"]),
    E("gained as extra chaos damage", &["GainAsChaos"]),
    E("converted to lightning", &["ConvertToLightning"]),
    E("converted to lightning damage", &["ConvertToLightning"]),
    E("converted to cold damage", &["ConvertToCold"]),
    E("converted to fire damage", &["ConvertToFire"]),
    E("converted to fire", &["ConvertToFire"]),
    E("converted to chaos damage", &["ConvertToChaos"]),
    E("added as energy shield", &["GainAsEnergyShield"]),
    E("as extra maximum energy shield", &["GainAsEnergyShield"]),
    E("converted to energy shield", &["ConvertToEnergyShield"]),
    E("as extra armour", &["GainAsArmour"]),
    E("as physical damage", &["AsPhysical"]),
    E("as lightning damage", &["AsLightning"]),
    E("as cold damage", &["AsCold"]),
    E("as fire damage", &["AsFire"]),
    E("as fire", &["AsFire"]),
    E("as chaos damage", &["AsChaos"]),
    E("leeched as life and mana", &["Leech"]),
    E("leeched as life", &["LifeLeech"]),
    E("is leeched as life", &["LifeLeech"]),
    E("leeched as mana", &["ManaLeech"]),
    E("is leeched as mana", &["ManaLeech"]),
    E("leeched as energy shield", &["EnergyShieldLeech"]),
    E("is leeched as energy shield", &["EnergyShieldLeech"]),
];

/// Penetration targets (`penTypes`).
pub(super) static PENETRATION: &[E] = &[
    E("lightning resistance", &["LightningPenetration"]),
    E("cold resistance", &["ColdPenetration"]),
    E("fire resistance", &["FirePenetration"]),
    E("elemental resistance", &["ElementalPenetration"]),
    E("elemental resistances", &["ElementalPenetration"]),
    E("chaos resistance", &["ChaosPenetration"]),
];

/// Resources that regenerate (`resourceTypes`, with and without `maximum `).
pub(super) static RESOURCES: &[(&str, &[&str])] = &[
    ("life", &["Life"]),
    ("mana", &["Mana"]),
    ("energy shield", &["EnergyShield"]),
    ("life and mana", &["Life", "Mana"]),
    ("life and energy shield", &["Life", "EnergyShield"]),
    (
        "life, mana and energy shield",
        &["Life", "Mana", "EnergyShield"],
    ),
    (
        "life, energy shield and mana",
        &["Life", "Mana", "EnergyShield"],
    ),
    ("mana and life", &["Life", "Mana"]),
    ("mana and energy shield", &["Mana", "EnergyShield"]),
    (
        "mana, life and energy shield",
        &["Life", "Mana", "EnergyShield"],
    ),
    (
        "mana, energy shield and life",
        &["Life", "Mana", "EnergyShield"],
    ),
    ("energy shield and life", &["Life", "EnergyShield"]),
    ("energy shield and mana", &["Mana", "EnergyShield"]),
    (
        "energy shield, life and mana",
        &["Life", "Mana", "EnergyShield"],
    ),
    (
        "energy shield, mana and life",
        &["Life", "Mana", "EnergyShield"],
    ),
    ("rage", &["Rage"]),
];

/// Returns the resource stat names for `text`, with or without a `maximum ` prefix.
pub(super) fn resources(text: &str) -> Option<&'static [&'static str]> {
    let text = text.strip_prefix("maximum ").unwrap_or(text);
    RESOURCES.iter().find(|(k, _)| *k == text).map(|(_, v)| *v)
}
