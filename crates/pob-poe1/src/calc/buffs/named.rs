//! Named global buffs applied after skills and flasks (`Onslaught` and `Arcane Surge`).

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType};

use crate::calc::setup::Env;

fn has_condition(env: &Env<'_>, name: &str) -> bool {
    env.db.state.conditions.get(name) == Some(&true)
        || env
            .db
            .flag(&[&format!("Condition:{name}")], &EvalConfig::default())
}

pub(super) fn apply_named_buffs(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    if env.db.flag(&["Onslaught"], &cfg) || has_condition(env, "Onslaught") {
        env.db.state.set_condition("Onslaught", true);
        let flask_inc = env
            .db
            .state
            .stats
            .get("SilverFlaskEffectInc")
            .copied()
            .unwrap_or(0.0);
        let onslaught_inc =
            env.db
                .sum(ModType::Inc, &["OnslaughtEffect", "BuffEffectOnSelf"], &cfg);
        let effect = (20.0 * (1.0 + (flask_inc + onslaught_inc) / 100.0)).floor();
        env.db.add_mod(
            Mod::number("Speed", ModType::Inc, effect)
                .with_flags(ModFlags::ATTACK)
                .with_source("Onslaught"),
        );
        env.db.add_mod(
            Mod::number("Speed", ModType::Inc, effect)
                .with_flags(ModFlags::CAST)
                .with_source("Onslaught"),
        );
        env.db
            .add_mod(Mod::number("MovementSpeed", ModType::Inc, effect).with_source("Onslaught"));
    }
    if has_condition(env, "AffectedByArcaneSurge") || has_condition(env, "ArcaneSurge") {
        env.db.state.set_condition("AffectedByArcaneSurge", true);
        let inc = env.db.sum(
            ModType::Inc,
            &["ArcaneSurgeEffect", "BuffEffectOnSelf"],
            &cfg,
        );
        let player_cfg = EvalConfig {
            actor: Some("player".to_owned()),
            ..EvalConfig::default()
        };
        let flask_share = env.db.sum(ModType::Inc, &["FlaskEffect"], &player_cfg) / 100.0
            * env
                .db
                .sum(ModType::Base, &["FlaskEffectToArcaneSurgeEffect"], &cfg)
            / 100.0;
        let effect = 1.0 + inc / 100.0 + flask_share;
        let mana_regen = env
            .db
            .max_val(&["ArcaneSurgeManaRegen"], &cfg)
            .unwrap_or(30.0)
            * effect;
        let cast_speed = env
            .db
            .max_val(&["ArcaneSurgeCastSpeed"], &cfg)
            .unwrap_or(20.0)
            * effect;
        env.db.add_mod(
            Mod::number("ManaRegen", ModType::Inc, mana_regen).with_source("Arcane Surge"),
        );
        env.db.add_mod(
            Mod::number("Speed", ModType::Inc, cast_speed)
                .with_flags(ModFlags::CAST)
                .with_source("Arcane Surge"),
        );
        if env.db.flag(&["ArcaneSurgeCastSpeedToMovementSpeed"], &cfg) {
            env.db.add_mod(
                Mod::number("MovementSpeed", ModType::Inc, cast_speed).with_source("Arcane Surge"),
            );
        }
        let spell_dmg = env.db.max_val(&["ArcaneSurgeDamage"], &cfg).unwrap_or(0.0);
        if spell_dmg != 0.0 {
            env.db.add_mod(
                Mod::number("Damage", ModType::More, spell_dmg * effect)
                    .with_flags(ModFlags::SPELL)
                    .with_source("Arcane Surge"),
            );
        }
    }
}
