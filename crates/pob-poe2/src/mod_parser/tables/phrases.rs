//! Slot, per-stat, keyword, weapon flag, and keystone phrase tables.

use pob_core::mod_db::{KeywordFlags, ModFlags};

/// Item slots of `from equipped <slot>` phrases.
pub(in crate::mod_parser) static SLOTS: &[(&str, &str)] = &[
    ("from equipped body armour", "Body Armour"),
    ("from equipped helmet", "Helmet"),
    ("from equipped gloves", "Gloves"),
    ("from equipped boots", "Boots"),
    ("from equipped shield", "Weapon 2"),
    ("from equipped focus", "Weapon 2"),
    ("from equipped buckler", "Weapon 2"),
];

/// Stats of `per <stat>` phrases, after an optional number and `maximum`.
pub(in crate::mod_parser) static PER_STAT: &[(&str, &str)] = &[
    ("energy shield", "EnergyShield"),
    ("mana", "Mana"),
    ("life", "Life"),
    ("spirit", "Spirit"),
    ("strength", "Str"),
    ("dexterity", "Dex"),
    ("intelligence", "Int"),
    ("evasion rating", "Evasion"),
    ("armour", "Armour"),
    // Longer block phrases come first because the first matching prefix wins
    // (`ModParser.lua:1621-1625`).
    ("chance to block attack damage", "BlockChance"),
    ("chance to block spell damage", "SpellBlockChance"),
    ("chance to block on equipped shield", "ShieldBlockChance"),
    ("chance to block", "BlockChance"),
    ("block chance", "BlockChance"),
    ("summoned totem in your presence", "TotemsSummoned"),
    ("summoned totem", "TotemsSummoned"),
    ("totem", "TotemsSummoned"),
    ("empty charm slots", "EmptyCharms"),
    ("empty charm slot", "EmptyCharms"),
];

/// Phrases that restrict a mod to a skill keyword (`modFlagList` upstream).
pub(in crate::mod_parser) static KEYWORDS: &[(&str, KeywordFlags)] = &[
    ("with attacks", KeywordFlags::ATTACK),
    ("with warcries", KeywordFlags::WARCRY),
    ("with attack skills", KeywordFlags::ATTACK),
    ("for attacks", KeywordFlags::ATTACK),
    ("with spells", KeywordFlags::SPELL),
    ("with spell skills", KeywordFlags::SPELL),
    ("for spells", KeywordFlags::SPELL),
    ("with hits", KeywordFlags::HIT),
    ("minions", KeywordFlags::MINION),
    ("for skills used by totems", KeywordFlags::TOTEM),
    ("with totem skills", KeywordFlags::TOTEM),
    ("with lightning skills", KeywordFlags::LIGHTNING),
    ("for lightning skills", KeywordFlags::LIGHTNING),
    ("with cold skills", KeywordFlags::COLD),
    ("with fire skills", KeywordFlags::FIRE),
    ("with chaos skills", KeywordFlags::CHAOS),
    ("with physical skills", KeywordFlags::PHYSICAL),
    (
        "with elemental skills",
        KeywordFlags::from_bits(
            KeywordFlags::LIGHTNING.bits() | KeywordFlags::COLD.bits() | KeywordFlags::FIRE.bits(),
        ),
    ),
];

/// Weapon and hit modifier flag phrases (`modFlagList` upstream).
pub(in crate::mod_parser) static WEAPON_MOD_FLAGS: &[(&str, ModFlags)] = &[
    (
        "with two handed weapons",
        ModFlags::from_bits(ModFlags::POE2_WEAPON_2H.bits() | ModFlags::HIT.bits()),
    ),
    (
        "with bows",
        ModFlags::from_bits(ModFlags::BOW.bits() | ModFlags::HIT.bits()),
    ),
    (
        "with crossbows",
        ModFlags::from_bits(ModFlags::CROSSBOW.bits() | ModFlags::HIT.bits()),
    ),
    (
        "with quarterstaves",
        ModFlags::from_bits(ModFlags::STAFF.bits() | ModFlags::HIT.bits()),
    ),
    (
        "with staves",
        ModFlags::from_bits(ModFlags::STAFF.bits() | ModFlags::HIT.bits()),
    ),
    (
        "with spears",
        ModFlags::from_bits(ModFlags::SPEAR.bits() | ModFlags::HIT.bits()),
    ),
    (
        "with maces",
        ModFlags::from_bits(ModFlags::MACE.bits() | ModFlags::HIT.bits()),
    ),
    (
        "with swords",
        ModFlags::from_bits(ModFlags::SWORD.bits() | ModFlags::HIT.bits()),
    ),
    (
        "with axes",
        ModFlags::from_bits(ModFlags::AXE.bits() | ModFlags::HIT.bits()),
    ),
    (
        "with claws",
        ModFlags::from_bits(ModFlags::CLAW.bits() | ModFlags::HIT.bits()),
    ),
    (
        "with daggers",
        ModFlags::from_bits(ModFlags::DAGGER.bits() | ModFlags::HIT.bits()),
    ),
    (
        "with flails",
        ModFlags::from_bits(ModFlags::FLAIL.bits() | ModFlags::HIT.bits()),
    ),
    (
        "with wands",
        ModFlags::from_bits(ModFlags::WAND.bits() | ModFlags::HIT.bits()),
    ),
];

/// Passive keystones (`data.keystones` upstream).
pub(in crate::mod_parser) static KEYSTONES: &[&str] = &[
    "Acrobatics",
    "Ancestral Bond",
    "Avatar of Fire",
    "Blackflame Covenant",
    "Blood Magic",
    "Bulwark",
    "Chaos Inoculation",
    "Conduit",
    "Crimson Assault",
    "Dance with Death",
    "Eldritch Battery",
    "Elemental Equilibrium",
    "Eternal Youth",
    "Giant's Blood",
    "Glancing Blows",
    "Heartstopper",
    "Hollow Palm Technique",
    "Iron Reflexes",
    "Lord of the Wilds",
    "Mind Over Matter",
    "Necromantic Talisman",
    "Oasis",
    "Pain Attunement",
    "Primal Hunger",
    "Resolute Technique",
    "Resonance",
    "Ritual Cadence",
    "Scarred Faith",
    "Trusted Kinship",
    "Unwavering Stance",
    "Vaal Pact",
    "Walker of the Wilds",
    "Whispers of Doom",
    "Wildsurge Incantation",
    "Zealot's Oath",
];
