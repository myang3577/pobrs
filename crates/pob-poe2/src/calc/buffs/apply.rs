//! Scaling and application of global buff, aura, debuff, and warcry modifiers from player skills
//! (`CalcPerform.lua:2152-2674`).

use std::collections::BTreeSet;

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

use super::{BuffCollector, merge_mod, scale_one, warcry};
use crate::calc::setup::Env;
use crate::calc::skill::minions::MinionBuff;
use crate::calc::skill::{GlobalMod, SkillSetup, totems};

pub(super) struct BuffSkip {
    buff_not_player: bool,
    aura_cannot_affect_self: bool,
    /// The Remnants of the skill affect allies instead of the player.
    remnants_affect_allies: bool,
}

impl BuffSkip {
    pub(super) fn of(setup: &SkillSetup, skill_db: &ModDB<'_>, cfg: &EvalConfig) -> Self {
        let data = |key: &str| setup.data.get(key).is_some_and(|v| *v != 0.0);
        Self {
            buff_not_player: data("buffNotPlayer"),
            aura_cannot_affect_self: data("auraCannotAffectSelf"),
            remnants_affect_allies: skill_db.flag(&["RemnantsAffectAllies"], cfg),
        }
    }

    /// Whether the player does not get the buff or aura.
    fn skips(&self, gm: &GlobalMod) -> bool {
        gm.scope.not_player
            || (gm.effect_type == "Buff" && gm.from_active_skill && self.buff_not_player)
            || (gm.effect_type == "Aura" && self.aura_cannot_affect_self)
            || (gm.remnant && self.remnants_affect_allies)
    }
}

/// Scales a debuff that affects the enemy. An aura debuff also scales with the aura effect and
/// does not apply when auras only affect the player (`CalcPerform.lua:2422-2470`).
fn apply_enemy_debuff(
    env: &Env,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    gm: GlobalMod,
    collector: &mut BuffCollector,
) {
    let magnitude = (1.0 + skill_db.sum(ModType::Inc, &["Magnitude"], cfg) / 100.0)
        * skill_db.more(&["Magnitude"], cfg);
    let mult = if gm.effect_type == "AuraDebuff" {
        if env.db.flag(&["SelfAurasOnlyAffectYou"], cfg) {
            return;
        }
        let names = ["AuraEffect", "BuffEffect", "DebuffEffect"];
        (1.0 + skill_db.sum(ModType::Inc, &names, cfg) / 100.0)
            * skill_db.more(&names, cfg)
            * magnitude
    } else {
        // `<Name>Magnitude` scales only the debuff of that name (`CalcPerform.lua:2477-2482`).
        let specific = format!("{}Magnitude", gm.effect_name.replace(' ', ""));
        (1.0 + skill_db.sum(ModType::Inc, &["DebuffEffect"], cfg) / 100.0)
            * skill_db.more(&["DebuffEffect"], cfg)
            * magnitude
            * (1.0 + skill_db.sum(ModType::Inc, &[specific.as_str()], cfg) / 100.0)
            * skill_db.more(&[specific.as_str()], cfg)
    };
    let scaled = scale_one(env, gm.modifier, mult.max(0.0));
    let entry = collector.debuffs.entry(gm.effect_name).or_default();
    merge_mod(entry, scaled);
}

pub(super) fn meets_effect_condition(
    env: &Env,
    skill_db: &ModDB<'_>,
    gm: &GlobalMod,
    cfg: &EvalConfig,
) -> bool {
    gm.effect_cond.as_deref().is_none_or(|cond| {
        skill_db.get_condition(cond, cfg)
            || env.enemy_db.state.conditions.get(cond) == Some(&true)
            || env.enemy_db.flag(&[&format!("Condition:{cond}")], cfg)
    })
}

/// The buff that minions get from a global modifier.
pub(super) fn minion_buff(
    env: &Env,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    setup: &SkillSetup,
    gm: &GlobalMod,
) -> Option<MinionBuff> {
    (env.mode.buffs()
        && matches!(gm.effect_type.as_str(), "Buff" | "Aura")
        && meets_effect_condition(env, skill_db, gm, cfg))
    .then(|| MinionBuff::new(env, skill_db, cfg, setup, gm))
    .flatten()
}

