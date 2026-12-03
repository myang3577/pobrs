//! Lines with fixed wording that name their own mods (`specialModList` upstream).

use pob_core::mod_db::{Mod, ModType};

use super::ParseResult;

/// Mods of a line with a fixed wording. `#` in a template stands for a number.
enum Special {
    /// One `Base` mod per name, valued with the number of the line.
    Base(&'static [&'static str]),
    /// One `Base` mod per name, with a fixed value.
    Fixed(&'static [(&'static str, f64)]),
    /// An `Override` mod with a fixed value, and optional flags.
    Override(&'static str, f64, &'static [&'static str]),
    /// Flags only.
    Flags(&'static [&'static str]),
}

/// Fixed wordings, in lower case.
static SPECIALS: &[(&str, Special)] = &[
    (
        "convert #% of maximum energy shield to maximum mana",
        Special::Base(&["EnergyShieldConvertToMana"]),
    ),
    (
        "converts all energy shield to mana",
        Special::Fixed(&[("EnergyShieldConvertToMana", 100.0)]),
    ),
    (
        "#% of maximum life converted to energy shield",
        Special::Base(&["LifeConvertToEnergyShield"]),
    ),
    (
        "convert all armour to evasion rating",
        Special::Fixed(&[("ArmourConvertToEvasion", 100.0)]),
    ),
    (
        "converts all evasion rating to armour",
        Special::Fixed(&[("EvasionConvertToArmour", 100.0)]),
    ),
    ("removes all mana", Special::Override("Mana", 0.0, &[])),
    ("you have no mana", Special::Override("Mana", 0.0, &[])),
    (
        "removes all mana. spend life instead of mana for skills",
        Special::Override("Mana", 0.0, &["CostLifeInsteadOfMana"]),
    ),
    ("maximum life is 1", Special::Flags(&["ChaosInoculation"])),
    (
        "all damage is taken from mana before life",
        Special::Fixed(&[("DamageTakenFromManaBeforeLife", 100.0)]),
    ),
    (
        "inherent life granted by strength is halved",
        Special::Flags(&["HalvesLifeFromStrength"]),
    ),
    (
        "has +# to evasion rating per player level",
        Special::Base(&["EvasionPerLevel"]),
    ),
    (
        "has +# to maximum energy shield per player level",
        Special::Base(&["EnergyShieldPerLevel"]),
    ),
    (
        "cannot have energy shield",
        Special::Flags(&["CannotHaveES"]),
    ),
];

/// Reads the number of `line` for a `template` with one `#`. A template without `#` gives 0.
fn match_template(line: &str, template: &str) -> Option<f64> {
    let Some((head, tail)) = template.split_once('#') else {
        return (line == template).then_some(0.0);
    };
    let number = line.strip_prefix(head)?.strip_suffix(tail)?;
    number.strip_prefix('+').unwrap_or(number).parse().ok()
}

/// Parses a line with a fixed wording. Returns `None` for other lines.
pub(super) fn parse_special_line(lower: &str) -> Option<ParseResult> {
    let (special, number) = SPECIALS
        .iter()
        .find_map(|(template, special)| Some((special, match_template(lower, template)?)))?;
    let mods = match special {
        Special::Base(names) => names
            .iter()
            .map(|name| Mod::number(name, ModType::Base, number))
            .collect(),
        Special::Fixed(list) => list
            .iter()
            .map(|(name, value)| Mod::number(name, ModType::Base, *value))
            .collect(),
        Special::Override(name, value, flags) => {
            let mut mods = vec![Mod::number(name, ModType::Override, *value)];
            mods.extend(flags.iter().map(|flag| Mod::flag(flag)));
            mods
        }
        Special::Flags(flags) => flags.iter().map(|flag| Mod::flag(flag)).collect(),
    };
    Some(ParseResult {
        mods,
        unparsed_remainder: None,
    })
}
