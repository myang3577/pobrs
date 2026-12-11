//! Persistent Spirit buffs, heralds, auras, and active-skill self-buffs (`CalcPerform.lua`).

mod extra_auras;
mod modifier_scaling;
mod tree_groups;
mod wither;

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillDef};
use pob_data_gen::tree::PassiveTreeData;

use crate::mod_parser::with_gem_types;

pub(super) use extra_auras::{apply_extra_auras, apply_extra_auras_to_totems};
pub(in crate::calc) use modifier_scaling::{merge_mod, scale_in, scale_one};

use self::tree_groups::tree_granted_groups;
use super::config;
use super::offence;
use super::setup::Env;
use super::skill::minions::{MinionBuff, minion_kind};
use super::skill::presence;
use super::skill::{self, GlobalMod, MainSkill, totems};

/// Buffs collected across enabled skill groups, keyed by buff name.
#[derive(Default)]
struct BuffCollector {
    by_name: BTreeMap<String, Vec<Mod>>,
    heralds: BTreeSet<String>,
    auras: BTreeSet<String>,
    affected: BTreeSet<String>,
    curses: BTreeMap<String, Vec<Mod>>,
    marks: BTreeMap<String, Vec<Mod>>,
    debuffs: BTreeMap<String, Vec<Mod>>,
    minions: presence::SummonedMinions,
    exposure_effect: BTreeMap<(String, String), f64>,
    totem_auras: BTreeMap<String, Vec<Mod>>,
    /// Buffs of minions.
    minion_buffs: Vec<MinionBuff>,
    /// Highest effect of one Withered stack. 0 when no skill inflicts Withered.
    wither_effect: f64,
}

/// Applies `Buff` and `Aura` `GlobalEffect` modifiers from enabled skill groups to `env.db`.
pub(super) fn apply_buffs(
    env: &mut Env,
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) {
    let mut collector = BuffCollector::default();
    visit_skills(env, doc, tree, data, &mut |skill_env, main| {
        let envs = BuffEnvs {
            apply: env,
            skill: skill_env,
        };
        collect_skill(envs, main, data, constants, &mut collector);
    });
    let main_is_totem = offence::main_skill_is_totem(env, doc, data, constants);
    if main_is_totem
        && !env.db.flag(
            &[
                "SelfAurasCannotAffectAllies",
                "SelfAuraSkillsCannotAffectAllies",
            ],
            &EvalConfig::default(),
        )
    {
        for mods in collector.totem_auras.values() {
            env.db.add_list(mods);
        }
    }
    commit_buffs(env, collector);
}

/// Visits the active skills of the enabled groups, each with the environment of its weapon set.
pub(super) fn visit_skills(
    env: &Env,
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    visit: &mut dyn FnMut(&Env, &MainSkill<'_>),
) {
    let (granted, replaced) = tree_granted_groups(env, doc, tree, data);
    // The regenerated gem of a granted group replaces the gem values stored in the group.
    let stored = skill::enabled_groups(doc).filter(|group| {
        group
            .source
            .as_ref()
            .is_none_or(|source| !replaced.contains(source))
    });
    for group in stored.chain(&granted) {
        let env = env.of_group(doc, group);
        for main in skill::group_active_skills(group, data) {
            visit(env, &main);
        }
    }
}

pub(super) fn build_group_skill(
    env: &Env,
    main: &MainSkill<'_>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> (skill::SkillSetup, f64) {
    build_skill(env, main, data, constants, false)
}

/// The environment that a buff applies to, and the one of the weapon set of the skill.
#[derive(Clone, Copy)]
struct BuffEnvs<'a> {
    apply: &'a Env<'a>,
    skill: &'a Env<'a>,
}

