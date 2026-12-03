//! `Debuff` and `AuraDebuff` skill effects on the enemy (`CalcPerform.lua:2684-2750`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::gems::GlobalEffectMeta;
use super::merge_mods;
use crate::calc::modlib::scale_mod_in_place;
use crate::calc::setup::Env;

const AURA_DEBUFF_EFFECT: [&str; 3] = ["AuraEffect", "BuffEffect", "DebuffEffect"];

/// Debuff modifiers collected from skills, merged by debuff name.
#[derive(Debug, Default)]
pub(super) struct DebuffPass {
    merged: BTreeMap<String, Vec<Mod>>,
    names: BTreeSet<String>,
}

/// Number of stacks of a debuff. Upstream defaults to one stack without a stack variable.
fn stack_count(skill_db: &dyn ModStore, cfg: &EvalConfig, meta: &GlobalEffectMeta) -> f64 {
    let Some(var) = &meta.stack_var else {
        return 1.0;
    };
    let count = skill_db.sum(ModType::Base, &[&format!("Multiplier:{var}")], cfg);
    if let Some(limit) = meta.stack_limit {
        count.min(limit)
    } else if let Some(limit_var) = &meta.stack_limit_var {
        count.min(skill_db.sum(ModType::Base, &[&format!("Multiplier:{limit_var}")], cfg))
    } else {
        count
    }
}

/// Effect multiplier of a debuff skill. Aura debuffs do not apply with `SelfAurasOnlyAffectYou`.
fn effect_scale(skill_db: &dyn ModStore, cfg: &EvalConfig, effect_type: &str) -> f64 {
    let names: &[&str] = if effect_type == "AuraDebuff" {
        if skill_db.flag(&["SelfAurasOnlyAffectYou"], cfg) {
            return 0.0;
        }
        &AURA_DEBUFF_EFFECT
    } else {
        &["DebuffEffect"]
    };
    let inc = skill_db.sum(ModType::Inc, names, cfg);
    (1.0 + inc / 100.0) * skill_db.more(names, cfg)
}

impl DebuffPass {
    /// Adds one modifier of the debuff `name`, scaled by the debuff effect and stack count.
    pub(super) fn add(
        &mut self,
        name: &str,
        mut m: Mod,
        meta: &GlobalEffectMeta,
        skill_db: &dyn ModStore,
        cfg: &EvalConfig,
    ) {
        let stacks = stack_count(skill_db, cfg, meta);
        if stacks <= 0.0 {
            return;
        }
        scale_mod_in_place(
            &mut m,
            effect_scale(skill_db, cfg, &meta.effect_type) * stacks,
        );
        self.names.insert(name.replace(' ', ""));
        let mut mods = vec![m];
        if meta.stack_var.is_some() {
            mods.push(Mod::number(
                &format!("Multiplier:{name}Stack"),
                ModType::Base,
                stacks,
            ));
        }
        merge_mods(&mut self.merged, name.to_owned(), mods);
    }

    /// Adds the debuffs to the enemy and sets the `AffectedBy` conditions on both actors.
    pub(super) fn apply(self, env: &mut Env<'_>) {
        for name in self.names {
            let cond = format!("AffectedBy{name}");
            env.enemy_db.state.set_condition(&cond, true);
            env.db.state.set_condition(&cond, true);
        }
        for m in self.merged.into_values().flatten() {
            env.enemy_db.add_mod(m);
        }
    }
}
