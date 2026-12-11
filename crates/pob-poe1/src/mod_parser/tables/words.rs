//! Small lookup tables: damage types and resources.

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
