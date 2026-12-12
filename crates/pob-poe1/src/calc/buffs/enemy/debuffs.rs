//! `Debuff` and `AuraDebuff` skill effects on the enemy (`CalcPerform.lua:2684-2750`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModTag, ModType};

use super::super::gems::{GemEffect, GlobalEffectMeta};
use super::super::merge_mods;
use super::modifiers::resolve_player_tags;
use crate::calc::buffs::party::AllyBuff;
use crate::calc::modlib::{scale_mod_with, skill_data_num};
use crate::calc::setup::Env;

const ENEMY_AURA_EFFECT: [&str; 2] = ["AuraEffect", "BuffEffect"];
const AURA_DEBUFF_EFFECT: [&str; 3] = ["AuraEffect", "BuffEffect", "DebuffEffect"];

/// Debuff modifiers collected from skills, merged by debuff name.
#[derive(Debug, Default)]
pub(in crate::calc::buffs) struct DebuffPass {
    merged: BTreeMap<String, Vec<Mod>>,
    names: BTreeSet<String>,
    combustion: Option<f64>,
    /// `AurasAffectEnemies` of the player (`CalcPerform.lua:2601`).
    auras_affect_enemies: bool,
    /// Effect in percent of the aura debuffs of the party members, by name. Vaal aura debuffs do
    /// not count.
    party_effects: BTreeMap<String, f64>,
}

/// Number of stacks of a debuff, and whether a stack source (`effectStackVar` or `SkillData`
/// `stackCount`) exists. Without a stack source, upstream applies one stack.
pub(in crate::calc::buffs) fn stack_count(
    skill_db: &dyn ModStore,
    cfg: &EvalConfig,
    meta: &GlobalEffectMeta,
) -> (f64, bool) {
    let Some(var) = &meta.stack_var else {
        let data = skill_data_num(skill_db, cfg, "stackCount");
        return (data.unwrap_or(1.0), data.is_some());
    };
    let count = skill_db.sum(ModType::Base, &[&format!("Multiplier:{var}")], cfg);
    let count = if let Some(limit) = meta.stack_limit {
        count.min(limit)
    } else if let Some(limit_var) = &meta.stack_limit_var {
        count.min(skill_db.sum(ModType::Base, &[&format!("Multiplier:{limit_var}")], cfg))
    } else {
        count
    };
    (count, true)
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
    pub(in crate::calc::buffs) fn new(auras_affect_enemies: bool, party: &[AllyBuff]) -> Self {
        Self {
            auras_affect_enemies,
            party_effects: party.iter().map(|d| (d.name.clone(), d.effect)).collect(),
            ..Self::default()
        }
    }

    /// Whether a debuff `name` affects the enemy (`AffectedBy<name>` of `enemyDB`).
    pub(in crate::calc::buffs) fn affects(&self, name: &str) -> bool {
        self.names.contains(&name.replace(' ', ""))
    }

    /// Adds one modifier of the debuff `name`, scaled by the debuff effect and stack count.
    pub(in crate::calc::buffs) fn add(
        &mut self,
        name: &str,
        mut m: Mod,
        meta: &GlobalEffectMeta,
        (player_db, skill_db): (&dyn ModStore, &dyn ModStore),
        cfg: &EvalConfig,
    ) {
        let (stacks, has_stack_source) = stack_count(skill_db, cfg, meta);
        if stacks <= 0.0 {
            return;
        }
        let mut scale = effect_scale(skill_db, cfg, &meta.effect_type);
        // The stronger aura debuff of a party member applies in place of the debuff of the player,
        // which then has no effect (`CalcPerform.lua:2734`).
        if meta.effect_type == "AuraDebuff"
            && self
                .party_effects
                .get(name)
                .is_some_and(|effect| effect / 100.0 > scale)
        {
            scale = 0.0;
        }
        let scale = scale * stacks;
        scale_mod_with(&mut m, scale, player_db.state());
        self.names.insert(name.replace(' ', ""));
        let mut mods = vec![m];
        if has_stack_source {
            mods.push(Mod::number(
                &format!("Multiplier:{name}Stack"),
                ModType::Base,
                stacks,
            ));
        }
        merge_mods(&mut self.merged, name.to_owned(), mods);
    }

    /// Adds a copy of a player aura modifier for the enemy when `AurasAffectEnemies` is set
    /// (`CalcPerform.lua:2576-2614`). The enemy gets the aura effect, not the effect on self.
    /// `unscalable` modifiers are not scaled (`ModStore.lua:56-65`).
    pub(in crate::calc::buffs) fn add_aura_copy(
        &mut self,
        name: &str,
        m: &Mod,
        unscalable: bool,
        player_db: &dyn ModStore,
        skill_db: &dyn ModStore,
        cfg: &EvalConfig,
    ) {
        let default_cfg = EvalConfig::default();
        let blocked = [
            "SelfAurasCannotAffectAllies",
            "SelfAurasOnlyAffectYou",
            "SelfAuraSkillsCannotAffectAllies",
        ]
        .iter()
        .any(|flag| player_db.flag(&[flag], &default_cfg));
        if !self.auras_affect_enemies
            || blocked
            || skill_db.flag(&["SelfAurasAffectYouAndLinkedTarget"], cfg)
        {
            return;
        }
        let mut m = m.clone();
        if !unscalable {
            let inc = skill_db.sum(ModType::Inc, &ENEMY_AURA_EFFECT, cfg);
            let scale = (1.0 + inc / 100.0) * skill_db.more(&ENEMY_AURA_EFFECT, cfg);
            scale_mod_with(&mut m, scale, player_db.state());
        }
        merge_mods(&mut self.merged, name.to_owned(), vec![m]);
    }

    /// Keeps the first eligible Combustion debuff in active skill order.
    pub(in crate::calc::buffs) fn collect_combustion(
        &mut self,
        types: &BTreeSet<String>,
        supports: &[GemEffect<'_>],
        db: &dyn ModStore,
        cfg: &EvalConfig,
    ) {
        if self.combustion.is_none()
            && (types.contains("Attack") || types.contains("Damage"))
            && supports.iter().any(|s| s.skill.id == "SupportCombustion")
            && !db.flag(&["CannotIgnite"], cfg)
        {
            self.combustion = Some(db.sum(ModType::Base, &["CombustionFireResist"], cfg));
        }
    }

    /// Adds the debuffs to the enemy and sets the `AffectedBy` conditions on both actors.
    pub(in crate::calc::buffs) fn apply(self, env: &mut Env<'_>) {
        if let Some(resistance) = self.combustion {
            env.enemy_db.add_mod(
                Mod::number("FireResist", ModType::Base, resistance)
                    .with_source("Combustion")
                    .with_tag(ModTag::condition("Ignited")),
            );
        }
        for name in self.names {
            let cond = format!("AffectedBy{name}");
            env.enemy_db.state.set_condition(&cond, true);
            env.db.state.set_condition(&cond, true);
        }
        env.effect_names.debuffs = self
            .merged
            .iter()
            .map(|(name, mods)| (name.clone(), pob_core::calc_mode::stack_total(name, mods)))
            .collect();
        for m in self.merged.into_values().flatten() {
            if let Some(m) = resolve_player_tags(m, &env.db) {
                env.enemy_db.add_mod(m);
            }
        }
    }
}
