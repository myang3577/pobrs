//! Enemy-side modifiers: base condition effects and config inputs (`CalcSetup.lua:80-86,130`).

use pob_core::mod_db::{Mod, ModDB, ModFlags, ModStore, ModTag, ModType};

use crate::calc::config::Config;

/// Effect of Covered in Ash and Covered in Frost from the config (`ConfigOptions.lua:2036`).
const COVERED_IN_EFFECT: f64 = 20.0;

/// Modifiers that the enemy conditions Debilitated, Malignant Madness, Intimidated, Unnerved,
/// Blinded, Frozen, and Crushed apply to the enemy.
pub(super) fn add_condition_effects(enemy_db: &mut ModDB<'_>) {
    for condition in ["Debilitated", "MalignantMadness"] {
        enemy_db.add_mod(
            Mod::number("Damage", ModType::More, -10.0)
                .with_source("Base")
                .with_tag(ModTag::condition(condition)),
        );
    }
    for (condition, flags) in [
        ("Intimidated", ModFlags::ATTACK),
        ("Unnerved", ModFlags::SPELL),
    ] {
        enemy_db.add_mod(
            Mod::number("DamageTaken", ModType::Inc, 10.0)
                .with_flags(flags)
                .with_source("Base")
                .with_tag(ModTag::condition(condition)),
        );
    }
    enemy_db.add_mod(
        Mod::flag("Blind")
            .with_source("Base")
            .with_tag(ModTag::condition("Blinded")),
    );
    enemy_db.add_mod(
        Mod::flag("Freeze")
            .with_source("Base")
            .with_tag(ModTag::condition("Frozen")),
    );
    enemy_db.add_mod(
        Mod::number("PhysicalDamageReduction", ModType::Base, -15.0)
            .with_source("Base")
            .with_tag(ModTag::condition("Crushed")),
    );
}

/// Adds the covered-in effects of the config. `apply_enemy_modifiers` turns them into damage
/// taken by the enemy.
pub(super) fn add_covered_in_effects(db: &mut ModDB<'_>, config: &Config) {
    for (input, effect, source) in [
        (
            "conditionEnemyCoveredInAsh",
            "CoveredInAshEffect",
            "Covered in Ash",
        ),
        (
            "conditionEnemyCoveredInFrost",
            "CoveredInFrostEffect",
            "Covered in Frost",
        ),
    ] {
        if config.flag(input) {
            db.add_mod(Mod::number(effect, ModType::Base, COVERED_IN_EFFECT).with_source(source));
        }
    }
}

/// Adds enemy config modifiers and multipliers (`ConfigOptions.lua`).
pub(super) fn add_enemy_multipliers(enemy_db: &mut ModDB<'_>, config: &Config) {
    if config.flag("conditionEnemyOnProfaneGround") {
        for (name, value) in [("CurseEffectOnSelf", 10.0), ("SelfCritChance", 100.0)] {
            enemy_db.add_mod(Mod::number(name, ModType::Inc, value).with_source("Profane Ground"));
        }
    }
    if let Some(reduction) = config.number("enemyPhysicalReduction") {
        enemy_db.add_mod(
            Mod::number("PhysicalDamageReduction", ModType::Base, reduction)
                .with_source("EnemyConfig"),
        );
    }
    for (stacks, name, condition) in [
        (
            config.count("multiplierWitheredStackCount"),
            "Multiplier:WitheredStack",
            "Effective",
        ),
        (
            config.number("multiplierImpalesOnEnemy"),
            "Multiplier:ImpaleStacks",
            "Combat",
        ),
    ] {
        if let Some(stacks) = stacks {
            enemy_db.add_mod(
                Mod::number(name, ModType::Base, stacks)
                    .with_source("Config")
                    .with_tag(ModTag::condition(condition)),
            );
        }
    }
    if let Some(seconds) = config.input_number("enemyMultiplierEnemyPresenceSeconds") {
        enemy_db
            .state
            .set_multiplier("EnemyPresenceSeconds", seconds);
    }
}
