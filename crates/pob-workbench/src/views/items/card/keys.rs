//! Fixed lines and keys of item text that the item card reads.

use pob_core::item::card::CardLineKind;

/// Catalyst names by the descriptor of a `Quality (<descriptor> Modifiers)` line.
pub(super) const CATALYST_BY_DESCRIPTOR: &[(&str, &str)] = &[
    ("attack", "Abrasive"),
    ("attribute", "Intrinsic"),
    ("caster", "Imbued"),
    ("critical", "Unstable"),
    ("defence", "Tempering"),
    ("elemental", "Turbulent"),
    ("life and mana", "Fertile"),
    ("physical and chaos", "Noxious"),
    ("prefix", "Sinistral"),
    ("resistance", "Prismatic"),
    ("speed", "Accelerating"),
    ("suffix", "Dextral"),
];
/// Standalone influence lines of upstream `PoB` item text, without ` Item`.
pub(super) const INFLUENCES: &[&str] = &[
    "Shaper",
    "Elder",
    "Crusader",
    "Redeemer",
    "Hunter",
    "Warlord",
    "Searing Exarch",
    "Eater of Worlds",
    "Synthesised",
];
pub(super) const MOD_BADGE_TAGS: &[(&str, &str)] = &[
    ("{desecrated}", "Desecrated"),
    ("{mutated}", "Mutated"),
    ("{veiled}", "Veiled"),
    ("{vestigial}", "Vestigial"),
];
pub(super) const FLAG_LINES: &[&str] = &[
    "Corrupted",
    "Mirrored",
    "Split",
    "Twice Corrupted",
    "Unidentified",
];
pub(super) const PROPERTY_KEYS: &[&str] = &[
    "Armour",
    "Attacks per Second",
    "Block",
    "Chance to Block",
    "Charm Slots",
    "Critical Strike Chance",
    "Energy Shield",
    "Evasion",
    "Evasion Rating",
    "Item Level",
    "Limited to",
    "Physical Damage",
    "Elemental Damage",
    "Chaos Damage",
    "Quality",
    "Radius",
    "Sockets",
    "Spirit",
    "Ward",
    "Weapon Range",
];
/// Lines that `PoB` keeps in the item text but the game does not show.
pub(super) const HIDDEN_KEYS: &[&str] = &[
    "ArmourBasePercentile",
    "Base Type Id",
    "Base Variant",
    "Cluster Jewel Node Count",
    "Cluster Jewel Skill",
    "Crafted",
    "EnergyShieldBasePercentile",
    "EvasionBasePercentile",
    "Has Second Alt Variant",
    "Intangibility",
    "Item Class",
    "League",
    "Memory Strands",
    "Prefix",
    "Selected Base Variant",
    "Selected Second Alt Variant",
    "Source",
    "Suffix",
    "Talisman Tier",
    "Unique ID",
    "Unreleased",
    "WardBasePercentile",
];
/// Kinds that a `{kind}` tag or a ` (kind)` suffix gives, in priority order.
pub(super) const KIND_TAGS: &[(&str, CardLineKind)] = &[
    ("crafted", CardLineKind::Crafted),
    ("fractured", CardLineKind::Fractured),
    ("enchant", CardLineKind::Enchant),
    ("implicit", CardLineKind::Implicit),
];
