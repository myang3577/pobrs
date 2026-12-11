//! Armour, evasion, energy shield, and resistances.

use super::{NameEntry, name};

pub(super) static DEFENCES_NAMES: &[NameEntry] = &[
    // Primary defences
    name("maximum energy shield", &["EnergyShield"]),
    name("energy shield recharge rate", &["EnergyShieldRecharge"]),
    name(
        "start of energy shield recharge",
        &["EnergyShieldRechargeFaster"],
    ),
    name("restoration of ward", &["WardRechargeFaster"]),
    name("armour", &["Armour"]),
    name("evasion", &["Evasion"]),
    name("evasion rating", &["Evasion"]),
    name("energy shield", &["EnergyShield"]),
    name("ward", &["Ward"]),
    name("armour and evasion", &["ArmourAndEvasion"]),
    name("armour and evasion rating", &["ArmourAndEvasion"]),
    name("evasion rating and armour", &["ArmourAndEvasion"]),
    name("armour and energy shield", &["ArmourAndEnergyShield"]),
    name(
        "evasion rating and energy shield",
        &["EvasionAndEnergyShield"],
    ),
    name("evasion and energy shield", &["EvasionAndEnergyShield"]),
    name("armour, evasion and energy shield", &["Defences"]),
    name("defences", &["Defences"]),
    name("to evade", &["EvadeChance"]),
    name("chance to evade", &["EvadeChance"]),
    name("to evade attacks", &["EvadeChance"]),
    name("to evade attack hits", &["EvadeChance"]),
    name("chance to evade attacks", &["EvadeChance"]),
    name("chance to evade attack hits", &["EvadeChance"]),
    name(
        "chance to evade projectile attacks",
        &["ProjectileEvadeChance"],
    ),
    name("chance to evade melee attacks", &["MeleeEvadeChance"]),
    name("evasion rating against melee attacks", &["MeleeEvasion"]),
    name(
        "evasion rating against projectile attacks",
        &["ProjectileEvasion"],
    ),
    // Resistances
    name("physical damage reduction", &["PhysicalDamageReduction"]),
    name(
        "physical damage reduction from hits",
        &["PhysicalDamageReductionWhenHit"],
    ),
    name("elemental damage reduction", &["ElementalDamageReduction"]),
    name("fire resistance", &["FireResist"]),
    name("maximum fire resistance", &["FireResistMax"]),
    name("cold resistance", &["ColdResist"]),
    name("maximum cold resistance", &["ColdResistMax"]),
    name("lightning resistance", &["LightningResist"]),
    name("maximum lightning resistance", &["LightningResistMax"]),
    name("chaos resistance", &["ChaosResist"]),
    name("maximum chaos resistance", &["ChaosResistMax"]),
    name("fire and cold resistances", &["FireResist", "ColdResist"]),
    name(
        "fire and lightning resistances",
        &["FireResist", "LightningResist"],
    ),
    name(
        "cold and lightning resistances",
        &["ColdResist", "LightningResist"],
    ),
    name("elemental resistance", &["ElementalResist"]),
    name("elemental resistances", &["ElementalResist"]),
    name("all elemental resistances", &["ElementalResist"]),
    name(
        "elemental and chaos resistances",
        &["ElementalResist", "ChaosResist"],
    ),
    name("all resistances", &["ElementalResist", "ChaosResist"]),
    name("all maximum elemental resistances", &["ElementalResistMax"]),
    name(
        "all maximum resistances",
        &["ElementalResistMax", "ChaosResistMax"],
    ),
    name(
        "all elemental resistances and maximum elemental resistances",
        &["ElementalResist", "ElementalResistMax"],
    ),
    name("fire and chaos resistances", &["FireResist", "ChaosResist"]),
    name("cold and chaos resistances", &["ColdResist", "ChaosResist"]),
    name(
        "lightning and chaos resistances",
        &["LightningResist", "ChaosResist"],
    ),
];