/// Level bonus of a skill. A skill that a support gem grants inherits the level of the skill that
/// the gem supports.
fn level_bonus(
    env: &Env,
    main: &MainSkill<'_>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> f64 {
    if main.granted_by_support {
        let (Some(supported), Some(gem)) = (skill::supported_skill(main, data), main.gem) else {
            return 0.0;
        };
        let (setup, bonus) = build_skill(env, &supported, data, constants, false);
        let bonus = bonus + setup.support_level_bonus;
        let level = skill::gem_level(supported.skill, supported.gem, bonus);
        return f64::from(level) - f64::from(skill::instance_level(gem));
    }
    let mut types: BTreeSet<String> = main.skill.skill_types.iter().cloned().collect();
    let _ = skill::link_supports(main.group_gems, data, main.skill, &mut types);
    let cfg = with_gem_types(
        skill_cfg(main.skill, &types),
        main.gem.and_then(|gem| skill::gem_def(data, gem)),
    );
    env.db.sum(ModType::Base, &["GemLevel"], &cfg)
}

fn build_skill(
    env: &Env,
    main: &MainSkill<'_>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    collect_globals: bool,
) -> (skill::SkillSetup, f64) {
    let bonus = level_bonus(env, main, data, constants);
    let mut setup = skill::build_skill(
        main.skill,
        main.gem,
        main.group_gems,
        data,
        constants,
        bonus,
        skill::BuildOptions {
            collect_globals,
            include_alt_quality: env.gemling_quality(),
            minion: None,
            granted_by_support: main.granted_by_support,
        },
    );
    setup.apply_scalars(&env.db);
    // Player `SkillData` entries override the skill's own data (`CalcActiveSkill.lua`).
    let cfg = skill_cfg(main.skill, &setup.types);
    let mut skill_db = ModDB::with_parent(&env.db);
    skill_db.add_list(&setup.mods);
    setup.apply_skill_data(&skill_db, &cfg);
    (setup, bonus)
}

struct BuffSkip {
    buff_not_player: bool,
    aura_cannot_affect_self: bool,
    /// The Remnants of the skill affect allies instead of the player.
    remnants_affect_allies: bool,
}

impl BuffSkip {
    /// Whether the player does not get the buff or aura.
    fn skips(&self, gm: &GlobalMod) -> bool {
        gm.scope.not_player
            || (gm.effect_type == "Buff" && gm.from_active_skill && self.buff_not_player)
            || (gm.effect_type == "Aura" && self.aura_cannot_affect_self)
            || (gm.remnant && self.remnants_affect_allies)
    }
}

fn collect_skill(
    envs: BuffEnvs<'_>,
    main: &MainSkill<'_>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    collector: &mut BuffCollector,
) {
    let (mut setup, _) = build_skill(envs.skill, main, data, constants, true);
    let effect = main.skill;
    if offence::weapon_disabled(effect, &setup, envs.skill) {
        return;
    }
    let env = envs.apply;
    let cfg = skill_cfg(effect, &setup.types);
    let mut skill_db = ModDB::with_parent(&envs.skill.db);
    skill_db.add_list(&setup.mods);
    let minion = minion_kind(env, effect, main.gem.map(|gem| &gem.minion), data);
    collector.minions.add(&effect.id, &setup.types);
    if let Some(limit) = minion.and_then(|minion| minion.def.limit.as_deref()) {
        presence::collect_minion_limits(
            &env.db,
            limit,
            &skill_db,
            &cfg,
            collector.minions.limits(),
        );
    }
    config::record_config_exposure_effect(
        &setup.mods,
        &skill_db,
        &cfg,
        &mut collector.exposure_effect,
    );
    if let Some(wither) =
        wither::effect(env, minion.map(|minion| minion.id), &setup, &skill_db, &cfg)
    {
        collector.wither_effect = collector.wither_effect.max(wither);
    }
    if setup.global_mods.is_empty() {
        return;
    }
    if env.mode.buffs() && setup.types.contains("Herald") {
        collector.heralds.insert(effect.name.clone());
    }
    let skip = BuffSkip {
        buff_not_player: setup.data.get("buffNotPlayer").is_some_and(|v| *v != 0.0),
        aura_cannot_affect_self: setup
            .data
            .get("auraCannotAffectSelf")
            .is_some_and(|v| *v != 0.0),
        remnants_affect_allies: skill_db.flag(&["RemnantsAffectAllies"], &cfg),
    };
    for gm in std::mem::take(&mut setup.global_mods) {
        config::record_exposure_effect(&setup.mods, &gm.modifier, &mut collector.exposure_effect);
        collector
            .minion_buffs
            .extend(minion_buff(env, &skill_db, &cfg, &setup, &gm));
        apply_global_mod(env, &skill_db, &cfg, &setup.types, gm, &skip, collector);
    }
}