pub(super) fn apply_global_mod(
    env: &Env,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    types: &BTreeSet<String>,
    gm: GlobalMod,
    skip: &BuffSkip,
    collector: &mut BuffCollector,
) {
    let applies = match gm.effect_type.as_str() {
        "Buff" | "Aura" | "Guard" | "Warcry" => env.mode.buffs(),
        // Upstream applies marks in every mode (`CalcPerform.lua:2558`).
        "Curse" if types.contains("Mark") => true,
        _ => env.mode.effective(),
    };
    if !applies || !meets_effect_condition(env, skill_db, &gm, cfg) {
        return;
    }
    match gm.effect_type.as_str() {
        "Buff" | "Aura" => {
            // The totem copy does not depend on `auraCannotAffectSelf` (`CalcPerform.lua:2349`).
            if gm.effect_type == "Aura" && !gm.scope.not_player {
                let dest = collector
                    .totem_auras
                    .entry(gm.effect_name.clone())
                    .or_default();
                totems::merge_totem_aura(&env.db, skill_db, cfg, &gm.modifier, dest);
            }
            if skip.skips(&gm) {
                return;
            }
            let mult = buff_multiplier(env, skill_db, cfg, &gm);
            if gm.effect_type == "Aura" && ally_aura_wins(env, collector, &gm.effect_name, mult) {
                return;
            }
            let scaled = scale_one(env, gm.modifier, mult);
            let entry = collector.by_name.entry(gm.effect_name.clone()).or_default();
            merge_mod(entry, scaled);
            collector.affected.insert(gm.effect_name.replace(' ', ""));
            if gm.effect_type == "Aura" && !types.contains("AuraAffectsEnemies") {
                collector.auras.insert(gm.effect_name);
            }
        }
        "Debuff" | "AuraDebuff" => apply_enemy_debuff(env, skill_db, cfg, gm, collector),
        "Guard" => collector.guards.collect(env, skill_db, cfg, gm),
        "Warcry" => warcry::apply(env, skill_db, gm, collector),
        _ => {}
    }
}

/// Whether a party member has the aura with a greater effect than `mult`, so that it applies in
/// place of the aura of the skill (`CalcPerform.lua:2373`).
fn ally_aura_wins(env: &Env, collector: &BuffCollector, name: &str, mult: f64) -> bool {
    !env.db
        .flag(&["AlliesAurasCannotAffectSelf"], &EvalConfig::default())
        && collector
            .party
            .aura_effect(name)
            .is_some_and(|effect| effect / 100.0 > mult)
}

pub(super) fn buff_multiplier(
    env: &Env,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    gm: &GlobalMod,
) -> f64 {
    let magnitude = |db: &ModDB<'_>, cfg: &EvalConfig| {
        (1.0 + db.sum(ModType::Inc, &["Magnitude"], cfg) / 100.0) * db.more(&["Magnitude"], cfg)
    };
    if gm.effect_type == "Aura" {
        let names = [
            "AuraEffect",
            "BuffEffect",
            "BuffEffectOnSelf",
            "AuraEffectOnSelf",
            "AuraBuffEffect",
            "SkillAuraEffectOnSelf",
        ];
        let inc = skill_db.sum(ModType::Inc, &names, cfg);
        let more = skill_db.more(&names, cfg);
        return ((1.0 + inc / 100.0) * more * magnitude(skill_db, cfg)).max(0.0);
    }
    // Only the buff of the active skill reads the modifiers of the skill. The buff of a support
    // reads those of the player, without a skill (`CalcPerform.lua:2205-2212`).
    let none = EvalConfig::default();
    let (store, cfg) = if gm.from_active_skill {
        (skill_db, cfg)
    } else {
        (&env.db, &none)
    };
    let effect_key = format!("{}Effect", gm.effect_name.replace(' ', ""));
    let inc = store.sum(
        ModType::Inc,
        &["BuffEffect", "BuffEffectOnSelf", "BuffEffectOnPlayer"],
        cfg,
    ) + skill_db.sum(ModType::Inc, &[effect_key.as_str()], cfg);
    let more = store.more(&["BuffEffect", "BuffEffectOnSelf"], cfg);
    ((1.0 + inc / 100.0) * more * magnitude(store, cfg)).max(0.0)
}
