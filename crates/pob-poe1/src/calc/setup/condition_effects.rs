//! Effects of conditions on the player and the enemy (`calcs.initModDB`, `CalcSetup.lua:80-130`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModTag, ModType};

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
        Mod::flag("Condition:Burning")
            .with_source("Base")
            .with_tag(ModTag::condition("Ignited")),
    ] {
        db.add_mod(m);
    }
    // A party member can intimidate or unnerve the actor.
    for (condition, flags) in [
        ("Intimidated", ModFlags::ATTACK),
        ("Unnerved", ModFlags::SPELL),
    ] {
        let by_party = format!("Party:{condition}");
        db.add_mod(
            Mod::number("DamageTaken", ModType::Inc, 10.0)
                .with_source("Base")
                .with_flags(flags)
                .with_tag(ModTag::not_condition(condition))
                .with_tag(ModTag::condition(&by_party)),
        );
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

/// Adds the effects of Alchemist's Genius, which the flasks need.
pub(super) fn add_alchemists_genius(db: &mut ModDB<'_>) {
    let cfg = EvalConfig::default();
    if !db.get_condition("AlchemistsGenius", &cfg) {
        return;
    }
    let effect = 1.0 + db.sum(ModType::Inc, &["BuffEffectOnSelf"], &cfg) / 100.0;
    for (name, value) in [("FlaskEffect", 10.0), ("FlaskChargesGained", 20.0)] {
        let value: f64 = value * effect;
        db.add_mod(
            Mod::number(name, ModType::Inc, value.floor()).with_source("Alchemist's Genius"),
        );
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alchemists_genius_scales_with_the_effect_of_buffs() {
        let mut db = ModDB::default();
        add_alchemists_genius(&mut db);
        let flask_effect =
            |db: &ModDB<'_>| db.sum(ModType::Inc, &["FlaskEffect"], &EvalConfig::default());
        assert!(flask_effect(&db) < 1.0);
        db.add_mod(Mod::flag("Condition:AlchemistsGenius"));
        db.add_mod(Mod::number("BuffEffectOnSelf", ModType::Inc, 25.0));
        add_alchemists_genius(&mut db);
        assert!((flask_effect(&db) - 12.0).abs() < 1e-9);
    }

    #[test]
    fn an_ignited_enemy_is_burning() {
        let mut db = ModDB::default();
        add_enemy_effects(&mut db);
        let burning = |db: &ModDB<'_>| db.flag(&["Condition:Burning"], &EvalConfig::default());
        assert!(!burning(&db));
        db.state.set_condition("Ignited", true);
        assert!(burning(&db));
    }
}
