//! Persistent Spirit buffs, heralds, auras, and active-skill self-buffs (`CalcPerform.lua`).

mod curses;
pub(super) mod effect_lists;
mod export;
mod extra_auras;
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

use crate::mod_parser::with_gem_types;

use export::ExportedSkill;
pub(in crate::calc) use export::{SkillExports, finish as finish_party_exports};
pub(super) use extra_auras::{apply_extra_auras, apply_extra_auras_to_totems};
pub(in crate::calc) use modifier_scaling::{merge_mod, scale_in, scale_one};
pub(super) use party::{add_enemy_mods as add_party_enemy_mods, apply_party_extra_auras};
pub(in crate::calc) use purple_flames::chaos_gain_per_flame;
pub(super) use self_curses::apply_self_curses;

use self::curses::{Curse, CurseSource};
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
    /// Buffs of minions.
    minion_buffs: Vec<MinionBuff>,
    /// Highest effect of one Withered stack. 0 when no skill inflicts Withered.
    wither_effect: f64,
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
    visit_skills(env, doc, data, &mut |skill_env, group, main| {
        let envs = BuffEnvs {
            apply: env,
            skill: skill_env,
        };
        collect_skill(envs, (group, main), data, constants, &mut collector);
    });
    let main_is_totem = offence::main_skill_is_totem(env, doc, data, constants);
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
    let selected = skill::main_group_index(doc);
    for (index, (group, _)) in skill::groups_with_activity(doc).enumerate() {
        if !group.enabled && selected != Some(index) {
            continue;
        }
        let env = env.of_group(doc, group);
        for main in skill::group_active_skills(group, data) {
            visit(env, group, &main);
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

struct BuffSkip {
    buff_not_player: bool,
    aura_cannot_affect_self: bool,
    /// The Remnants of the skill affect allies instead of the player.
    remnants_affect_allies: bool,
}

impl BuffSkip {
    fn of(setup: &skill::SkillSetup, skill_db: &ModDB<'_>, cfg: &EvalConfig) -> Self {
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

fn collect_skill(
    envs: BuffEnvs<'_>,
    (group, main): (&SkillGroup, &MainSkill<'_>),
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
    if offence::skill_disabled(effect, &setup, envs.skill) {
        return;
    }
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
    let flames = purple_flames::buff(effect, &setup.types, &skill_db, &cfg);
    let level = skill::gem_level(effect, main.gem, bonus + setup.support_level_bonus);
    let level_def = skill::level_def(effect, level);
    if let Some(kind) = &minion {
        let summon = minion_casts::Summon {
            main,
            setup: &setup,
            level,
        };
        minion_casts::collect(env, &summon, kind, (data, constants), collector);
    }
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
    if setup.global_mods.is_empty() {
        return;
    }
    let skip = BuffSkip::of(&setup, &skill_db, &cfg);
    let source = CurseSource {
        env,
        group,
        skill_db: &skill_db,
        cfg: &cfg,
        types: &setup.types,
        data,
    };
    collector.curses.extend(source.curses(&setup.global_mods));
    let global_mods = std::mem::take(&mut setup.global_mods);
    let (db, cfg, setup) = (&skill_db, &cfg, &setup);
    let warcry = warcry::WarcrySkill {
        db,
        cfg,
        setup,
        level_def,
    };
    for mut gm in global_mods {
        if gm.effect_type == "Warcry" {
            gm = warcry::scaled(env, &warcry, gm);
        }
        config::record_exposure_effect(&setup.mods, &gm.modifier, &mut collector.exposure_effect);
        collector
            .minion_buffs
            .extend(minion_buff(env, &skill_db, cfg, setup, &gm));
        apply_global_mod(env, &skill_db, cfg, &setup.types, gm, &skip, collector);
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
        "Buff" | "Aura" | "Warcry" => env.mode.buffs(),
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

pub(super) fn skill_cfg(skill: &SkillDef, types: &BTreeSet<String>) -> EvalConfig {
    EvalConfig {
        keyword_flags: skill::keyword_flags_for_types(types),
        skill_name: Some(skill.name.clone()),
        skill_id: Some(skill.id.clone()),
        skill_types: types.iter().map(|t| skill::skill_type_id(t)).collect(),
        ..EvalConfig::default()
    }
}

fn buff_multiplier(env: &Env, skill_db: &ModDB<'_>, cfg: &EvalConfig, gm: &GlobalMod) -> f64 {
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

fn commit_buffs(env: &mut Env, collector: BuffCollector) {
    env.skill_exposure_effect = collector.exposure_effect;
    env.minion_buffs = collector.minion_buffs;
    env.party_exports = collector.exports;
    collector.minions.apply(env);
    wither::commit(env, collector.wither_effect);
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
