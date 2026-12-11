//! Effects of Adrenaline and Chaotic Might (`CalcPerform.lua`).

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType};

use super::has_condition;
use crate::calc::setup::Env;

pub(super) fn apply(env: &mut Env) {
    let cfg = EvalConfig::default();
    let effect = 1.0 + env.db.sum(ModType::Inc, &["BuffEffectOnSelf"], &cfg) / 100.0;
    if env.db.flag(&["ChaoticMight"], &cfg) || has_condition(env, "ChaoticMight", &cfg) {
        env.db.add_mod(
            Mod::number(
                "PhysicalDamageGainAsChaos",
                ModType::Base,
                (30.0 * effect).floor(),
            )
            .with_source("Chaotic Might"),
        );
    }
    if env.db.flag(&["Adrenaline"], &cfg) || has_condition(env, "Adrenaline", &cfg) {
        let source = "Adrenaline";
        let speed = (25.0 * effect).floor();
        env.db.add_list(&[
            Mod::number("Damage", ModType::Inc, (100.0 * effect).floor()).with_source(source),
            Mod::number("MovementSpeed", ModType::Inc, speed).with_source(source),
            Mod::number(
                "PhysicalDamageReduction",
                ModType::Base,
                (10.0 * effect).floor(),
            )
            .with_source(source),
        ]);
        for flags in [ModFlags::ATTACK, ModFlags::CAST] {
            env.db.add_mod(
                Mod::number("Speed", ModType::Inc, speed)
                    .with_flags(flags)
                    .with_source(source),
            );
        }
    }
}
