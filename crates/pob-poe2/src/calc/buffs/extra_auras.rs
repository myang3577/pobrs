//! Auras that modifier lines give, such as `You and Allies in your Presence have ...`.

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::modifier_scaling::scale_one;
use crate::calc::setup::Env;
use crate::calc::skill::minions::listed_mods;

/// Adds the `ExtraAura` modifiers to the player (`CalcPerform.lua:3259-3270`).
pub(in crate::calc) fn apply_extra_auras(env: &mut Env) {
    let cfg = EvalConfig::default();
    let names = ["BuffEffectOnSelf", "AuraEffectOnSelf"];
    let inc = env.db.sum(ModType::Inc, &names, &cfg);
    let scale = (1.0 + inc / 100.0) * env.db.more(&names, &cfg);
    for modifier in listed_mods(env, "ExtraAura") {
        let scaled = scale_one(env, modifier, scale);
        env.db.add_mod(scaled);
    }
}
