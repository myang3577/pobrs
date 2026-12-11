//! Damage taken.

use super::{NameEntry, name};

pub(super) static DAMAGE_TAKEN_NAMES: &[NameEntry] = &[
    // Damage taken
    name("damage taken", &["DamageTaken"]),
    name("damage taken when hit", &["DamageTakenWhenHit"]),
    name("damage taken from hits", &["DamageTakenWhenHit"]),
    name("damage over time taken", &["DamageTakenOverTime"]),
    name(
        "damage taken from damage over time",
        &["DamageTakenOverTime"],
    ),
    name("attack damage taken", &["AttackDamageTaken"]),
    name("spell damage taken", &["SpellDamageTaken"]),
    name("physical damage taken", &["PhysicalDamageTaken"]),
    name(
        "physical damage from hits taken",
        &["PhysicalDamageFromHitsTaken"],
    ),
    name(
        "physical damage taken when hit",
        &["PhysicalDamageTakenWhenHit"],
    ),
    name(
        "physical damage taken from hits",
        &["PhysicalDamageTakenWhenHit"],
    ),
    name(
        "physical damage taken from attacks",
        &["PhysicalDamageTakenFromAttacks"],
    ),
    name(
        "physical damage taken from attack hits",
        &["PhysicalDamageTakenFromAttacks"],
    ),
    name(
        "physical damage taken from projectile attacks",
        &["PhysicalDamageTakenFromProjectileAttacks"],
    ),
    name(
        "physical damage taken from projectile attack hits",
        &["PhysicalDamageTakenFromProjectileAttacks"],
    ),
    name(
        "fire, cold and lightning damage taken from spell hits",
        &[
            "FireDamageTakenFromSpells",
            "ColdDamageTakenFromSpells",
            "LightningDamageTakenFromSpells",
        ],
    ),
    name(
        "damage taken of each damage type from spell hits",
        &["DamageTakenFromSpells"],
    ),
    name(
        "physical damage taken over time",
        &["PhysicalDamageTakenOverTime"],
    ),
    name(
        "physical damage over time taken",
        &["PhysicalDamageTakenOverTime"],
    ),
    name(
        "physical damage over time damage taken",
        &["PhysicalDamageTakenOverTime"],
    ),
    name(
        "reflected physical damage taken",
        &["PhysicalReflectedDamageTaken"],
    ),
    name("lightning damage taken", &["LightningDamageTaken"]),
    name(
        "lightning damage from hits taken",
        &["LightningDamageFromHitsTaken"],
    ),
    name(
        "lightning damage taken when hit",
        &["LightningDamageTakenWhenHit"],
    ),
    name(
        "lightning damage taken from attacks",
        &["LightningDamageTakenFromAttacks"],
    ),
    name(
        "lightning damage taken from attack hits",
        &["LightningDamageTakenFromAttacks"],
    ),
    name(
        "lightning damage taken over time",
        &["LightningDamageTakenOverTime"],
    ),
    name("cold damage taken", &["ColdDamageTaken"]),
    name("cold damage from hits taken", &["ColdDamageFromHitsTaken"]),
    name("cold damage taken when hit", &["ColdDamageTakenWhenHit"]),
    name("cold damage taken from hits", &["ColdDamageTakenWhenHit"]),
    name(
        "cold damage taken from attacks",
        &["ColdDamageTakenFromAttacks"],
    ),
    name(
        "cold damage taken from attack hits",
        &["ColdDamageTakenFromAttacks"],
    ),
    name("cold damage taken over time", &["ColdDamageTakenOverTime"]),
    name("fire damage taken", &["FireDamageTaken"]),
    name("fire damage from hits taken", &["FireDamageFromHitsTaken"]),
    name("fire damage taken when hit", &["FireDamageTakenWhenHit"]),
    name("fire damage taken from hits", &["FireDamageTakenWhenHit"]),
    name(
        "fire damage taken from attacks",
        &["FireDamageTakenFromAttacks"],
    ),
    name(
        "fire damage taken from attack hits",
        &["FireDamageTakenFromAttacks"],
    ),
    name("fire damage taken over time", &["FireDamageTakenOverTime"]),
    name("burning damage taken", &["FireDamageTakenOverTime"]),
    name("chaos damage taken", &["ChaosDamageTaken"]),
    name(
        "chaos damage from hits taken",
        &["ChaosDamageFromHitsTaken"],
    ),
    name("chaos damage taken when hit", &["ChaosDamageTakenWhenHit"]),
    name("chaos damage taken from hits", &["ChaosDamageTakenWhenHit"]),
    name(
        "chaos damage taken from attacks",
        &["ChaosDamageTakenFromAttacks"],
    ),
    name(
        "chaos damage taken from attack hits",
        &["ChaosDamageTakenFromAttacks"],
    ),
    name(
        "chaos damage taken over time",
        &["ChaosDamageTakenOverTime"],
    ),
    name(
        "chaos damage over time taken",
        &["ChaosDamageTakenOverTime"],
    ),
    name("elemental taken", &["ElementalDamageTaken"]),
    name("elemental damage taken", &["ElementalDamageTaken"]),
    name(
        "elemental damage from hits taken",
        &["ElementalDamageFromHitsTaken"],
    ),
    name(
        "elemental damage taken when hit",
        &["ElementalDamageTakenWhenHit"],
    ),
    name(
        "elemental damage taken from hits",
        &["ElementalDamageTakenWhenHit"],
    ),
    name(
        "elemental damage taken over time",
        &["ElementalDamageTakenOverTime"],
    ),
    name(
        "cold and lightning damage taken",
        &["ColdDamageTaken", "LightningDamageTaken"],
    ),
    name(
        "fire and lightning damage taken",
        &["FireDamageTaken", "LightningDamageTaken"],
    ),
    name(
        "fire and cold damage taken",
        &["FireDamageTaken", "ColdDamageTaken"],
    ),
    name(
        "physical and chaos damage taken",
        &["PhysicalDamageTaken", "ChaosDamageTaken"],
    ),
    name(
        "reflected elemental damage taken",
        &["ElementalReflectedDamageTaken"],
    ),
];
