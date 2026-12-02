//! Phrase tables for `PoE` 2 modifier names, flags, and conditions (`modNameList`,
//! `modFlagList`, and `modTagList` upstream).

use pob_core::mod_db::{KeywordFlags, ModFlags};

/// Stat names and flags that a name phrase maps to.
pub(super) struct NameEntry {
    /// Stat names. One mod per name.
    pub(super) names: &'static [&'static str],
    /// Mod flags the mod requires.
    pub(super) flags: ModFlags,
    /// Keyword flags the mod requires.
    pub(super) keyword_flags: KeywordFlags,
}

const fn n(names: &'static [&'static str]) -> NameEntry {
    NameEntry {
        names,
        flags: ModFlags::NONE,
        keyword_flags: KeywordFlags::NONE,
    }
}

const fn nf(names: &'static [&'static str], flags: ModFlags) -> NameEntry {
    NameEntry {
        names,
        flags,
        keyword_flags: KeywordFlags::NONE,
    }
}

/// Modifier name phrases.
pub(super) static NAMES: &[(&str, NameEntry)] = &[
    ("strength", n(&["Str"])),
    ("dexterity", n(&["Dex"])),
    ("intelligence", n(&["Int"])),
    ("strength and dexterity", n(&["Str", "Dex", "StrDex"])),
    ("strength and intelligence", n(&["Str", "Int", "StrInt"])),
    ("dexterity and intelligence", n(&["Dex", "Int", "DexInt"])),
    ("attributes", n(&["Str", "Dex", "Int", "All"])),
    ("all attributes", n(&["Str", "Dex", "Int", "All"])),
    ("spirit", n(&["Spirit"])),
    ("maximum spirit", n(&["Spirit"])),
    ("life", n(&["Life"])),
    ("maximum life", n(&["Life"])),
    ("life regeneration", n(&["LifeRegen"])),
    ("life regeneration rate", n(&["LifeRegen"])),
    (
        "life and mana regeneration rate",
        n(&["LifeRegen", "ManaRegen"]),
    ),
    ("mana", n(&["Mana"])),
    ("maximum mana", n(&["Mana"])),
    ("mana regeneration", n(&["ManaRegen"])),
    ("mana regeneration rate", n(&["ManaRegen"])),
    (
        "spirit reservation efficiency",
        n(&["SpiritReservationEfficiency"]),
    ),
    (
        "spirit reservation efficiency of skills",
        n(&["SpiritReservationEfficiency"]),
    ),
    ("maximum energy shield", n(&["EnergyShield"])),
    ("energy shield", n(&["EnergyShield"])),
    ("energy shield recharge rate", n(&["EnergyShieldRecharge"])),
    ("life recovery rate", n(&["LifeRecoveryRate"])),
    ("mana recovery rate", n(&["ManaRecoveryRate"])),
    (
        "energy shield recovery rate",
        n(&["EnergyShieldRecoveryRate"]),
    ),
    ("action speed", n(&["ActionSpeed"])),
    ("armour", n(&["Armour"])),
    ("evasion", n(&["Evasion"])),
    ("evasion rating", n(&["Evasion"])),
    ("armour and evasion", n(&["ArmourAndEvasion"])),
    ("armour and evasion rating", n(&["ArmourAndEvasion"])),
    ("armour and energy shield", n(&["ArmourAndEnergyShield"])),
    (
        "evasion rating and energy shield",
        n(&["EvasionAndEnergyShield"]),
    ),
    ("evasion and energy shield", n(&["EvasionAndEnergyShield"])),
    (
        "armour, evasion and energy shield",
        n(&["Armour", "Evasion", "EnergyShield"]),
    ),
    ("defences", n(&["Defences"])),
    ("global defences", n(&["Defences"])),
    (
        "attribute requirements",
        n(&["StrRequirement", "DexRequirement", "IntRequirement"]),
    ),
    ("strength requirement", n(&["StrRequirement"])),
    ("dexterity requirement", n(&["DexRequirement"])),
    ("intelligence requirement", n(&["IntRequirement"])),
    (
        "strength and intelligence requirement",
        n(&["StrRequirement", "IntRequirement"]),
    ),
    (
        "strength and dexterity requirement",
        n(&["StrRequirement", "DexRequirement"]),
    ),
    (
        "dexterity and intelligence requirement",
        n(&["DexRequirement", "IntRequirement"]),
    ),
    ("fire resistance", n(&["FireResist"])),
    ("maximum fire resistance", n(&["FireResistMax"])),
    ("cold resistance", n(&["ColdResist"])),
    ("maximum cold resistance", n(&["ColdResistMax"])),
    ("lightning resistance", n(&["LightningResist"])),
    ("maximum lightning resistance", n(&["LightningResistMax"])),
    ("chaos resistance", n(&["ChaosResist"])),
    ("maximum chaos resistance", n(&["ChaosResistMax"])),
    (
        "fire and cold resistances",
        n(&["FireResist", "ColdResist"]),
    ),
    (
        "fire and lightning resistances",
        n(&["FireResist", "LightningResist"]),
    ),
    (
        "cold and lightning resistances",
        n(&["ColdResist", "LightningResist"]),
    ),
    ("elemental resistance", n(&["ElementalResist"])),
    ("elemental resistances", n(&["ElementalResist"])),
    ("all elemental resistances", n(&["ElementalResist"])),
    ("all resistances", n(&["ElementalResist", "ChaosResist"])),
    (
        "all maximum elemental resistances",
        n(&["ElementalResistMax"]),
    ),
    (
        "fire and chaos resistances",
        n(&["FireResist", "ChaosResist"]),
    ),
    (
        "cold and chaos resistances",
        n(&["ColdResist", "ChaosResist"]),
    ),
    (
        "lightning and chaos resistances",
        n(&["LightningResist", "ChaosResist"]),
    ),
    ("damage taken", n(&["DamageTaken"])),
    ("block chance", n(&["BlockChance"])),
    ("chance to block", n(&["BlockChance"])),
    ("chance to block spell damage", n(&["SpellBlockChance"])),
    ("to block", n(&["BlockChance"])),
    ("ailment threshold", n(&["AilmentThreshold"])),
    ("elemental ailment threshold", n(&["AilmentThreshold"])),
    ("stun threshold", n(&["StunThreshold"])),
    (
        "ailment and stun threshold",
        n(&["StunThreshold", "AilmentThreshold"]),
    ),
    ("presence area of effect", n(&["PresenceArea"])),
    ("area of effect", n(&["AreaOfEffect"])),
    ("damage", n(&["Damage"])),
    ("physical damage", n(&["PhysicalDamage"])),
    ("lightning damage", n(&["LightningDamage"])),
    ("cold damage", n(&["ColdDamage"])),
    ("fire damage", n(&["FireDamage"])),
    ("chaos damage", n(&["ChaosDamage"])),
    ("non-chaos damage", n(&["NonChaosDamage"])),
    ("elemental damage", n(&["ElementalDamage"])),
    ("attack damage", nf(&["Damage"], ModFlags::ATTACK)),
    ("spell damage", nf(&["Damage"], ModFlags::SPELL)),
    ("melee damage", nf(&["Damage"], ModFlags::MELEE)),
    ("projectile damage", nf(&["Damage"], ModFlags::PROJECTILE)),
    ("damage over time", nf(&["Damage"], ModFlags::DOT)),
    ("critical hit chance", n(&["CritChance"])),
    (
        "attack critical hit chance",
        nf(&["CritChance"], ModFlags::ATTACK),
    ),
    ("critical damage bonus", n(&["CritMultiplier"])),
    (
        "attack critical damage bonus",
        nf(&["CritMultiplier"], ModFlags::ATTACK),
    ),
    (
        "critical damage bonus for attack damage",
        nf(&["CritMultiplier"], ModFlags::ATTACK),
    ),
    ("accuracy", n(&["Accuracy"])),
    ("accuracy rating", n(&["Accuracy"])),
    ("attack speed", nf(&["Speed"], ModFlags::ATTACK)),
    ("cast speed", nf(&["Speed"], ModFlags::CAST)),
    ("attack and cast speed", n(&["Speed"])),
    (
        "skill speed",
        n(&["Speed", "WarcrySpeed", "TotemPlacementSpeed"]),
    ),
    ("movement speed", n(&["MovementSpeed"])),
    ("rarity of items found", n(&["LootRarity"])),
    (
        "start of energy shield recharge",
        n(&["EnergyShieldRechargeFaster"]),
    ),
    (
        "maximum life, mana and energy shield",
        n(&["Life", "Mana", "EnergyShield"]),
    ),
    ("global armour, evasion and energy shield", n(&["Defences"])),
    (
        "armour also applies to elemental damage",
        n(&[
            "ArmourAppliesToFireDamageTaken",
            "ArmourAppliesToColdDamageTaken",
            "ArmourAppliesToLightningDamageTaken",
        ]),
    ),
    (
        "damage is taken from mana before life",
        n(&["DamageTakenFromManaBeforeLife"]),
    ),
    (
        "damage taken bypasses energy shield",
        n(&[
            "PhysicalEnergyShieldBypass",
            "LightningEnergyShieldBypass",
            "ColdEnergyShieldBypass",
            "FireEnergyShieldBypass",
            "ChaosEnergyShieldBypass",
        ]),
    ),
    (
        "effect of socketed augment items",
        n(&["SocketedAugmentItemEffect"]),
    ),
    (
        "effect of socketed items",
        n(&["SocketedAugmentItemEffect"]),
    ),
    ("effect of socketed runes", n(&["SocketedRuneEffect"])),
    (
        "effect of socketed soul cores",
        n(&["SocketedSoulCoreEffect"]),
    ),
    ("deflection rating", n(&["DeflectionRating"])),
    (
        "amount of damage prevented by deflection",
        n(&["DeflectEffect"]),
    ),
    ("reload speed", nf(&["ReloadSpeed"], ModFlags::ATTACK)),
    ("maximum rage", n(&["MaximumRage"])),
    ("maximum power charges", n(&["PowerChargesMax"])),
    ("maximum frenzy charges", n(&["FrenzyChargesMax"])),
    ("maximum endurance charges", n(&["EnduranceChargesMax"])),
    ("effect of arcane surge on you", n(&["ArcaneSurgeEffect"])),
    ("effect of onslaught on you", n(&["OnslaughtEffect"])),
    ("effect of tailwind on you", n(&["TailwindEffectOnSelf"])),
    (
        "spell critical hit chance",
        nf(&["CritChance"], ModFlags::SPELL),
    ),
    (
        "critical spell damage bonus",
        nf(&["CritMultiplier"], ModFlags::SPELL),
    ),
    ("life regeneration per second", n(&["LifeRegen"])),
    ("maximum block chance", n(&["BlockChanceMax"])),
    (
        "second to base energy shield recharge delay",
        n(&["EnergyShieldRechargeFaster"]),
    ),
    ("mana cost efficiency", n(&["ManaCostEfficiency"])),
    ("cost efficiency", n(&["CostEfficiency"])),
    ("mana cost of skills", n(&["ManaCost"])),
    ("charm charges gained", n(&["CharmChargesGained"])),
    ("charm effect duration", n(&["CharmDuration"])),
    ("amount recovered", n(&["FlaskRecovery"])),
    ("charges", n(&["FlaskCharges"])),
    ("charges per use", n(&["FlaskChargesUsed"])),
    ("flask charges gained", n(&["FlaskChargesGained"])),
    ("global physical damage", n(&["PhysicalDamage"])),
    ("projectile speed", n(&["ProjectileSpeed"])),
    (
        "projectile speed for spell skills",
        nf(&["ProjectileSpeed"], ModFlags::SPELL),
    ),
    (
        "attack area damage",
        nf(
            &["Damage"],
            ModFlags::from_bits(ModFlags::ATTACK.bits() | ModFlags::AREA.bits()),
        ),
    ),
    ("skill effect duration", n(&["Duration"])),
    ("cooldown recovery rate", n(&["CooldownRecovery"])),
    ("light radius", n(&["LightRadius"])),
    ("stun buildup", n(&["StunBuildup"])),
    ("freeze buildup", n(&["FreezeBuildup"])),
];

