//! Phrase tables for `PoE` 2 modifier names, flags, and conditions (`modNameList`,
//! `modFlagList`, and `modTagList` upstream).

pub(super) mod ignite_sources;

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
    ("tribute", n(&["Tribute"])),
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
    ("elemental damage taken", n(&["ElementalDamageTaken"])),
    ("block chance", n(&["BlockChance"])),
    ("chance to block", n(&["BlockChance"])),
    ("chance to block spell damage", n(&["SpellBlockChance"])),
    ("to block", n(&["BlockChance"])),
    ("ailment threshold", n(&["AilmentThreshold"])),
    ("elemental ailment threshold", n(&["AilmentThreshold"])),
    ("stun threshold", n(&["StunThreshold"])),
    ("culling strike threshold", n(&["CullPercent"])),
    (
        "ailment and stun threshold",
        n(&["StunThreshold", "AilmentThreshold"]),
    ),
    ("presence area of effect", n(&["PresenceArea"])),
    ("surrounded area of effect", n(&["SurroundedArea"])),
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
    (
        "attack physical damage",
        nf(&["PhysicalDamage"], ModFlags::ATTACK),
    ),
    (
        "attack lightning damage",
        nf(&["LightningDamage"], ModFlags::ATTACK),
    ),
    ("attack cold damage", nf(&["ColdDamage"], ModFlags::ATTACK)),
    ("attack fire damage", nf(&["FireDamage"], ModFlags::ATTACK)),
    (
        "attack chaos damage",
        nf(&["ChaosDamage"], ModFlags::ATTACK),
    ),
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
    ("totem placement speed", n(&["TotemPlacementSpeed"])),
    ("life leeched per second", n(&["LifeLeechRate"])),
    ("mana leeched per second", n(&["ManaLeechRate"])),
    (
        "total recovery per second from life leech",
        n(&["LifeLeechRate"]),
    ),
    ("recovery per second from life leech", n(&["LifeLeechRate"])),
    (
        "total recovery per second from energy shield leech",
        n(&["EnergyShieldLeechRate"]),
    ),
    (
        "recovery per second from energy shield leech",
        n(&["EnergyShieldLeechRate"]),
    ),
    (
        "total recovery per second from mana leech",
        n(&["ManaLeechRate"]),
    ),
    ("recovery per second from mana leech", n(&["ManaLeechRate"])),
    (
        "total recovery per second from life, mana, or energy shield leech",
        n(&["LifeLeechRate", "ManaLeechRate", "EnergyShieldLeechRate"]),
    ),
    (
        "maximum recovery per life leech",
        n(&["MaxLifeLeechInstance"]),
    ),
    (
        "maximum recovery per energy shield leech",
        n(&["MaxEnergyShieldLeechInstance"]),
    ),
    (
        "maximum recovery per mana leech",
        n(&["MaxManaLeechInstance"]),
    ),
    (
        "maximum total recovery per second from life leech",
        n(&["MaxLifeLeechRate"]),
    ),
    (
        "maximum total life recovery per second from leech",
        n(&["MaxLifeLeechRate"]),
    ),
    (
        "maximum total recovery per second from energy shield leech",
        n(&["MaxEnergyShieldLeechRate"]),
    ),
    (
        "maximum total energy shield recovery per second from leech",
        n(&["MaxEnergyShieldLeechRate"]),
    ),
    (
        "maximum total recovery per second from mana leech",
        n(&["MaxManaLeechRate"]),
    ),
    (
        "maximum total mana recovery per second from leech",
        n(&["MaxManaLeechRate"]),
    ),
    (
        "maximum total life, mana and energy shield recovery per second from leech",
        n(&[
            "MaxLifeLeechRate",
            "MaxManaLeechRate",
            "MaxEnergyShieldLeechRate",
        ]),
    ),
    ("amount of mana leeched", n(&["MaxManaLeechRate"])),
    ("amount of life leeched", n(&["MaxLifeLeechRate"])),
    (
        "warcry speed",
        NameEntry {
            names: &["WarcrySpeed"],
            flags: ModFlags::NONE,
            keyword_flags: KeywordFlags::WARCRY,
        },
    ),
    ("totem life", n(&["TotemLife"])),
    (
        "totem damage",
        NameEntry {
            names: &["Damage"],
            flags: ModFlags::NONE,
            keyword_flags: KeywordFlags::TOTEM,
        },
    ),
    ("totem duration", n(&["TotemDuration"])),
    ("metres to dodge roll distance", n(&["DodgeRollDistance"])),
    ("metre to dodge roll distance", n(&["DodgeRollDistance"])),
    (
        "maximum number of summoned totems",
        n(&["ActiveTotemLimit"]),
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
    (
        "global armour, evasion and energy shield",
        n(&["Armour", "Evasion", "EnergyShield"]),
    ),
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
    ("effect of socketed runes", n(&["SocketedRuneEffect"])),
    (
        "effect of small passive skills",
        n(&["SmallPassiveSkillEffect"]),
    ),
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
    ("effect of curses on you", n(&["CurseEffectOnSelf"])),
    ("stun recovery", n(&["StunRecovery"])),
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
    ("physical damage reduction", n(&["PhysicalDamageReduction"])),
    (
        "physical damage reduction from hits",
        n(&["PhysicalDamageReductionWhenHit"]),
    ),
    (
        "elemental damage reduction",
        n(&["ElementalDamageReduction"]),
    ),
    (
        "second to base energy shield recharge delay",
        n(&["EnergyShieldRechargeFaster"]),
    ),
    ("mana cost efficiency", n(&["ManaCostEfficiency"])),
    ("cost efficiency", n(&["CostEfficiency"])),
    ("mana cost of skills", n(&["ManaCost"])),
    (
        "movement speed penalty from using skills while moving",
        n(&["MovementSpeedPenalty"]),
    ),
    ("life cost", n(&["LifeCost"])),
    ("life cost of skills", n(&["LifeCost"])),
    ("life cost efficiency", n(&["LifeCostEfficiency"])),
    ("charm charges gained", n(&["CharmChargesGained"])),
    ("charm effect duration", n(&["CharmDuration"])),
    ("amount recovered", n(&["FlaskRecovery"])),
    ("life recovered", n(&["FlaskRecovery"])),
    ("mana recovered", n(&["FlaskRecovery"])),
    ("global physical damage", n(&["PhysicalDamage"])),
    ("projectile speed", n(&["ProjectileSpeed"])),
    (
        "arrow speed",
        NameEntry {
            names: &["ProjectileSpeed"],
            flags: ModFlags::NONE,
            keyword_flags: KeywordFlags::ARROW,
        },
    ),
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
    ("area damage", nf(&["Damage"], ModFlags::AREA)),
    (
        "duration of damaging ailments on enemies",
        n(&[
            "EnemyIgniteDuration",
            "EnemyBleedDuration",
            "EnemyPoisonDuration",
        ]),
    ),
    (
        "duration of damaging ailments on you",
        n(&[
            "SelfIgniteDuration",
            "SelfBleedDuration",
            "SelfPoisonDuration",
        ]),
    ),
    ("skill effect duration", n(&["Duration"])),
    ("power charge duration", n(&["PowerChargesDuration"])),
    ("frenzy charge duration", n(&["FrenzyChargesDuration"])),
    (
        "endurance charge duration",
        n(&["EnduranceChargesDuration"]),
    ),
    (
        "endurance, frenzy and power charge duration",
        n(&[
            "PowerChargesDuration",
            "FrenzyChargesDuration",
            "EnduranceChargesDuration",
        ]),
    ),
    ("charge duration", n(&["ChargeDuration"])),
    ("duration of ailments on you", n(&["SelfAilmentDuration"])),
    ("duration of bleeding on you", n(&["SelfBleedDuration"])),
    ("magnitude of bleeding on you", n(&["SelfBleedEffect"])),
    (
        "effect of non-damaging ailments on you",
        n(&["SelfChillEffect", "SelfFreezeEffect", "SelfShockEffect"]),
    ),
    ("effect of chill on you", n(&["SelfChillEffect"])),
    ("effect of freeze on you", n(&["SelfFreezeEffect"])),
    ("effect of shock on you", n(&["SelfShockEffect"])),
    (
        "effect of chill and shock on you",
        n(&["SelfChillEffect", "SelfShockEffect"]),
    ),
    (
        "warcry cooldown recovery rate",
        NameEntry {
            names: &["CooldownRecovery"],
            flags: ModFlags::NONE,
            keyword_flags: KeywordFlags::WARCRY,
        },
    ),
    ("cooldown recovery rate", n(&["CooldownRecovery"])),
    ("light radius", n(&["LightRadius"])),
    ("electrocute buildup", n(&["EnemyElectrocuteBuildup"])),
    ("stun buildup", n(&["EnemyHeavyStunBuildup"])),
    ("freeze buildup", n(&["EnemyFreezeBuildup"])),
    ("pin buildup", n(&["EnemyPinBuildup"])),
    ("immobilisation buildup", n(&["EnemyImmobilisationBuildup"])),
];

mod phrases;

pub(super) use phrases::{KEYSTONES, KEYWORDS, PER_STAT, SLOTS, WEAPON_MOD_FLAGS};
