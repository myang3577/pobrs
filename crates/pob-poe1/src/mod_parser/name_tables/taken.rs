//! Names for evasion, dodge, block, and damage taken modifiers.

use crate::mod_parser::spec::{NameEntry as N, TagSpec};

pub(in crate::mod_parser) static TAKEN_NAMES: &[N] = &[
    N::new("to evade", &["EvadeChance"]),
    N::new("chance to evade", &["EvadeChance"]),
    N::new("to evade attacks", &["EvadeChance"]),
    N::new("to evade attack hits", &["EvadeChance"]),
    N::new("chance to evade attacks", &["EvadeChance"]),
    N::new("chance to evade attack hits", &["EvadeChance"]),
    N::new(
        "chance to evade projectile attacks",
        &["ProjectileEvadeChance"],
    ),
    N::new("chance to evade melee attacks", &["MeleeEvadeChance"]),
    N::new("evasion rating against melee attacks", &["MeleeEvasion"]),
    N::new(
        "evasion rating against projectile attacks",
        &["ProjectileEvasion"],
    ),
    N::new(
        "physical damage reduction from hits",
        &["PhysicalDamageReductionWhenHit"],
    ),
    N::new("elemental damage reduction", &["ElementalDamageReduction"]),
    N::new(
        "all elemental resistances and maximum elemental resistances",
        &["ElementalResist", "ElementalResistMax"],
    ),
    N::new("damage taken when hit", &["DamageTakenWhenHit"]),
    N::new("attack damage taken", &["AttackDamageTaken"]),
    N::new("spell damage taken", &["SpellDamageTaken"]),
    N::new(
        "physical damage from hits taken",
        &["PhysicalDamageFromHitsTaken"],
    ),
    N::new(
        "physical damage taken when hit",
        &["PhysicalDamageTakenWhenHit"],
    ),
    N::new(
        "physical damage taken from attacks",
        &["PhysicalDamageTakenFromAttacks"],
    ),
    N::new(
        "physical damage taken from attack hits",
        &["PhysicalDamageTakenFromAttacks"],
    ),
    N::new(
        "physical damage taken from projectile attacks",
        &["PhysicalDamageTakenFromProjectileAttacks"],
    ),
    N::new(
        "physical damage taken from projectile attack hits",
        &["PhysicalDamageTakenFromProjectileAttacks"],
    ),
    N::new(
        "fire, cold and lightning damage taken from spell hits",
        &[
            "FireDamageTakenFromSpells",
            "ColdDamageTakenFromSpells",
            "LightningDamageTakenFromSpells",
        ],
    ),
    N::new(
        "damage taken of each damage type from spell hits",
        &["DamageTakenFromSpells"],
    ),
    N::new(
        "physical damage taken over time",
        &["PhysicalDamageTakenOverTime"],
    ),
    N::new(
        "physical damage over time damage taken",
        &["PhysicalDamageTakenOverTime"],
    ),
    N::new(
        "reflected physical damage taken",
        &["PhysicalReflectedDamageTaken"],
    ),
    N::new(
        "lightning damage from hits taken",
        &["LightningDamageFromHitsTaken"],
    ),
    N::new(
        "lightning damage taken when hit",
        &["LightningDamageTakenWhenHit"],
    ),
    N::new(
        "lightning damage taken from attacks",
        &["LightningDamageTakenFromAttacks"],
    ),
    N::new(
        "lightning damage taken from attack hits",
        &["LightningDamageTakenFromAttacks"],
    ),
    N::new(
        "lightning damage taken over time",
        &["LightningDamageTakenOverTime"],
    ),
    N::new("cold damage from hits taken", &["ColdDamageFromHitsTaken"]),
    N::new("cold damage taken when hit", &["ColdDamageTakenWhenHit"]),
    N::new(
        "cold damage taken from attacks",
        &["ColdDamageTakenFromAttacks"],
    ),
    N::new(
        "cold damage taken from attack hits",
        &["ColdDamageTakenFromAttacks"],
    ),
    N::new("cold damage taken over time", &["ColdDamageTakenOverTime"]),
    N::new("fire damage from hits taken", &["FireDamageFromHitsTaken"]),
    N::new("fire damage taken when hit", &["FireDamageTakenWhenHit"]),
    N::new(
        "fire damage taken from attacks",
        &["FireDamageTakenFromAttacks"],
    ),
    N::new(
        "fire damage taken from attack hits",
        &["FireDamageTakenFromAttacks"],
    ),
    N::new("fire damage taken over time", &["FireDamageTakenOverTime"]),
    N::new("burning damage taken", &["FireDamageTakenOverTime"]),
    N::new(
        "chaos damage from hits taken",
        &["ChaosDamageFromHitsTaken"],
    ),
    N::new("chaos damage taken when hit", &["ChaosDamageTakenWhenHit"]),
    N::new(
        "chaos damage taken from attacks",
        &["ChaosDamageTakenFromAttacks"],
    ),
    N::new(
        "chaos damage taken from attack hits",
        &["ChaosDamageTakenFromAttacks"],
    ),
    N::new(
        "chaos damage taken over time",
        &["ChaosDamageTakenOverTime"],
    ),
    N::new("elemental taken", &["ElementalDamageTaken"]),
    N::new(
        "elemental damage from hits taken",
        &["ElementalDamageFromHitsTaken"],
    ),
    N::new(
        "elemental damage taken when hit",
        &["ElementalDamageTakenWhenHit"],
    ),
    N::new(
        "elemental damage taken over time",
        &["ElementalDamageTakenOverTime"],
    ),
    N::new(
        "cold and lightning damage taken",
        &["ColdDamageTaken", "LightningDamageTaken"],
    ),
    N::new(
        "fire and lightning damage taken",
        &["FireDamageTaken", "LightningDamageTaken"],
    ),
    N::new(
        "fire and cold damage taken",
        &["FireDamageTaken", "ColdDamageTaken"],
    ),
    N::new(
        "physical and chaos damage taken",
        &["PhysicalDamageTaken", "ChaosDamageTaken"],
    ),
    N::new(
        "reflected elemental damage taken",
        &["ElementalReflectedDamageTaken"],
    ),
    N::new("to dodge attacks", &["AttackDodgeChance"]),
    N::new("to dodge attack hits", &["AttackDodgeChance"]),
    N::new("to dodge spells", &["SpellDodgeChance"]),
    N::new("to dodge spell hits", &["SpellDodgeChance"]),
    N::new("to dodge spell damage", &["SpellDodgeChance"]),
    N::new(
        "to dodge attacks and spells",
        &["AttackDodgeChance", "SpellDodgeChance"],
    ),
    N::new(
        "to dodge attacks and spell damage",
        &["AttackDodgeChance", "SpellDodgeChance"],
    ),
    N::new(
        "to dodge attack and spell hits",
        &["AttackDodgeChance", "SpellDodgeChance"],
    ),
    N::new(
        "to dodge attack or spell hits",
        &["AttackDodgeChance", "SpellDodgeChance"],
    ),
    N::new("to block attacks", &["BlockChance"]),
    N::new("block chance with staves", &["BlockChance"]).tags(&[TagSpec::Cond("UsingStaff")]),
    N::new("to block with staves", &["BlockChance"]).tags(&[TagSpec::Cond("UsingStaff")]),
    N::new(
        "to block projectile attack damage",
        &["ProjectileBlockChance"],
    ),
    N::new(
        "to block projectile spell damage",
        &["ProjectileSpellBlockChance"],
    ),
    N::new("spell block chance", &["SpellBlockChance"]),
    N::new("to block spells", &["SpellBlockChance"]),
    N::new(
        "to block attack and spell damage",
        &["BlockChance", "SpellBlockChance"],
    ),
    N::new("maximum block chance", &["BlockChanceMax"]),
    N::new(
        "maximum chance to dodge spell hits",
        &["SpellDodgeChanceMax"],
    ),
    N::new(
        "lightning damage is taken from mana before life",
        &["LightningDamageTakenFromManaBeforeLife"],
    ),
    N::new(
        "non-chaos damage taken bypasses energy shield",
        &[
            "PhysicalEnergyShieldBypass",
            "LightningEnergyShieldBypass",
            "ColdEnergyShieldBypass",
            "FireEnergyShieldBypass",
        ],
    ),
    N::new(
        "missing unreserved life before being hit by an enemy",
        &["MissingLifeBeforeEnemyHit"],
    ),
    N::new(
        "missing unreserved mana before being hit by an enemy",
        &["MissingManaBeforeEnemyHit"],
    ),
    N::new(
        "to ignore enemy physical damage reduction",
        &["ChanceToIgnoreEnemyPhysicalDamageReduction"],
    ),
    N::new("resistance shrine buff", &["Condition:ResistanceShrine"]),
    N::new(
        "maximum life, mana and global energy shield",
        &["Life", "Mana", "EnergyShield"],
    )
    .tags(&[TagSpec::Global]),
];
