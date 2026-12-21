//! Words of the parser: suffixes, resources, flags, and keystones.

/// Suffixes that only `PoE` 2 has.
pub(super) static SUFFIXES: &[(&str, &str)] = &[
    ("as extra physical damage", "GainAsPhysical"),
    ("added as physical damage", "GainAsPhysical"),
    ("gained as extra physical damage", "GainAsPhysical"),
    ("as extra damage of a random element", "GainAsRandom"),
    ("as extra maximum runic ward", "GainAsWard"),
    ("as armour", "GainAsArmour"),
];

pub(super) static FLAG_TYPES: &[(&str, &str)] = &[
    ("phasing", "Condition:Phasing"),
    ("onslaught", "Condition:Onslaught"),
    ("rampage", "Condition:Rampage"),
    ("soul eater", "Condition:CanHaveSoulEater"),
    ("adrenaline", "Condition:Adrenaline"),
    ("elusive", "Condition:CanBeElusive"),
    ("arcane surge", "Condition:ArcaneSurge"),
    ("fortify", "Condition:Fortified"),
    ("fortified", "Condition:Fortified"),
    ("unholy might", "Condition:UnholyMight"),
    ("chaotic might", "Condition:ChaoticMight"),
    ("lesser brutal shrine buff", "Condition:LesserBrutalShrine"),
    (
        "lesser massive shrine buff",
        "Condition:LesserMassiveShrine",
    ),
    ("tailwind", "Condition:CanHaveTailwind"),
    ("intimidated", "Condition:Intimidated"),
    ("crushed", "Condition:Crushed"),
    ("chilled", "Condition:Chilled"),
    ("blinded", "Condition:Blinded"),
    ("no life regeneration", "NoLifeRegen"),
    (
        "no inherent mana regeneration",
        "Condition:NoInherentManaRegen",
    ),
    ("hexproof", "CurseEffectOnSelf"),
    ("maimed", "Condition:Maimed"),
    (
        "hindered,? with (%d+)%% reduced movement speed",
        "Condition:Hindered",
    ),
    ("hindered", "Condition:Hindered"),
    ("unnerved", "Condition:Unnerved"),
    ("malediction", "HasMalediction"),
];

const LIFE_AND_MANA: &[&str] = &["Life", "Mana"];
const LIFE_AND_ENERGY_SHIELD: &[&str] = &["Life", "EnergyShield"];
const MANA_AND_ENERGY_SHIELD: &[&str] = &["Mana", "EnergyShield"];
const ALL_POOLS: &[&str] = &["Life", "Mana", "EnergyShield"];

pub(super) static RESOURCES: &[(&str, &[&str])] = &[
    ("life", &["Life"]),
    ("mana", &["Mana"]),
    ("energy shield", &["EnergyShield"]),
    ("runic ward", &["Ward"]),
    ("rage", &["Rage"]),
    ("mana and life", LIFE_AND_MANA),
    ("mana and energy shield", MANA_AND_ENERGY_SHIELD),
    ("life and mana", LIFE_AND_MANA),
    ("life and energy shield", LIFE_AND_ENERGY_SHIELD),
    ("energy shield and mana", MANA_AND_ENERGY_SHIELD),
    ("energy shield and life", LIFE_AND_ENERGY_SHIELD),
    ("mana, life and energy shield", ALL_POOLS),
    ("mana, energy shield and life", ALL_POOLS),
    ("life, mana and energy shield", ALL_POOLS),
    ("life, energy shield and mana", ALL_POOLS),
    ("energy shield, mana and life", ALL_POOLS),
    ("energy shield, life and mana", ALL_POOLS),
];

/// Passive keystones (`data.keystones` upstream).
pub(in crate::mod_parser) static KEYSTONES: &[&str] = &[
    "Acrobatics",
    "Ancestral Bond",
    "Arcane Archery",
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
    "Embrace the Night",
    "Emergency Aid",
    "Eternal Youth",
    "Giant's Blood",
    "Glancing Blows",
    "Heartstopper",
    "Hollow Palm Technique",
    "Indomitable Will",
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
    "Trarthan Ingenuity",
    "Trusted Kinship",
    "Unwavering Stance",
    "Vaal Pact",
    "Walker of the Wilds",
    "Whispers of Doom",
    "Wildsurge Incantation",
    "Withering Disintegration",
    "Zealot's Oath",
];