fn apply_curse_global(
    env: &Env,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    types: &BTreeSet<String>,
    gm: GlobalMod,
    collector: &mut BuffCollector,
) {
    let is_mark = types.contains("Mark");
    let is_aura = types.contains("Aura");
    if is_aura && env.db.flag(&["SelfAurasOnlyAffectYou"], cfg) {
        return;
    }
    let mult = config::curses::curse_multiplier(env, skill_db, cfg, is_mark, is_aura);
    let scaled = config::curses::scale_curse_mod(env, gm.modifier, mult);
    let map = if is_mark {
        &mut collector.marks
    } else {
        &mut collector.curses
    };
    merge_mod(map.entry(gm.effect_name).or_default(), scaled);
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

fn meets_effect_condition(env: &Env, gm: &GlobalMod, cfg: &EvalConfig) -> bool {
    gm.effect_cond.as_deref().is_none_or(|cond| {
        config::has_condition(env, cond, cfg)
            || env.enemy_db.state.conditions.get(cond) == Some(&true)
            || env.enemy_db.flag(&[&format!("Condition:{cond}")], cfg)
    })
}

/// The buff that minions get from a global modifier.
fn minion_buff(
    env: &Env,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    setup: &skill::SkillSetup,
    gm: &GlobalMod,
) -> Option<MinionBuff> {
    (env.mode.buffs()
        && matches!(gm.effect_type.as_str(), "Buff" | "Aura")
        && meets_effect_condition(env, gm, cfg))
    .then(|| MinionBuff::new(env, skill_db, cfg, setup, gm))
    .flatten()
}

fn apply_global_mod(
    env: &Env,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    types: &BTreeSet<String>,
    gm: GlobalMod,
    skip: &BuffSkip,
    collector: &mut BuffCollector,
) {
    let applies = match gm.effect_type.as_str() {
        "Buff" | "Aura" => env.mode.buffs(),
        // Upstream applies marks in every mode (`CalcPerform.lua:2558`).
        "Curse" if types.contains("Mark") => true,
        _ => env.mode.effective(),
    };
    if !applies || !meets_effect_condition(env, &gm, cfg) {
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
            let mult = buff_multiplier(skill_db, cfg, &gm);
            let scaled = scale_one(env, gm.modifier, mult);
            let entry = collector.by_name.entry(gm.effect_name.clone()).or_default();
            merge_mod(entry, scaled);
            collector.affected.insert(gm.effect_name.replace(' ', ""));
            if gm.effect_type == "Aura" && !types.contains("AuraAffectsEnemies") {
                collector.auras.insert(gm.effect_name);
            }
        }
        "Curse" => apply_curse_global(env, skill_db, cfg, types, gm, collector),
        "Debuff" | "AuraDebuff" => apply_enemy_debuff(env, skill_db, cfg, gm, collector),
        _ => {}
    }
}

pub(super) fn skill_cfg(skill: &SkillDef, types: &BTreeSet<String>) -> EvalConfig {
    EvalConfig {
        keyword_flags: skill::keyword_flags_for_types(types),
        skill_name: Some(skill.name.clone()),
        skill_id: Some(skill.id.clone()),
        skill_types: types.iter().map(|t| skill::skill_type_id(t)).collect(),
        ..EvalConfig::default()
    }
}

