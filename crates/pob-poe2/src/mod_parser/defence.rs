//! Armour defence wordings (`ModParser.lua:2667-2683`).

use pob_core::mod_db::{Mod, ModTag, ModType};

use super::ParseResult;

/// Defence and resource names of `gain #% of <source> as extra <target>` lines.
const RESOURCES: &[(&str, &str)] = &[
    ("armour", "Armour"),
    ("evasion rating", "Evasion"),
    ("energy shield", "EnergyShield"),
    ("maximum energy shield", "EnergyShield"),
    ("maximum life", "Life"),
    ("maximum mana", "Mana"),
];

/// Parses `defend with #% of armour [while not on low energy shield | while you have energy
/// shield | during effect]` into an `ArmourDefense` maximum. The mod holds the part above 100%.
pub(super) fn parse_defend_with_armour(lower: &str) -> Option<ParseResult> {
    let rest = lower.strip_prefix("defend with ")?;
    let (percent, condition) = rest.split_once("% of armour")?;
    let value = percent.parse::<f64>().ok()?.max(0.0) - 100.0;
    let mut armour_defense = Mod::number("ArmourDefense", ModType::Max, value);
    match condition.trim() {
        "" | "during effect" => {}
        "while not on low energy shield" => {
            armour_defense = armour_defense
                .with_source("Armour and Energy Shield Mastery")
                .with_tag(ModTag::not_condition("LowEnergyShield"));
        }
        "while you have energy shield" => {
            armour_defense = armour_defense.with_tag(ModTag::condition("HaveEnergyShield"));
        }
        _ => return None,
    }
    Some(ParseResult {
        mods: vec![armour_defense],
        unparsed_remainder: None,
    })
}

/// Parses `gain #% of <defence> as extra <defence>` (`ModParser.lua:6424-6429`). Damage types
/// are read elsewhere.
pub(super) fn parse_defence_gain_as(lower: &str) -> Option<ParseResult> {
    let (percent, rest) = lower.strip_prefix("gain ")?.split_once("% of ")?;
    let (source, target) = rest.split_once(" as extra ")?;
    let lookup = |text: &str| RESOURCES.iter().find(|(n, _)| *n == text).map(|(_, s)| *s);
    let (source, target) = (lookup(source)?, lookup(target)?);
    let value = percent.parse::<f64>().ok()?;
    Some(ParseResult {
        mods: vec![Mod::number(
            &format!("{source}GainAs{target}"),
            ModType::Base,
            value,
        )],
        unparsed_remainder: None,
    })
}

/// Reads `[item] <defence> on equipped <slot>` after a `per #` and returns the stat of the slot
/// (`ArmourOnGloves`) and the rest of the line (`ModParser.lua:1627-1638`).
pub(super) fn per_equipped_item(after: &str) -> Option<(String, &str)> {
    let after = after.strip_prefix("item ").unwrap_or(after);
    let (kind, rest) = [
        ("armour", "Armour"),
        ("evasion rating", "Evasion"),
        ("evasion", "Evasion"),
        ("energy shield", "EnergyShield"),
    ]
    .into_iter()
    .find_map(|(text, kind)| Some((kind, after.strip_prefix(text)?)))?;
    let rest = rest.strip_prefix(" on equipped ")?;
    let (slot, tail) = [
        ("helmet", "Helmet"),
        ("gloves", "Gloves"),
        ("boots", "Boots"),
        ("body armour", "Body Armour"),
        ("armour items", "AllArmourItems"),
    ]
    .into_iter()
    .find_map(|(text, slot)| Some((slot, rest.strip_prefix(text)?)))?;
    Some((format!("{kind}On{slot}"), tail))
}
