//! Names for recovery, leech caps, regeneration, recoup, summoned minion limits, and totem, trap,
//! mine, and brand modifiers (`modNameList` in `ModParser.lua`).

use crate::mod_parser::spec::NameEntry as N;

/// Names for recovery rates, leech limits, energy shield and ward recharge, and recoup.
pub(in crate::mod_parser) static RECOVERY_NAMES: &[N] = &[
    N::new("energy shield regeneration rate", &["EnergyShieldRegen"]),
    N::new(
        "start of energy shield recharge",
        &["EnergyShieldRechargeFaster"],
    ),
    N::new("restoration of ward", &["WardRechargeFaster"]),
    N::new(
        "recovery rate of life and energy shield",
        &["LifeRecoveryRate", "EnergyShieldRecoveryRate"],
    ),
    N::new(
        "recovery rate of life, mana and energy shield",
        &[
            "LifeRecoveryRate",
            "ManaRecoveryRate",
            "EnergyShieldRecoveryRate",
        ],
    ),
    N::new("life leeched per second", &["LifeLeechRate"]),
    N::new("mana leeched per second", &["ManaLeechRate"]),
    N::new(
        "total recovery per second from life leech",
        &["LifeLeechRate"],
    ),
    N::new("recovery per second from life leech", &["LifeLeechRate"]),
    N::new(
        "total recovery per second from energy shield leech",
        &["EnergyShieldLeechRate"],
    ),
    N::new(
        "recovery per second from energy shield leech",
        &["EnergyShieldLeechRate"],
    ),
    N::new(
        "total recovery per second from mana leech",
        &["ManaLeechRate"],
    ),
    N::new("recovery per second from mana leech", &["ManaLeechRate"]),
    N::new(
        "total recovery per second from life, mana, or energy shield leech",
        &["LifeLeechRate", "ManaLeechRate", "EnergyShieldLeechRate"],
    ),
    N::new("maximum recovery per life leech", &["MaxLifeLeechInstance"]),
    N::new(
        "maximum recovery per energy shield leech",
        &["MaxEnergyShieldLeechInstance"],
    ),
    N::new("maximum recovery per mana leech", &["MaxManaLeechInstance"]),
    N::new(
        "maximum total recovery per second from life leech",
        &["MaxLifeLeechRate"],
    ),
    N::new(
        "maximum total life recovery per second from leech",
        &["MaxLifeLeechRate"],
    ),
    N::new(
        "maximum total recovery per second from energy shield leech",
        &["MaxEnergyShieldLeechRate"],
    ),
    N::new(
        "maximum total energy shield recovery per second from leech",
        &["MaxEnergyShieldLeechRate"],
    ),
    N::new(
        "maximum total recovery per second from mana leech",
        &["MaxManaLeechRate"],
    ),
    N::new(
        "maximum total mana recovery per second from leech",
        &["MaxManaLeechRate"],
    ),
    N::new(
        "maximum total life, mana and energy shield recovery per second from leech",
        &[
            "MaxLifeLeechRate",
            "MaxManaLeechRate",
            "MaxEnergyShieldLeechRate",
        ],
    ),
    N::new("damage taken recouped as life", &["LifeRecoup"]),
    N::new(
        "physical damage taken recouped as life",
        &["PhysicalLifeRecoup"],
    ),
    N::new(
        "lightning damage taken recouped as life",
        &["LightningLifeRecoup"],
    ),
    N::new("cold damage taken recouped as life", &["ColdLifeRecoup"]),
    N::new("fire damage taken recouped as life", &["FireLifeRecoup"]),
    N::new("chaos damage taken recouped as life", &["ChaosLifeRecoup"]),
    N::new(
        "damage taken recouped as energy shield",
        &["EnergyShieldRecoup"],
    ),
    N::new("damage taken recouped as mana", &["ManaRecoup"]),
    N::new(
        "damage taken recouped as life, mana and energy shield",
        &["LifeRecoup", "EnergyShieldRecoup", "ManaRecoup"],
    ),
    N::new("recovery from recoup", &["RecoupRecoveryAmount"]),
];