/// Item slots of `from equipped <slot>` phrases.
pub(super) static SLOTS: &[(&str, &str)] = &[
    ("from equipped body armour", "Body Armour"),
    ("from equipped helmet", "Helmet"),
    ("from equipped gloves", "Gloves"),
    ("from equipped boots", "Boots"),
    ("from equipped shield", "Weapon 2"),
    ("from equipped focus", "Weapon 2"),
    ("from equipped buckler", "Weapon 2"),
];

/// Stats of `per <stat>` phrases, after an optional number and `maximum`.
pub(super) static PER_STAT: &[(&str, &str)] = &[
    ("energy shield", "EnergyShield"),
    ("mana", "Mana"),
    ("life", "Life"),
    ("spirit", "Spirit"),
    ("strength", "Str"),
    ("dexterity", "Dex"),
    ("intelligence", "Int"),
    ("evasion rating", "Evasion"),
    ("armour", "Armour"),
    ("empty charm slots", "EmptyCharms"),
    ("empty charm slot", "EmptyCharms"),
];

/// Phrases that restrict a mod to a skill keyword (`modFlagList` upstream).
pub(super) static KEYWORDS: &[(&str, KeywordFlags)] = &[
    ("with attacks", KeywordFlags::ATTACK),
    ("for attacks", KeywordFlags::ATTACK),
    ("with spells", KeywordFlags::SPELL),
    ("for spells", KeywordFlags::SPELL),
    ("with hits", KeywordFlags::HIT),
    ("minions", KeywordFlags::MINION),
];

