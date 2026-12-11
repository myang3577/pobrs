//! Guaranteed Chill and Shock sources of active skills (`CalcPerform.lua:1430-1472`, `:3478`):
//! Summon Skitterbots, Shocked Ground, and chilling skills.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, MultiplierTag};

use super::enemy_ailments::{self, SkillAilments};
use super::gems::GemEffect;
use crate::calc::modlib::modifier;
use crate::calc::setup::Env;

/// `data.nonDamagingAilment` default effects.
const CHILL_DEFAULT: f64 = 10.0;
const SHOCK_DEFAULT: f64 = 15.0;
const SCORCH_DEFAULT: f64 = 10.0;
/// Increased chaos damage taken per Withered stack, and the stack limit.
const WITHER_STACK_EFFECT: f64 = 6.0;
const WITHER_STACK_LIMIT: f64 = 15.0;

/// A chilling skill whose effect depends on the buffs that apply after the skill pass.
pub(super) struct ChillSkill {
    name: String,
    /// The skill's own `EnemyChillEffect` modifiers. The player database supplies the rest.
    mods: Vec<Mod>,
    cfg: EvalConfig,
}

/// Modifiers that skills add to the player and to the enemy.
#[derive(Default)]
pub(super) struct AilmentSources {
    pub(super) player: Vec<Mod>,
    pub(super) enemy: Vec<Mod>,
    /// `guaranteedChillSkills`: their effect is calculated after the buffs.
    pub(super) chill_skills: Vec<ChillSkill>,
    /// `hasGuaranteedBonechill`.
    pub(super) has_guaranteed_bonechill: bool,
    /// Skill-local `<Ailment>Max` base sums of each active skill.
    max_sums: Vec<BTreeMap<String, f64>>,
}

/// Collects the guaranteed non-damaging ailment sources of one active skill.
pub(super) fn collect(
    sources: &mut AilmentSources,
    active: &GemEffect<'_>,
    types: &BTreeSet<String>,
    skill_db: &ModDB<'_>,
    player_db: &ModDB<'_>,
    cfg: &EvalConfig,
) {
    let name = active.skill.name.as_str();
    sources
        .max_sums
        .push(enemy_ailments::skill_max_sums(skill_db, player_db));
    if skill_db.flag(&["Condition:CanWither"], cfg) {
        wither_source(sources, player_db, cfg);
    }
    if matches!(name, "Vaal Lightning Trap" | "Shock Ground") {
        shocked_ground(sources, skill_db, cfg);
    }
    if name == "Summon Skitterbots" {
        skitterbots(sources, name, skill_db, cfg);
        return;
    }
    let guaranteed_flag = active
        .skill
        .stat_sets
        .first()
        .is_some_and(|set| set.base_flags.iter().any(|f| f == "guaranteedChill"));
    let can_chill = !skill_db.flag(&["CannotChill"], cfg);
    if guaranteed_flag
        || types.contains("ChillingArea")
        || (types.contains("NonHitChill") && can_chill)
    {
        let mut mods = Vec::new();
        skill_db.visit_mods("EnemyChillEffect", &mut |m| mods.push(m.clone()));
        sources.chill_skills.push(ChillSkill {
            name: name.to_owned(),
            mods,
            cfg: cfg.clone(),
        });
        sources
            .enemy
            .push(Mod::flag("Condition:Chilled").with_source(name));
        if skill_data_bonechill(skill_db, cfg) {
            sources.has_guaranteed_bonechill = true;
        }
    }
}

/// Withered stack effect of a skill that inflicts Wither (`CalcPerform.lua:2853`).
fn wither_source(sources: &mut AilmentSources, player_db: &ModDB<'_>, cfg: &EvalConfig) {
    let mut inc = player_db.sum(ModType::Inc, &["WitherEffect"], cfg);
    if player_db.flag(&["UnholyMight"], cfg) {
        inc += player_db.sum(ModType::Inc, &["UnholyMightAlsoWitherEffect"], cfg);
    }
    let effect = (WITHER_STACK_EFFECT * (1.0 + inc / 100.0)).floor();
    sources
        .player
        .push(Mod::number("WitherEffectStack", ModType::Max, effect).with_source("Wither"));
}

/// Counts Withered stacks, up to the stack limit.
fn per_wither_stack() -> ModTag {
    ModTag::Multiplier(MultiplierTag {
        limit: Some(WITHER_STACK_LIMIT),
        var: "WitheredStack".to_owned(),
        ..MultiplierTag::default()
    })
}

/// Makes the player take increased chaos damage for each Withered stack
/// (`CalcPerform.lua:866-869`). Call after the buffs are in the player store.
pub(super) fn wither_player(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    if env.db.flag(&["Condition:CanBeWithered"], &cfg) {
        let effect = WITHER_STACK_EFFECT * modifier(&env.db, &cfg, &["WitherEffectOnSelf"]);
        env.db.add_mod(
            Mod::number("ChaosDamageTaken", ModType::Inc, effect)
                .with_source("Withered")
                .with_tag(per_wither_stack()),
        );
    }
}