/// Names for the maximum number of summoned minions of each kind.
pub(in crate::mod_parser) static MINION_LIMIT_NAMES: &[N] = &[
    N::new("maximum number of skeletons", &["ActiveSkeletonLimit"]),
    N::new(
        "maximum number of summoned skeletons",
        &["ActiveSkeletonLimit"],
    ),
    N::new("maximum number of zombies", &["ActiveZombieLimit"]),
    N::new("maximum number of raised zombies", &["ActiveZombieLimit"]),
    N::new("maximum number of spectres", &["ActiveSpectreLimit"]),
    N::new("maximum number of raised spectres", &["ActiveSpectreLimit"]),
    N::new("maximum number of golems", &["ActiveGolemLimit"]),
    N::new("maximum number of summoned golems", &["ActiveGolemLimit"]),
    N::new(
        "maximum number of animated weapons",
        &["ActiveAnimatedWeaponLimit"],
    ),
    N::new(
        "maximum number of summoned raging spirits",
        &["ActiveRagingSpiritLimit"],
    ),
    N::new(
        "maximum number of raging spirits",
        &["ActiveRagingSpiritLimit"],
    ),
    N::new("maximum number of raised spiders", &["ActiveSpiderLimit"]),
    N::new("maximum number of summoned reapers", &["ActiveReaperLimit"]),
    N::new(
        "maximum number of summoned phantasms",
        &["ActivePhantasmLimit"],
    ),
    N::new(
        "maximum number of summoned holy relics",
        &["ActiveHolyRelicLimit"],
    ),
    N::new(
        "maximum number of sentinels of absolution",
        &["ActiveSentinelOfAbsolutionLimit"],
    ),
    N::new(
        "maximum number of sentinels of dominance",
        &["ActiveSentinelOfDominanceLimit"],
    ),
    N::new(
        "maximum number of sentinels of purity",
        &["ActiveSentinelOfPurityLimit"],
    ),
    N::new(
        "maximum number of summoned spectral wolves",
        &["ActiveWolfLimit"],
    ),
    N::new(
        "maximum number of living lightning",
        &["ActiveLivingLightningLimit"],
    ),
    N::new("number of zombies allowed", &["ActiveZombieLimit"]),
    N::new(
        "maximum number of holy armaments",
        &["ActiveHolyStrikeMinionLimit"],
    ),
    N::new("number of summoned arbalists", &["ActiveArbalistLimit"]),
];

/// Names for totem, trap, mine, and brand modifiers (`ModParser.lua:600-621`).
pub(in crate::mod_parser) static PLACED_SKILL_NAMES: &[N] = &[
    N::new("totem placement speed", &["TotemPlacementSpeed"]),
    N::new("totem life", &["TotemLife"]),
    N::new("totem duration", &["TotemDuration"]),
    N::new("trap throwing speed", &["TrapThrowingSpeed"]),
    N::new("trap trigger area of effect", &["TrapTriggerAreaOfEffect"]),
    N::new("trap duration", &["TrapDuration"]),
    N::new("additional trap", &["TrapThrowCount"]),
    N::new("additional traps", &["TrapThrowCount"]),
    N::new("mine laying speed", &["MineLayingSpeed"]),
    N::new(
        "mine detonation area of effect",
        &["MineDetonationAreaOfEffect"],
    ),
    N::new("mine duration", &["MineDuration"]),
    N::new("additional mine", &["MineThrowCount"]),
    N::new("additional mines", &["MineThrowCount"]),
    N::new("activation frequency", &["BrandActivationFrequency"]),
    N::new("brand activation frequency", &["BrandActivationFrequency"]),
    N::new("brand attachment range", &["BrandAttachmentRange"]),
];