fn buff_multiplier(skill_db: &ModDB<'_>, cfg: &EvalConfig, gm: &GlobalMod) -> f64 {
    let effect_key = format!("{}Effect", gm.effect_name.replace(' ', ""));
    let (inc, more) = if gm.effect_type == "Aura" {
        let names = [
            "AuraEffect",
            "BuffEffect",
            "BuffEffectOnSelf",
            "AuraEffectOnSelf",
            "AuraBuffEffect",
            "SkillAuraEffectOnSelf",
        ];
        (
            skill_db.sum(ModType::Inc, &names, cfg),
            skill_db.more(&names, cfg),
        )
    } else {
        let inc_names = [
            "BuffEffect",
            "BuffEffectOnSelf",
            "BuffEffectOnPlayer",
            effect_key.as_str(),
        ];
        let more_names = ["BuffEffect", "BuffEffectOnSelf"];
        (
            skill_db.sum(ModType::Inc, &inc_names, cfg),
            skill_db.more(&more_names, cfg),
        )
    };
    let mag = (1.0 + skill_db.sum(ModType::Inc, &["Magnitude"], cfg) / 100.0)
        * skill_db.more(&["Magnitude"], cfg);
    ((1.0 + inc / 100.0) * more * mag).max(0.0)
}

fn commit_buffs(env: &mut Env, collector: BuffCollector) {
    env.skill_exposure_effect = collector.exposure_effect;
    env.minion_buffs = collector.minion_buffs;
    collector.minions.apply(env);
    wither::commit(env, collector.wither_effect);
    for mods in collector.by_name.into_values() {
        env.db.add_list(&mods);
    }
    for name in collector.affected {
        env.db
            .state
            .set_condition(&format!("AffectedBy{name}"), true);
    }
    if !collector.heralds.is_empty() {
        #[expect(clippy::cast_precision_loss, reason = "Herald count is tiny.")]
        let count = collector.heralds.len() as f64;
        env.db.state.set_condition("AffectedByHerald", true);
        env.db.state.set_multiplier("Herald", count);
    }
    if !collector.auras.is_empty() {
        #[expect(clippy::cast_precision_loss, reason = "Aura count is tiny.")]
        let count = collector.auras.len() as f64;
        env.db.state.set_condition("AffectedByAura", true);
        env.db.state.set_multiplier("AuraAffectingSelf", count);
    }
    for mods in collector.debuffs.into_values() {
        env.enemy_db.add_list(&mods);
    }
    let cfg = EvalConfig::default();
    let hexproof =
        env.enemy_db.flag(&["Hexproof"], &cfg) && !env.db.flag(&["CursesIgnoreHexproof"], &cfg);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Curse limit is small."
    )]
    let curse_limit = if hexproof {
        0
    } else if env.db.flag(&["CurseLimitIsMaximumPowerCharges"], &cfg) {
        env.db.combine(&["PowerChargesMax"], &cfg).max(0.0) as usize
    } else {
        env.db
            .sum(ModType::Base, &["EnemyCurseLimit"], &cfg)
            .max(0.0) as usize
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Mark limit is small."
    )]
    let mark_limit = env
        .db
        .sum(ModType::Base, &["EnemyMarkLimit"], &cfg)
        .max(0.0) as usize;
    let applied_curses: Vec<_> = collector.curses.into_values().take(curse_limit).collect();
    let applied_marks: Vec<_> = collector.marks.into_values().take(mark_limit).collect();
    #[expect(clippy::cast_precision_loss, reason = "Curse count is small.")]
    let curse_count = applied_curses.len() as f64;
    env.db.state.set_multiplier("CurseOnEnemy", curse_count);
    if !applied_curses.is_empty() || !applied_marks.is_empty() {
        env.enemy_db.state.set_condition("Cursed", true);
        if !applied_marks.is_empty() {
            env.enemy_db.state.set_condition("Marked", true);
        }
        for mut mods in applied_curses.into_iter().chain(applied_marks) {
            presence::resolve_player_multipliers(env, &mut mods);
            env.enemy_db.add_list(&mods);
        }
    }
}
