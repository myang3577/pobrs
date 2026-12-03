//! Names for recovery, leech caps, regeneration, and recoup (`modNameList` in `ModParser.lua`).

use super::spec::NameEntry as N;

/// Names for recovery rates, leech limits, energy shield and ward recharge, and recoup.
pub(super) static RECOVERY_NAMES: &[N] = &[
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
