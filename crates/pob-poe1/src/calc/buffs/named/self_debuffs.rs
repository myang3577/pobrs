//! Blind of the player and the enemy, and Freeze and Mana Burn of the player (`doActorMisc`,
//! `CalcPerform.lua:873-964`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

use super::has_condition;
use crate::calc::modlib::modifier;
use crate::calc::setup::Env;

pub(super) fn apply(env: &mut Env<'_>) {
    blind(&mut env.db);
    blind(&mut env.enemy_db);
    freeze(env);
    mana_burn(env);
}

/// Blind of an actor lowers its accuracy and evasion.
fn blind(db: &mut ModDB<'_>) {
    let cfg = EvalConfig::default();
    if !(db.flag(&["Blind"], &cfg) || db.get_condition("Blinded", &cfg))
        || db.flag(&["CannotBeBlinded", "UnaffectedByBlind"], &cfg)
    {
        return;
    }
    let inc = db.sum(ModType::Inc, &["BlindEffect", "BuffEffectOnSelf"], &cfg);
    let limit = db
        .override_val(&["BlindEffect"], &cfg)
        .and_then(|value| value.as_number())
        .map_or(f64::INFINITY, |value| value / 100.0);
    let penalty = (-20.0 * (1.0 + inc / 100.0).min(limit)).floor();
    for stat in ["Accuracy", "Evasion"] {
        db.add_mod(Mod::number(stat, ModType::More, penalty).with_source("Blind"));
    }
}

fn freeze(env: &mut Env<'_>) {
    if has_condition(env, "Frozen") {
        let effect = modifier(&env.db, &EvalConfig::default(), &["SelfChillEffect"]);
        let slow = (70.0 * effect).floor().max(0.0);
        env.db
            .add_mod(Mod::number("ActionSpeed", ModType::Inc, -slow).with_source("Freeze"));
    }
}

fn mana_burn(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    let Some(configured) = env
        .config
        .input_number("multiplierManaBurnStacks")
        .filter(|stacks| *stacks > 0.0)
    else {
        return;
    };
    let max = env.db.sum(ModType::Base, &["MaxManaBurnStacks"], &cfg);
    let stacks = if max == 0.0 {
        configured
    } else {
        configured.min(max)
    };
    let weeping = env
        .db
        .flag(&["Condition:WeepingWoundsInsteadOfManaBurn"], &cfg);
    let total = if weeping {
        "Multiplier:WeepingWoundsStacks"
    } else {
        "Multiplier:EffectiveManaBurnStacks"
    };
    let other = env
        .db
        .sum(ModType::Base, &["EffectiveManaBurnStacks"], &cfg);
    for (name, value) in [
        ("Multiplier:ManaBurnStacks", stacks),
        (total, stacks + other),
    ] {
        env.db
            .add_mod(Mod::number(name, ModType::Base, value).with_source("Config"));
    }
}
