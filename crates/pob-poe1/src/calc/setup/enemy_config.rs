//! Enemy-side modifiers: base condition effects (`CalcSetup.lua:80-86`).

use pob_core::mod_db::{Mod, ModDB, ModFlags, ModStore, ModTag, ModType};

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
