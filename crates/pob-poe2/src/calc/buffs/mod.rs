//! Persistent Spirit buffs, heralds, auras, and active-skill self-buffs (`CalcPerform.lua`).

mod apply;
mod curses;
pub(super) mod effect_lists;
mod export;
mod extra_auras;
mod guards;
mod minion_casts;
mod modifier_scaling;
mod party;
mod purple_flames;
mod self_curses;
mod stacks;
mod warcry;
mod wither;

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use export::ExportedSkill;
pub(in crate::calc) use export::{SkillExports, finish as finish_party_exports};
pub(super) use extra_auras::{apply_extra_auras, apply_extra_auras_to_totems};
pub(in crate::calc) use modifier_scaling::{merge_mod, scale_in, scale_one};
pub(super) use party::{add_enemy_mods as add_party_enemy_mods, apply_party_extra_auras};
pub(in crate::calc) use purple_flames::chaos_gain_per_flame;
pub(super) use self_curses::apply_self_curses;
pub(super) use wither::apply_debuff as apply_withered;

use self::apply::{BuffSkip, apply_global_mod, meets_effect_condition, minion_buff};
use self::curses::{Curse, CurseSource};
use super::config;
use super::offense;
use super::setup::Env;
use super::skill::minions::{MinionBuff, MinionCastBuffs, minion_kind};
use super::skill::presence;
use super::skill::{self, MainSkill};

/// Position of an active skill within the active skill set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SkillPos {
    pub(super) group: usize,
    pub(super) skill: usize,
}

/// Buffs collected across enabled skill groups, keyed by buff name.
#[derive(Default)]
struct BuffCollector {
    by_name: BTreeMap<String, Vec<Mod>>,
    guards: guards::Guards,
    can_parry: bool,
    /// Share of hits that the companions of the first minion skill with Loyalty take
    /// (`skillData.loyaltyRedirect`, `CalcPerform.lua:1503-1505`).
    loyalty_redirect: Option<f64>,
    doom: curses::Doom,
    /// Names of the Herald skills, also of disabled ones (`CalcPerform.lua:2045-2058`).
    heralds: BTreeSet<String>,
    /// Names of the aura skills that can affect the player, also of disabled ones.
    self_auras: BTreeSet<String>,
    /// Auras whose buffs affect the player.
    auras: BTreeSet<String>,
    affected: BTreeSet<String>,
    curses: Vec<Curse>,
    /// Curses of the minions, which take the slots after those of the player.
    minion_curses: Vec<Curse>,
    /// The debuffs of the minions on the enemy, without spaces (`AffectedBy<name>`).
    enemy_affected: BTreeSet<String>,
    debuffs: BTreeMap<String, Vec<Mod>>,
    minions: presence::SummonedMinions,
    exposure_effect: BTreeMap<(String, String), f64>,
    totem_auras: BTreeMap<String, Vec<Mod>>,
    /// Buffs of minions from player skills.
    minion_buffs: Vec<MinionBuff>,
    /// Buffs and auras of minion skills on the main minion (`minionBuffs`).
    minion_cast_buffs: MinionCastBuffs,
    /// Buffs and auras already affecting the main minion (`AffectedBy<name>`).
    minion_affected: BTreeSet<String>,
    wither: wither::Effects,
    /// Buffs of the party members.
    party: party::PartyEffects,
    /// The buffs that the skills export, with "Export Support" on.
    exports: Option<SkillExports>,
}

/// Applies `Buff` and `Aura` `GlobalEffect` modifiers from enabled skill groups to `env.db`.
pub(super) fn apply_buffs(
    env: &mut Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) {
    let mut collector = BuffCollector {
        party: party::party_effects(&doc.party),
        exports: doc.export_party().then(SkillExports::default),
        ..BuffCollector::default()
    };
    {
        let main_minion = minion_casts::main_minion(env, doc, data, constants);
        visit_indexed_skills(env, doc, data, &mut |pos, skill_env, group, main| {
            let envs = BuffEnvs {
                apply: env,
                skill: skill_env,
            };
            collect_skill(
                envs,
                (group, main, pos),
                main_minion.as_ref(),
                data,
                constants,
                &mut collector,
            );
        });
    }
    let main_is_totem = offense::main_skill_is_totem(env, doc, data, constants);
    let mut totems = Vec::new();
    if main_is_totem
        && !env.db.flag(
            &[
                "SelfAurasCannotAffectAllies",
                "SelfAuraSkillsCannotAffectAllies",
            ],
            &EvalConfig::default(),
        )
    {
        for (name, mods) in &collector.totem_auras {
            env.db.add_list(mods);
            totems.push((format!("Totem {name}"), mods.clone()));
        }
    }
    std::mem::take(&mut collector.guards).apply(&mut collector);
    collector.apply_party(env);
    env.party_minion_buffs = party::minion_buffs(env, &collector.party);
    let buffs = collector
        .by_name
        .iter()
        .map(|(name, mods)| (name.clone(), mods.clone()));
    env.effects.buffs = buffs.chain(totems).collect();
    env.effects.debuffs.clone_from(&collector.debuffs);
    commit_buffs(env, collector);
}

