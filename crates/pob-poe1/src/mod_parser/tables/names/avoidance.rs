//! Block, dodge, avoidance, and stun.

use crate::mod_parser::part::part;
use crate::mod_parser::tag::{cond, global};

use super::{NameEntry, name, name_with};

pub(super) static AVOIDANCE_NAMES: &[NameEntry] = &[
    // Other defences
    name("to dodge attacks", &["AttackDodgeChance"]),
    name("to dodge attack hits", &["AttackDodgeChance"]),
    name("to dodge spells", &["SpellDodgeChance"]),
    name("to dodge spell hits", &["SpellDodgeChance"]),
    name("to dodge spell damage", &["SpellDodgeChance"]),
    name(
        "to dodge attacks and spells",
        &["AttackDodgeChance", "SpellDodgeChance"],
    ),
    name(
        "to dodge attacks and spell damage",
        &["AttackDodgeChance", "SpellDodgeChance"],
    ),
    name(
        "to dodge attack and spell hits",
        &["AttackDodgeChance", "SpellDodgeChance"],
    ),
    name(
        "to dodge attack or spell hits",
        &["AttackDodgeChance", "SpellDodgeChance"],
    ),
    name("to suppress spell damage", &["SpellSuppressionChance"]),
    name(
        "amount of suppressed spell damage prevented",
        &["SpellSuppressionEffect"],
    ),
    name(
        "to amount of suppressed spell damage prevented",
        &["SpellSuppressionEffect"],
    ),
    name("to block", &["BlockChance"]),
    name("to block attacks", &["BlockChance"]),
    name("to block attack damage", &["BlockChance"]),
    name("block chance", &["BlockChance"]),
    name("chance to block", &["BlockChance"]),
    name_with("block chance with staves", &["BlockChance"], || {
        part().tag(cond("UsingStaff"))
    }),
    name_with("to block with staves", &["BlockChance"], || {
        part().tag(cond("UsingStaff"))
    }),
    name(
        "block chance against projectiles",
        &["ProjectileBlockChance"],
    ),
    name(
        "to block projectile attack damage",
        &["ProjectileBlockChance"],
    ),
    name(
        "to block projectile spell damage",
        &["ProjectileSpellBlockChance"],
    ),
    name("spell block chance", &["SpellBlockChance"]),
    name("to block spells", &["SpellBlockChance"]),
    name("to block spell damage", &["SpellBlockChance"]),
    name(
        "chance to block attacks and spells",
        &["BlockChance", "SpellBlockChance"],
    ),
    name(
        "chance to block attack and spell damage",
        &["BlockChance", "SpellBlockChance"],
    ),
    name(
        "to block attack and spell damage",
        &["BlockChance", "SpellBlockChance"],
    ),
    name("maximum block chance", &["BlockChanceMax"]),
    name("maximum chance to block attack damage", &["BlockChanceMax"]),
    name(
        "maximum chance to block spell damage",
        &["SpellBlockChanceMax"],
    ),
    name("life gained when you block", &["LifeOnBlock"]),
    name("mana gained when you block", &["ManaOnBlock"]),
    name("energy shield when you block", &["EnergyShieldOnBlock"]),
    name(
        "maximum chance to dodge spell hits",
        &["SpellDodgeChanceMax"],
    ),
    name(
        "to avoid all damage from hits",
        &["AvoidAllDamageFromHitsChance"],
    ),
    name(
        "to avoid physical damage from hits",
        &["AvoidPhysicalDamageChance"],
    ),
    name("to avoid fire damage when hit", &["AvoidFireDamageChance"]),
    name("to avoid fire damage from hits", &["AvoidFireDamageChance"]),
    name("to avoid cold damage when hit", &["AvoidColdDamageChance"]),
    name("to avoid cold damage from hits", &["AvoidColdDamageChance"]),
    name(
        "to avoid lightning damage when hit",
        &["AvoidLightningDamageChance"],
    ),
    name(
        "to avoid lightning damage from hits",
        &["AvoidLightningDamageChance"],
    ),
    name(
        "to avoid elemental damage when hit",
        &[
            "AvoidFireDamageChance",
            "AvoidColdDamageChance",
            "AvoidLightningDamageChance",
        ],
    ),
    name(
        "to avoid elemental damage from hits",
        &[
            "AvoidFireDamageChance",
            "AvoidColdDamageChance",
            "AvoidLightningDamageChance",
        ],
    ),
    name(
        "to avoid damage of each element from hits",
        &[
            "AvoidFireDamageChance",
            "AvoidColdDamageChance",
            "AvoidLightningDamageChance",
        ],
    ),
    name("to avoid projectiles", &["AvoidProjectilesChance"]),
    name("to avoid being stunned", &["AvoidStun"]),
    name(
        "to avoid interruption from stuns while casting",
        &["AvoidInterruptStun"],
    ),
    name("to ignore stuns while casting", &["AvoidInterruptStun"]),
    name("to avoid being shocked", &["AvoidShock"]),
    name("to avoid being frozen", &["AvoidFreeze"]),
    name("to avoid being chilled", &["AvoidChill"]),
    name(
        "to avoid being chilled or frozen",
        &["AvoidChill", "AvoidFreeze"],
    ),
    name("to avoid being ignited", &["AvoidIgnite"]),
    name(
        "to avoid non-damaging ailments on you",
        &[
            "AvoidShock",
            "AvoidFreeze",
            "AvoidChill",
            "AvoidSap",
            "AvoidBrittle",
            "AvoidScorch",
        ],
    ),
    name("to avoid blind", &["AvoidBlind"]),
    name("to avoid elemental ailments", &["AvoidElementalAilments"]),
    name(
        "to avoid elemental status ailments",
        &["AvoidElementalAilments"],
    ),
    name("to avoid ailments", &["AvoidAilments"]),
    name("to avoid status ailments", &["AvoidAilments"]),
    name("to avoid bleeding", &["AvoidBleed"]),
    name("to avoid being poisoned", &["AvoidPoison"]),
    name("to avoid being impaled", &["AvoidImpale"]),
    name(
        "damage is taken from mana before life",
        &["DamageTakenFromManaBeforeLife"],
    ),
    name(
        "lightning damage is taken from mana before life",
        &["LightningDamageTakenFromManaBeforeLife"],
    ),
    name(
        "damage taken from mana before life",
        &["DamageTakenFromManaBeforeLife"],
    ),
    name("effect of curses on you", &["CurseEffectOnSelf"]),
    name("effect of curses on them", &["CurseEffectOnSelf"]),
    name("effect of exposure on you", &["ExposureEffectOnSelf"]),
    name("effect of withered on you", &["WitherEffectOnSelf"]),
    name("life recovery rate", &["LifeRecoveryRate"]),
    name("mana recovery rate", &["ManaRecoveryRate"]),
    name("energy shield recovery rate", &["EnergyShieldRecoveryRate"]),
    name("energy shield regeneration rate", &["EnergyShieldRegen"]),
    name(
        "recovery rate of life, mana and energy shield",
        &[
            "LifeRecoveryRate",
            "ManaRecoveryRate",
            "EnergyShieldRecoveryRate",
        ],
    ),
    name(
        "recovery rate of life and energy shield",
        &["LifeRecoveryRate", "EnergyShieldRecoveryRate"],
    ),
    name_with(
        "maximum life, mana and global energy shield",
        &["Life", "Mana", "EnergyShield"],
        || part().tag(global()),
    ),
    name(
        "non-chaos damage taken bypasses energy shield",
        &[
            "PhysicalEnergyShieldBypass",
            "LightningEnergyShieldBypass",
            "ColdEnergyShieldBypass",
            "FireEnergyShieldBypass",
        ],
    ),
    name(
        "armour applies to fire, cold and lightning damage taken from hits",
        &[
            "ArmourAppliesToFireDamageTaken",
            "ArmourAppliesToColdDamageTaken",
            "ArmourAppliesToLightningDamageTaken",
        ],
    ),
    name("damage taken recouped as life", &["LifeRecoup"]),
    name(
        "physical damage taken recouped as life",
        &["PhysicalLifeRecoup"],
    ),
    name(
        "lightning damage taken recouped as life",
        &["LightningLifeRecoup"],
    ),
    name("cold damage taken recouped as life", &["ColdLifeRecoup"]),
    name("fire damage taken recouped as life", &["FireLifeRecoup"]),
    name("chaos damage taken recouped as life", &["ChaosLifeRecoup"]),
    name(
        "damage taken recouped as energy shield",
        &["EnergyShieldRecoup"],
    ),
    name("damage taken recouped as mana", &["ManaRecoup"]),
    name(
        "damage taken recouped as life, mana and energy shield",
        &["LifeRecoup", "EnergyShieldRecoup", "ManaRecoup"],
    ),
    name("recovery from recoup", &["RecoupRecoveryAmount"]),
    name(
        "missing unreserved life before being hit by an enemy",
        &["MissingLifeBeforeEnemyHit"],
    ),
    name(
        "missing unreserved mana before being hit by an enemy",
        &["MissingManaBeforeEnemyHit"],
    ),
    // Stun/knockback modifiers
    name("stun recovery", &["StunRecovery"]),
    name("stun and block recovery", &["StunRecovery"]),
    name("block and stun recovery", &["StunRecovery"]),
    name("stun duration on you", &["StunDuration"]),
    name("stun threshold", &["StunThreshold"]),
    name("block recovery", &["BlockRecovery"]),
    name("enemy stun threshold", &["EnemyStunThreshold"]),
    name("stun duration on enemies", &["EnemyStunDuration"]),
    name("stun duration", &["EnemyStunDuration"]),
    name(
        "to double stun duration",
        &["DoubleEnemyStunDurationChance"],
    ),
    name("to knock enemies back on hit", &["EnemyKnockbackChance"]),
    name("knockback distance", &["EnemyKnockbackDistance"]),
];
