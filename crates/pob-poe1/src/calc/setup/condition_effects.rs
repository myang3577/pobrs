//! Effects of conditions on the player and the enemy (`calcs.initModDB`, `CalcSetup.lua:80-130`).

use pob_core::mod_db::{Mod, ModDB, ModFlags, ModStore, ModTag, ModType};

/// Adds the effects of the conditions that the player and the enemy share.
fn add_shared_effects(db: &mut ModDB<'_>) {
    for m in [
        Mod::while_condition("MovementSpeed", ModType::Inc, -30.0, "Maimed"),
        Mod::while_condition("DamageTaken", ModType::Inc, 10.0, "Intimidated")
            .with_flags(ModFlags::ATTACK),
        Mod::while_condition("DamageTaken", ModType::Inc, 10.0, "Unnerved")
            .with_flags(ModFlags::SPELL),
        Mod::while_condition("Damage", ModType::More, -10.0, "Debilitated"),
        Mod::while_condition("MovementSpeed", ModType::More, -20.0, "Debilitated"),
        Mod::while_condition("PhysicalDamageReduction", ModType::Base, -15.0, "Crushed"),
    ] {
        db.add_mod(m);
    }
}

/// Adds the effects of the conditions and of Mana Burn of the player. Other stages apply Blind and
/// Freeze.
pub(super) fn add_player_effects(db: &mut ModDB<'_>) {
    add_shared_effects(db);
    db.add_mod(
        Mod::number("ManaDegenPercentTincture", ModType::Base, 1.0)
            .with_source("Base")
            .with_tag(ModTag::multiplier("EffectiveManaBurnStacks")),
    );
}

/// Adds the effects of the conditions of the enemy.
pub(super) fn add_enemy_effects(enemy_db: &mut ModDB<'_>) {
    add_shared_effects(enemy_db);
    for m in [
        Mod::while_condition("Damage", ModType::More, -10.0, "MalignantMadness"),
        Mod::while_condition("ActionSpeed", ModType::Inc, -10.0, "MalignantMadness"),
        Mod::flag("Blind")
            .with_source("Base")
            .with_tag(ModTag::condition("Blinded")),
        Mod::flag("Freeze")
            .with_source("Base")
            .with_tag(ModTag::condition("Frozen")),
    ] {
        enemy_db.add_mod(m);
    }
}