/// Makes the enemy take increased chaos damage for each Withered stack
/// (`CalcPerform.lua:861-865`).
fn wither_enemy(env: &mut Env<'_>) {
    let cfg = EvalConfig::default();
    let Some(effect) = env.db.max_val(&["WitherEffectStack"], &cfg) else {
        return;
    };
    env.db
        .add_mod(Mod::flag("Condition:CanWither").with_source("Config"));
    env.enemy_db.add_mod(
        Mod::number("ChaosDamageTaken", ModType::Inc, effect)
            .with_source("Withered")
            .with_tag(per_wither_stack()),
    );
}

fn shocked_ground(sources: &mut AilmentSources, db: &ModDB<'_>, cfg: &EvalConfig) {
    let base = db.sum(ModType::Base, &["ShockedGroundEffect"], cfg);
    let effect = base * (1.0 + db.sum(ModType::Inc, &["EnemyShockEffect"], cfg) / 100.0);
    let on_ground = ModTag::ActorCondition {
        actor: Some("enemy".to_owned()),
        var: Some("OnShockedGround".to_owned()),
        neg: false,
    };
    sources.player.push(
        Mod::number("ShockOverride", ModType::Base, effect)
            .with_source("Shocked Ground")
            .with_tag(on_ground),
    );
}

fn skitterbots(sources: &mut AilmentSources, name: &str, db: &ModDB<'_>, cfg: &EvalConfig) {
    let bot_inc = db.sum(ModType::Inc, &["SkitterbotAilmentEffect"], cfg);
    let skill_cfg = EvalConfig {
        source: Some("Skill".to_owned()),
        ..EvalConfig::default()
    };
    let affect_player = db.flag(&["SkitterbotAffectPlayer"], cfg);
    let kinds = [
        ("Shock", "Shocked", SHOCK_DEFAULT, "SkitterbotsCannotShock"),
        ("Chill", "Chilled", CHILL_DEFAULT, "SkitterbotsCannotChill"),
    ];
    for (ailment, condition, default, blocked) in kinds {
        if db.flag(&[blocked], cfg) {
            continue;
        }
        let own = db.sum(
            ModType::Inc,
            &[&format!("Enemy{ailment}Effect")],
            &skill_cfg,
        );
        let effect = default * (1.0 + (own + bot_inc) / 100.0);
        sources.skitterbot(name, ailment, condition, effect, affect_player);
        if ailment == "Chill" && skill_data_bonechill(db, cfg) {
            sources.has_guaranteed_bonechill = true;
            sources
                .player
                .push(Mod::flag("SkitterbotBonechill").with_source(name));
        }
    }
    if db.flag(&["ScorchingSkitterbot"], cfg) {
        let own = db.sum(ModType::Inc, &["EnemyScorchEffect"], &skill_cfg);
        let effect = SCORCH_DEFAULT * (1.0 + (own + bot_inc) / 100.0);
        sources.skitterbot(name, "Scorch", "Scorched", effect, affect_player);
    }
}

fn skill_data_bonechill(db: &ModDB<'_>, cfg: &EvalConfig) -> bool {
    crate::calc::modlib::skill_data_flag(db, cfg, "supportBonechill")
}

impl AilmentSources {
    /// Adds the modifiers of the sources and the skill facts to the environment. Guaranteed
    /// chill is not included: see [`Self::chill_overrides`].
    pub(super) fn commit(&mut self, env: &mut Env<'_>) {
        for m in std::mem::take(&mut self.player) {
            env.db.add_mod(m);
        }
        for m in std::mem::take(&mut self.enemy) {
            env.enemy_db.add_mod(m);
        }
        wither_enemy(env);
        env.skill_ailments = SkillAilments {
            has_guaranteed_bonechill: self.has_guaranteed_bonechill,
            max_sums: std::mem::take(&mut self.max_sums),
        };
    }

    /// Chill override of each guaranteed chill skill, scaled by the effect modifiers of
    /// `player_db` (`CalcPerform.lua:3477-3481`). Call after the buffs are in `player_db`.
    pub(super) fn chill_overrides(&mut self, player_db: &ModDB<'_>) -> Vec<Mod> {
        std::mem::take(&mut self.chill_skills)
            .into_iter()
            .map(|skill| {
                let mut skill_db = ModDB::with_parent(player_db);
                for m in skill.mods {
                    skill_db.add_mod(m);
                }
                let effect = CHILL_DEFAULT * modifier(&skill_db, &skill.cfg, &["EnemyChillEffect"]);
                Mod::number("ChillOverride", ModType::Base, effect).with_source(&skill.name)
            })
            .collect()
    }

    /// A guaranteed source that applies after buffs (`guaranteedChillSkills`).
    fn guaranteed(&mut self, name: &str, ailment: &str, condition: &str, effect: f64) {
        self.player.push(
            Mod::number(&format!("{ailment}Override"), ModType::Base, effect).with_source(name),
        );
        self.enemy
            .push(Mod::flag(&format!("Condition:{condition}")).with_source(name));
    }

    fn skitterbot(
        &mut self,
        name: &str,
        ailment: &str,
        condition: &str,
        effect: f64,
        affect_player: bool,
    ) {
        self.guaranteed(name, ailment, condition, effect);
        if affect_player {
            self.player.push(Mod::flag(ailment).with_source(name));
            self.player.push(
                Mod::number(&format!("Self{ailment}Override"), ModType::Base, effect)
                    .with_source(name),
            );
        }
    }
}
