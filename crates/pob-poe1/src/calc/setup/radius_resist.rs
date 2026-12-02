//! "Passives granting <resistance> or all Elemental Resistances in Radius also grant ..." lines of
//! Foulborn jewels (`jewelOtherFuncs` in `ModParser.lua`).

use pob_core::mod_db::ModType;

use super::radius_funcs::{Convert, Func};

const FIRE: &[&str] = &["FireResist", "ElementalResist"];
const COLD: &[&str] = &["ColdResist", "ElementalResist"];
const LIGHTNING: &[&str] = &["LightningResist", "ElementalResist"];

/// Resistance word, source stats, effect text, destination stat, and destination type.
type Row = (
    &'static str,
    &'static [&'static str],
    &'static str,
    &'static str,
    ModType,
);

const ROWS: [Row; 15] = [
    (
        "lightning",
        LIGHTNING,
        "chance to block spell damage",
        "SpellBlockChance",
        ModType::Base,
    ),
    (
        "lightning",
        LIGHTNING,
        "chance to block spells",
        "SpellBlockChance",
        ModType::Base,
    ),
    (
        "lightning",
        LIGHTNING,
        "increased maximum energy shield",
        "EnergyShield",
        ModType::Inc,
    ),
    (
        "lightning",
        LIGHTNING,
        "lightning damage converted to chaos damage",
        "LightningDamageConvertToChaos",
        ModType::Base,
    ),
    (
        "cold",
        COLD,
        "chance to dodge attacks",
        "AttackDodgeChance",
        ModType::Base,
    ),
    (
        "cold",
        COLD,
        "chance to dodge attack hits",
        "AttackDodgeChance",
        ModType::Base,
    ),
    (
        "cold",
        COLD,
        "chance to suppress spell damage",
        "SpellSuppressionChance",
        ModType::Base,
    ),
    ("cold", COLD, "increased maximum mana", "Mana", ModType::Inc),
    (
        "cold",
        COLD,
        "cold damage converted to chaos damage",
        "ColdDamageConvertToChaos",
        ModType::Base,
    ),
    (
        "fire",
        FIRE,
        "chance to block attack damage",
        "BlockChance",
        ModType::Base,
    ),
    (
        "fire",
        FIRE,
        "chance to block",
        "BlockChance",
        ModType::Base,
    ),
    ("fire", FIRE, "increased maximum life", "Life", ModType::Inc),
    (
        "fire",
        FIRE,
        "fire damage converted to chaos damage",
        "FireDamageConvertToChaos",
        ModType::Base,
    ),
    (
        "cold",
        COLD,
        "chance to dodge attack",
        "AttackDodgeChance",
        ModType::Base,
    ),
    (
        "lightning",
        LIGHTNING,
        "chance to block spell",
        "SpellBlockChance",
        ModType::Base,
    ),
];

/// Parses a lowercase line. The jewel text wraps the line, so the caller joins it first.
pub(super) fn parse(line: &str) -> Option<Func> {
    let rest = line.strip_prefix("passives granting ")?;
    let (resist, rest) =
        rest.split_once(" resistance or all elemental resistances in radius also grant ")?;
    let (effect, percent) = rest.split_once(" at ")?;
    let percent: f64 = percent
        .strip_suffix("% of its value")?
        .trim()
        .parse()
        .ok()?;
    let &(_, sources, _, dest, mod_type) =
        ROWS.iter().find(|row| row.0 == resist && row.2 == effect)?;
    Some(Func::Convert(Convert {
        sources,
        dest,
        mod_type,
        // The resistance is a base stat, and the destination can be an increase.
        source_type: ModType::Base,
        remove: false,
        factor: Some(percent / 100.0),
    }))
}
