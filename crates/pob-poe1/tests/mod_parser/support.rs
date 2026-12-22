//! Shared helpers for the parser tests.

#[path = "../common/parser.rs"]
mod common_parser;

use pob_core::mod_db::{Mod, ModDB, ModStore, ModTag, ModType};
use pob_poe1::mod_parser::{ModParser, ParseResult};

/// Returns a `PoE` 1 modifier parser built once from the committed workspace game data.
pub(crate) fn parser() -> &'static ModParser {
    common_parser::shipped_parser()
}

/// Parses one line with the shared workspace modifier parser.
pub(crate) fn parse_mod(line: &str) -> ParseResult {
    parser().parse_mod(line)
}

/// Parses one line with the shared workspace modifier parser cache.
pub(crate) fn parse_cached(line: &str) -> std::sync::Arc<ParseResult> {
    parser().parse_cached(line)
}

/// Parses a line and asserts that the whole line was understood.
pub(crate) fn parse_complete(line: &str) -> ParseResult {
    let result = parse_mod(line);
    assert_eq!(result.unparsed_remainder, None, "line: {line}");
    result
}

/// Parses a line into exactly one modifier.
pub(crate) fn single(line: &str) -> Mod {
    let mut mods = parse_complete(line).mods;
    assert_eq!(mods.len(), 1, "line: {line}");
    mods.swap_remove(0)
}

/// Asserts the name, type, and numeric value of the only modifier of a line.
pub(crate) fn assert_mod(line: &str, name: &str, mod_type: ModType, value: f64) -> Mod {
    let m = single(line);
    assert_eq!(m.name, name, "line: {line}");
    assert_eq!(m.mod_type, mod_type, "line: {line}");
    assert_eq!(m.value.as_number(), Some(value), "line: {line}");
    m
}

/// Returns the names of all modifiers of a line, in order.
pub(crate) fn names(line: &str) -> Vec<String> {
    parse_complete(line)
        .mods
        .into_iter()
        .map(|m| m.name)
        .collect()
}

/// Returns the tags of the only modifier of a line.
pub(crate) fn tags(line: &str) -> Vec<ModTag> {
    single(line).tags
}

/// A database with the modifiers of the keystone `name`.
pub(crate) fn keystone_db(name: &str) -> ModDB<'static> {
    let found = KEYSTONE_LINES
        .iter()
        .find(|(keystone, _)| *keystone == name);
    let lines = found.map_or_default(|(_, lines)| *lines);
    assert!(!lines.is_empty(), "keystone {name}");
    let mut db = ModDB::new();
    for line in lines {
        db.add_list(&parse_complete(line).mods);
    }
    db
}

/// Stat lines of keystones.
static KEYSTONE_LINES: &[(&str, &[&str])] = &[
    (
        "Chaos Inoculation",
        &["Maximum Life becomes 1, Immune to Chaos Damage"],
    ),
    (
        "Resolute Technique",
        &["Your Hits can't be Evaded", "Never deal Critical Strikes"],
    ),
    (
        "Mind Over Matter",
        &["40% of Damage is taken from Mana before Life"],
    ),
    (
        "Eldritch Battery",
        &[
            "Spend Energy Shield before Mana for Skill Mana Costs",
            "Energy Shield protects Mana instead of Life",
            "50% less Energy Shield Recharge Rate",
        ],
    ),
    (
        "Iron Reflexes",
        &["Converts all Evasion Rating to Armour. Dexterity provides no bonus to Evasion Rating"],
    ),
    (
        "Acrobatics",
        &[
            "Modifiers to Chance to Suppress Spell Damage instead apply to Chance to Dodge Spell \
             Hits at 50% of their value",
            "Maximum Chance to Dodge Spell Hits is 75%",
        ],
    ),
    (
        "Point Blank",
        &[
            "Projectile Attack Hits deal up to 30% more Damage to targets at the start of their \
             movement, dealing less Damage to targets as the projectile travels farther",
        ],
    ),
    (
        "Elemental Overload",
        &[
            "Skills that have dealt a Critical Strike in the past 8 seconds deal 40% more \
             Elemental Damage with Hits and Ailments",
            "Your Critical Strikes do not deal extra Damage",
            "Ailments never count as being from Critical Strikes",
        ],
    ),
    (
        "Ancestral Bond",
        &[
            "You can't deal Damage with Skills yourself",
            "+1 to maximum number of Summoned Totems",
        ],
    ),
    (
        "Avatar of Fire",
        &[
            "50% of Physical, Cold and Lightning Damage Converted to Fire Damage",
            "Deal no Non-Fire Damage",
        ],
    ),
    (
        "Blood Magic",
        &[
            "Removes all mana",
            "10% more maximum Life",
            "Skills Cost Life instead of Mana",
            "Skills Reserve Life instead of Mana",
        ],
    ),
    (
        "Zealot's Oath",
        &["Life Regeneration is applied to Energy Shield instead"],
    ),
    (
        "Ghost Reaver",
        &[
            "Leech Energy Shield instead of Life",
            "Maximum total Energy Shield Recovery per second from Leech is doubled",
            "Cannot Recharge Energy Shield",
        ],
    ),
    (
        "Eternal Youth",
        &[
            "50% less Life Regeneration Rate",
            "50% less maximum Total Life Recovery per Second from Leech",
            "Energy Shield Recharge instead applies to Life",
        ],
    ),
    (
        "Vaal Pact",
        &[
            "Life Leech from Melee Damage is Instant",
            "Cannot Recover Life other than from Leech",
        ],
    ),
    (
        "Pain Attunement",
        &["30% more Spell Damage when on Low Life"],
    ),
    (
        "Unwavering Stance",
        &["Cannot Evade enemy Attacks", "Cannot be Stunned"],
    ),
    (
        "Divine Shield",
        &[
            "Cannot Recover Energy Shield to above Armour",
            "3% of Physical Damage prevented from Hits Recently is Regenerated as Energy Shield \
             per second",
        ],
    ),
    ("Lethe Shade", &["100% more Duration of Ailments on you"]),
    (
        "Iron Will",
        &["Strength's Damage bonus applies to all Spell Damage as well"],
    ),
    (
        "Crimson Dance",
        &[
            "You can inflict Bleeding on an Enemy up to 8 times",
            "Your Bleeding does not deal extra Damage while the Enemy is moving and cannot be \
             Aggravated",
            "50% less Damage with Bleeding",
        ],
    ),
];
