//! Auras that modifier lines give, such as `You and Allies in your Presence have ...`, and the
//! modifiers that they add to the auras of skills, such as `Banners also grant ...`.

use std::collections::BTreeSet;

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use super::apply::meets_effect_condition;
use super::minion_casts::extra_aura_mods;
use super::modifier_scaling::scale_one;
use crate::calc::setup::Env;
use crate::calc::skill::GlobalMod;
use crate::calc::skill::minions::{inner_mods, listed_mods};

/// Modifiers of auras that upstream does not give to totems.
const NOT_ON_TOTEMS: [&str; 3] = ["Speed", "CritMultiplier", "CritChance"];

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

/// The modifiers that each aura of a skill gets from `ExtraAuraEffect`. The skill can have its own
/// conditions, such as a planted banner.
pub(super) fn of_skill(
    env: &Env,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    global_mods: &[GlobalMod],
) -> Vec<GlobalMod> {
    let extra = extra_aura_mods(skill_db, cfg);
    if extra.is_empty() {
        return Vec::new();
    }
    let mut names = BTreeSet::new();
    global_mods
        .iter()
        .filter(|gm| {
            gm.effect_type == "Aura"
                && meets_effect_condition(env, skill_db, gm, cfg)
                && names.insert(&gm.effect_name)
        })
        .flat_map(|gm| {
            extra.iter().map(|modifier| GlobalMod {
                modifier: modifier.clone(),
                scalar: None,
                raw_tags: Vec::new(),
                ..gm.clone()
            })
        })
        .collect()
}

/// Number of `ExtraAura` modifiers that the player gets.
pub(super) fn on_self(env: &Env) -> usize {
    listed_mods(env, "ExtraAura").len()
}

/// Gives the `ExtraAura` modifiers to the totems of the player, as modifiers with a `Totem` name
/// (`CalcPerform.lua:3279-3298`).
pub(in crate::calc) fn apply_extra_auras_to_totems(env: &mut Env) {
    let any = EvalConfig::default();
    if env.db.flag(&["SelfAurasCannotAffectAllies"], &any) {
        return;
    }
    for mut modifier in inner_mods(env, "ExtraAura", |_| true) {
        if NOT_ON_TOTEMS.contains(&modifier.name.as_str()) {
            continue;
        }
        modifier.name = if modifier.name.contains("Condition:") {
            modifier.name.replace("Condition:", "Condition:Totem")
        } else {
            format!("Totem{}", modifier.name)
        };
        env.db.add_mod(modifier);
    }
}