/// Weapon and hit modifier flag phrases (`modFlagList` upstream).
pub(super) static WEAPON_MOD_FLAGS: &[(&str, ModFlags)] = &[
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

/// Phrases that make a mod conditional: `(phrase, condition, negated)` (`modTagList` upstream).
pub(super) static CONDITIONS: &[(&str, &str, bool)] = &[
    ("while on low life", "LowLife", false),
    ("when on low life", "LowLife", false),
    ("while on full life", "FullLife", false),
    ("when on full life", "FullLife", false),
    ("while not on low life", "LowLife", true),
    ("if you've been hit recently", "BeenHitRecently", false),
    ("if you've hit recently", "HitRecently", false),
    ("if you've killed recently", "KilledRecently", false),
    ("while stationary", "Stationary", false),
    ("while you have energy shield", "HaveEnergyShield", false),
    ("while you have no energy shield", "HaveEnergyShield", true),
    ("while dual wielding", "DualWielding", false),
    ("while using a flask", "UsingFlask", false),
    ("during flask effect", "UsingFlask", false),
    ("during effect", "UsingFlask", false),
    ("while affected by a charm", "UsingCharm", false),
    ("if you haven't been hit recently", "BeenHitRecently", true),
    ("if you haven't been hit", "BeenHitRecently", true),
    ("while moving", "Moving", false),
    ("while shapeshifted", "Shapeshifted", false),
    ("while holding a shield", "UsingShield", false),
    ("while holding a focus", "UsingFocus", false),
    (
        "if you've dealt a critical hit recently",
        "CritRecently",
        false,
    ),
    ("if you've dealt a critical hit", "CritRecently", false),
    (
        "if you've dealt a critical hit in the past 8 seconds",
        "CritInPast8Sec",
        false,
    ),
    (
        "if you've dealt a non-critical hit recently",
        "NonCritRecently",
        false,
    ),
    (
        "if you've chilled an enemy recently",
        "ChilledEnemyRecently",
        false,
    ),
    (
        "if you've ignited an enemy recently",
        "IgnitedEnemyRecently",
        false,
    ),
    (
        "if you've shocked an enemy recently",
        "ShockedEnemyRecently",
        false,
    ),
    (
        "if you've frozen an enemy recently",
        "FrozenEnemyRecently",
        false,
    ),
    ("if you've blocked recently", "BlockedRecently", false),
    (
        "if you've summoned a totem recently",
        "SummonedTotemRecently",
        false,
    ),
    (
        "if you've stunned an enemy recently",
        "StunnedEnemyRecently",
        false,
    ),
    (
        "if you have stunned an enemy recently",
        "StunnedEnemyRecently",
        false,
    ),
    ("while you have a totem", "HaveTotem", false),
    ("while on low mana", "LowMana", false),
    ("while not on low mana", "LowMana", true),
    ("while not on full life", "FullLife", true),
    ("while at maximum rage", "HaveMaximumRage", false),
    ("while you have a minion", "HaveMinion", false),
];

/// Phrases that need a condition on the enemy: `(phrase, condition, unused)`.
pub(super) static ENEMY_CONDITIONS: &[(&str, &str, bool)] = &[
    ("against chilled enemies", "Chilled", false),
    ("against frozen enemies", "Frozen", false),
    ("against hindered enemies", "Hindered", false),
    ("against dazed enemies", "Dazed", false),
    ("against shocked enemies", "Shocked", false),
    ("against ignited enemies", "Ignited", false),
];

/// Passive keystones (`data.keystones` upstream).
pub(super) static KEYSTONES: &[&str] = &[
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