/// Visits the active skills of the main group and the enabled groups, each with its weapon set.
pub(super) fn visit_skills(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    visit: &mut dyn FnMut(&Env, &SkillGroup, &MainSkill<'_>),
) {
    visit_indexed_skills(env, doc, data, &mut |_, skill_env, group, main| {
        visit(skill_env, group, main);
    });
}

fn visit_indexed_skills(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    visit: &mut dyn FnMut(SkillPos, &Env, &SkillGroup, &MainSkill<'_>),
) {
    let selected = skill::main_group_index(doc);
    for (group_index, (group, _)) in skill::groups_with_activity(doc, env.weapon_set).enumerate() {
        if !group.enabled && selected != Some(group_index) {
            continue;
        }
        let env = env.of_group(doc, group);
        for (skill_index, mut main) in skill::group_active_skills(group, data).enumerate() {
            main.use_default_curse_stats = skill::is_default_item_curse(doc, group, &main, data);
            let pos = SkillPos {
                group: group_index,
                skill: skill_index,
            };
            visit(pos, env, group, &main);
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
        return skill::inherited_level_offset(bonus, supported.gem, gem);
    }
    let mut types: BTreeSet<String> = main.skill.skill_types.iter().cloned().collect();
    let _ = skill::link_supports(main.group_gems, data, main.skill, &mut types);
    let gem = main.gem.and_then(|gem| skill::gem_def(data, gem));
    let Some(cfg) = skill::effect_level_cfg(
        main.skill,
        gem,
        skill_cfg(main.skill, &types),
        main.from_item,
    ) else {
        return 0.0;
    };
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
            use_default_curse_stats: main.use_default_curse_stats,
            level_db: &env.db,
        },
    );
    setup.apply_scalars(&env.db);
    // Player `SkillData` entries override the skill's own data (`CalcActiveSkill.lua`).
    let cfg = skill_cfg(main.skill, &setup.types);
    let mut skill_db = ModDB::with_parent(&env.db);
    setup.mods.extend(skill::extra_skill_mods(&skill_db, &cfg));
    skill_db.add_list(&setup.mods);
    setup.apply_skill_data(&skill_db, &cfg);
    (setup, bonus)
}

fn collect_skill(
    envs: BuffEnvs<'_>,
    (group, main, pos): (&SkillGroup, &MainSkill<'_>, SkillPos),
    main_minion: Option<&minion_casts::MainMinion<'_>>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    collector: &mut BuffCollector,
) {
    let (mut setup, bonus) = build_skill(envs.skill, main, data, constants, true);
    let effect = main.skill;

    let env = envs.apply;
    if env.mode.buffs() {
        count_herald_or_aura(effect, &setup, collector);
    }
    if offense::skill_disable_reason(effect, &setup, envs.skill).is_some() {
        return;
    }
    let mut cfg = skill_cfg(effect, &setup.types);
    cfg.base_flags.clone_from(&setup.skill_flags);
    let mut skill_db = envs.skill.with_enemy();
    skill_db.add_list(&setup.mods);
    collector.doom.add(&setup, &mut skill_db);
    let minion = minion_kind(env, effect, main.gem.map(|gem| &gem.minion), data);
    collector.minions.add(&effect.id, &setup.types);
    if minion.is_some() && collector.loyalty_redirect.is_none() {
        collector.loyalty_redirect = setup.data.get("loyaltyRedirect").copied();
    }
    collector.can_parry |= skill_db.flag(&["CanParry"], &EvalConfig::default());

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
    collector
        .wither
        .record(env, minion.map(|minion| minion.id), &setup, &skill_db, &cfg);
    let flames = purple_flames::buff(effect, &setup.types, &skill_db, &cfg);
    let level = skill::gem_level(effect, main.gem, bonus + setup.support_level_bonus);
    let level_def = skill::level_def(effect, level);
    if let Some(exports) = &mut collector.exports {
        let skill = ExportedSkill {
            skill_db: &skill_db,
            cfg: &cfg,
            setup: &setup,
            level_def,
        };
        exports.add_skill(env, &skill, &setup.global_mods, flames.as_ref());
    }
    setup.global_mods.extend(flames);
    if !setup.global_mods.is_empty() {
        apply_skill_globals(
            env,
            group,
            &effect.id,
            (&skill_db, &cfg, &mut setup, level_def),
            data,
            collector,
        );
    }
    if let Some(kind) = &minion {
        let summon = minion_casts::Summon {
            main,
            setup: &setup,
            level,
            pos,
        };
        minion_casts::collect(
            env,
            &summon,
            kind,
            main_minion,
            (data, constants),
            collector,
        );
    }
}

fn apply_skill_globals(
    env: &Env,
    group: &SkillGroup,
    skill_id: &str,
    (skill_db, cfg, setup, level_def): (
        &ModDB<'_>,
        &EvalConfig,
        &mut skill::SkillSetup,
        Option<&pob_data_gen::game_data::SkillLevelDef>,
    ),
    data: &GameDataBundle,
    collector: &mut BuffCollector,
) {
    let skip = BuffSkip::of(setup, skill_db, cfg);
    let source = CurseSource {
        skill_id,
        env,
        group,
        skill_db,
        cfg,
        types: &setup.types,
        data,
    };
    collector.curses.extend(source.curses(&setup.global_mods));
    let mut global_mods = std::mem::take(&mut setup.global_mods);
    let extra = extra_auras::of_skill(env, skill_db, cfg, &global_mods);
    global_mods.extend(extra);
    let warcry = warcry::WarcrySkill {
        db: skill_db,
        cfg,
        setup,
        level_def,
    };
    for mut gm in global_mods {
        if gm.effect_type == "Warcry" {
            gm = warcry::scaled(env, &warcry, gm);
        }
        config::record_exposure_effect(&setup.mods, &gm.modifier, &mut collector.exposure_effect);
        if let Some(mb) = minion_buff(env, skill_db, cfg, setup, &gm) {
            collector
                .minion_affected
                .insert(gm.effect_name.replace(' ', ""));
            collector.minion_buffs.push(mb);
        }
        apply_global_mod(env, skill_db, cfg, &setup.types, gm, &skip, collector);
    }
}

/// Counts a Herald skill, or an aura skill that can affect the player. Upstream counts every
/// skill of the build, also a disabled one (`CalcPerform.lua:2045-2058`).
fn count_herald_or_aura(effect: &SkillDef, setup: &skill::SkillSetup, c: &mut BuffCollector) {
    let has = |name: &str| setup.types.contains(name);
    let cannot_affect_self = setup
        .data
        .get("auraCannotAffectSelf")
        .is_some_and(|v| *v != 0.0);
    if has("Herald") {
        c.heralds.insert(effect.name.clone());
    } else if has("Aura") && !has("AuraAffectsEnemies") && !cannot_affect_self {
        c.self_auras.insert(effect.name.clone());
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

fn commit_buffs(env: &mut Env, collector: BuffCollector) {
    collector.doom.apply(env);
    if collector.can_parry {
        env.db.add_mod(Mod::flag("CanParry"));
    }
    env.skill_exposure_effect = collector.exposure_effect;
    env.loyalty_redirect = collector.loyalty_redirect;
    env.minion_buffs = collector.minion_buffs;
    env.minion_cast_buffs = collector.minion_cast_buffs;
    env.party_exports = collector.exports;
    collector.minions.apply(env);
    collector.wither.apply(env);
    let buffs = collector.by_name.len() + extra_auras::on_self(env);
    let buffs = f64::from(u32::try_from(buffs).unwrap_or(u32::MAX));
    env.db.state.set_multiplier("BuffOnSelf", buffs);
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
        env.db.state.set_condition("AffectedByAura", true);
    }
    if !collector.self_auras.is_empty() {
        #[expect(clippy::cast_precision_loss, reason = "Aura count is tiny.")]
        let count = collector.self_auras.len() as f64;
        env.db.state.set_multiplier("AuraAffectingSelf", count);
    }
    for mods in collector.debuffs.into_values() {
        env.enemy_db.add_list(&mods);
    }
    for name in collector.enemy_affected {
        env.enemy_db
            .state
            .set_condition(&format!("AffectedBy{name}"), true);
    }
    let mut curses = collector.curses;
    curses.extend(collector.minion_curses);
    curses::commit(env, curses);
}
