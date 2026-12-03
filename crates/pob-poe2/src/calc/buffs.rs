//! Persistent Spirit buffs, heralds, auras, and active-skill self-buffs (`CalcPerform.lua`).

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::{GameDataBundle, SkillDef};
use pob_data_gen::tree::PassiveTreeData;

use crate::mod_parser::with_requirement_types;

use super::config;
use super::offence;
use super::setup::Env;
use super::skill::presence;
use super::skill::{self, GlobalMod, totems};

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
    minions: presence::MinionLimits,
    exposure_effect: BTreeMap<(String, String), f64>,
    totem_auras: Vec<Mod>,
}

/// Applies `Buff` and `Aura` `GlobalEffect` modifiers from enabled skill groups to `env.db`.
pub(super) fn apply_buffs(
    env: &mut Env,
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
) {
    let mut collector = BuffCollector::default();
    let (granted, replaced) = tree_granted_groups(env, doc, tree, data);
    for group in skill::active_groups(doc) {
        // The regenerated gem below replaces the gem values stored in the group.
        if group
            .source
            .as_ref()
            .is_none_or(|source| !replaced.contains(source))
        {
            collect_group(env, group, data, constants, &mut collector);
        }
    }
    for group in &granted {
        collect_group(env, group, data, constants, &mut collector);
    }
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
        env.db.add_list(&collector.totem_auras);
    }
    commit_buffs(env, collector);
}

fn collect_group(
    env: &Env,
    group: &SkillGroup,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    collector: &mut BuffCollector,
) {
    collect_group_gems(env, &group.gems, data, constants, collector);
}

fn collect_group_gems(
    env: &Env,
    gems: &[GemSpec],
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    collector: &mut BuffCollector,
) {
    for gem in gems.iter().filter(|g| g.enabled) {
        for (effect, enabled) in granted_effects(data, gem) {
            if !enabled || effect.is_support {
                continue;
            }
            collect_skill(env, effect, gem, gems, data, constants, collector);
        }
    }
}

/// Socket groups of the skills that allocated passive nodes grant (`Grants Skill: <name>`),
/// such as the Gemling Legionnaire's Virtuous Barrier, and the sources of the `Tree:<node id>`
/// groups they replace.
///
/// Like `CalcSetup.lua:1880-1965`, a skill that already has a `Tree:<node id>` socket group in
/// the active skill set keeps the `enabled` state and the linked gems of that group. Only the
/// first gem is regenerated: it gets the level from the character level, no quality, and is
/// enabled, whatever the XML stores.
fn tree_granted_groups(
    env: &Env,
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> (Vec<SkillGroup>, BTreeSet<String>) {
    let groups = skill::active_skill_set(doc).map_or(&[][..], |set| set.groups.as_slice());
    let mut replaced = BTreeSet::new();
    let granted = env
        .allocated_nodes
        .iter()
        .filter_map(|id| tree.node(*id).map(|node| (*id, node)))
        .flat_map(|(id, node)| node.stats.iter().map(move |line| (id, line)))
        .filter_map(|(id, line)| Some((id, line.strip_prefix("Grants Skill: ")?)))
        .filter_map(|(id, name)| Some((id, data.gem_by_name(name)?)))
        .filter_map(|(id, gem)| {
            let source = format!("Tree:{id}");
            let existing = groups.iter().find(|group| {
                group.source.as_deref() == Some(source.as_str())
                    && group.gems.first().is_some_and(|first| {
                        first.skill_id.as_deref() == Some(gem.granted_effect_id.as_str())
                    })
            });
            if let Some(group) = existing {
                replaced.insert(source.clone());
                if !group.enabled {
                    return None;
                }
            }
            let level =
                skill::granted_skill_level(data.skill_by_id(&gem.granted_effect_id)?, env.level);
            let regenerated = GemSpec {
                name_spec: gem.name.clone(),
                skill_id: Some(gem.granted_effect_id.clone()),
                gem_id: Some(gem.id.clone()),
                variant_id: None,
                level: Some(level),
                corrupt_level: 0,
                corrupted: false,
                quality: Some(0),
                quality_id: None,
                enabled: true,
                count: 1,
                enable_global1: true,
                enable_global2: true,
                skill_part: None,
                skill_minion_item_set: None,
                stat_set_indexes: BTreeMap::new(),
            };
            let mut group = existing.cloned().unwrap_or_else(|| SkillGroup {
                enabled: true,
                source: Some(source),
                main_active_skill: 1,
                ..SkillGroup::default()
            });
            match group.gems.first_mut() {
                Some(first) => *first = regenerated,
                None => group.gems.push(regenerated),
            }
            Some(group)
        })
        .collect();
    (granted, replaced)
}

pub(super) fn granted_effects<'a>(
    data: &'a GameDataBundle,
    gem: &GemSpec,
) -> Vec<(&'a SkillDef, bool)> {
    let Some(primary) = skill::gem_skill(data, gem) else {
        return Vec::new();
    };
    let mut list = vec![(primary, gem.enable_global1)];
    if let Some(def) = skill::gem_def(data, gem) {
        for (idx, id) in def.additional_granted_effect_ids.iter().enumerate() {
            if let Some(extra) = data.skill_by_id(id) {
                let enabled = if idx == 0 { gem.enable_global2 } else { true };
                list.push((extra, enabled));
            }
        }
    }
    list
}

pub(super) fn build_skill_for_group(
    env: &Env,
    effect: &SkillDef,
    gem: &GemSpec,
    group_gems: &[GemSpec],
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    collect_globals: bool,
) -> (skill::SkillSetup, f64) {
    let mut base_types: BTreeSet<String> = effect.skill_types.iter().cloned().collect();
    let _ = skill::link_supports(group_gems, data, &mut base_types);
    let base_cfg = skill_cfg(effect, &base_types);
    let level_cfg = with_requirement_types(base_cfg, skill::gem_def(data, gem));
    let level_bonus = env.db.sum(ModType::Base, &["GemLevel"], &level_cfg);
    let mut setup = skill::build_skill(
        effect,
        Some(gem),
        group_gems,
        data,
        constants,
        level_bonus,
        collect_globals,
    );
    setup.apply_scalars(&env.db);
    // Player `SkillData` entries override the skill's own data (`CalcActiveSkill.lua`).
    let cfg = skill_cfg(effect, &setup.types);
    for value in env.db.list(&["SkillData"], &cfg) {
        if let ModValue::ListEntry(entry) = value
            && let Some(ModValue::Text(key)) = entry.get("key")
            && let Some(num) = entry.get("value").and_then(ModValue::as_number)
        {
            setup.data.insert(key.clone(), num);
        }
    }
    (setup, level_bonus)
}

struct BuffSkip {
    buff_not_player: bool,
    aura_cannot_affect_self: bool,
}

fn collect_skill(
    env: &Env,
    effect: &SkillDef,
    gem: &GemSpec,
    group_gems: &[GemSpec],
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    collector: &mut BuffCollector,
) {
    let (setup, _) = build_skill_for_group(env, effect, gem, group_gems, data, constants, true);
    let cfg = skill_cfg(effect, &setup.types);
    let mut skill_db = ModDB::with_parent(&env.db);
    skill_db.add_list(&setup.mods);
    presence::collect_minion_limits(env, &setup.mods, &skill_db, &cfg, &mut collector.minions);
    if setup.global_mods.is_empty() {
        return;
    }
    if setup.types.contains("Herald") {
        collector.heralds.insert(effect.name.clone());
    }
    let skip = BuffSkip {
        buff_not_player: setup.data.get("buffNotPlayer").is_some_and(|v| *v != 0.0),
        aura_cannot_affect_self: setup
            .data
            .get("auraCannotAffectSelf")
            .is_some_and(|v| *v != 0.0),
    };
    for gm in setup.global_mods {
        record_exposure_effect(&setup.mods, &gm.modifier, &mut collector.exposure_effect);
        apply_global_mod(env, &skill_db, &cfg, &setup.types, gm, &skip, collector);
    }
}

/// Records the increased `<Element>ExposureEffect` of the skill that creates an exposure mod.
fn record_exposure_effect(
    skill_mods: &[Mod],
    exposure: &Mod,
    out: &mut BTreeMap<(String, String), f64>,
) {
    let (Some(source), true) = (
        exposure.source.as_ref(),
        matches!(
            exposure.name.as_str(),
            "FireExposure" | "ColdExposure" | "LightningExposure"
        ),
    ) else {
        return;
    };
    let effect_name = format!("{}Effect", exposure.name);
    let inc: f64 = skill_mods
        .iter()
        .filter(|m| m.name == effect_name && m.mod_type == ModType::Inc)
        .filter_map(|m| m.value.as_number())
        .sum();
    let entry = out
        .entry((source.clone(), exposure.name.clone()))
        .or_insert(inc);
    *entry = entry.max(inc);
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

fn apply_global_mod(
    env: &Env,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    types: &BTreeSet<String>,
    gm: GlobalMod,
    skip: &BuffSkip,
    collector: &mut BuffCollector,
) {
    let cond_ok = gm.effect_cond.as_deref().is_none_or(|cond| {
        config::has_condition(env, cond, cfg)
            || env.enemy_db.state.conditions.get(cond) == Some(&true)
            || env.enemy_db.flag(&[&format!("Condition:{cond}")], cfg)
    });
    if !cond_ok {
        return;
    }
    match gm.effect_type.as_str() {
        "Buff" | "Aura" => {
            let skip_player = gm.apply_not_player
                || (gm.effect_type == "Buff" && gm.from_active_skill && skip.buff_not_player)
                || (gm.effect_type == "Aura" && skip.aura_cannot_affect_self);
            if skip_player {
                return;
            }
            let mult = buff_multiplier(skill_db, cfg, &gm);
            let scaled = scale_one(env, gm.modifier, mult);
            if gm.effect_type == "Aura" {
                collector
                    .totem_auras
                    .extend(totems::totem_aura_copy(&scaled));
            }
            let entry = collector.by_name.entry(gm.effect_name.clone()).or_default();
            merge_mod(entry, scaled);
            collector.affected.insert(gm.effect_name.replace(' ', ""));
            if gm.effect_type == "Aura" && !types.contains("AuraAffectsEnemies") {
                collector.auras.insert(gm.effect_name);
            }
        }
        "Curse" => apply_curse_global(env, skill_db, cfg, types, gm, collector),
        "Debuff" => {
            let mult = (1.0 + skill_db.sum(ModType::Inc, &["DebuffEffect"], cfg) / 100.0)
                * skill_db.more(&["DebuffEffect"], cfg);
            let scaled = scale_one(env, gm.modifier, mult.max(0.0));
            let entry = collector.debuffs.entry(gm.effect_name).or_default();
            merge_mod(entry, scaled);
        }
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

pub(in crate::calc) fn scale_one(env: &Env, modifier: Mod, mult: f64) -> Mod {
    if (mult - 1.0).abs() < 1e-12 {
        return modifier;
    }
    let name = modifier.name.clone();
    let mut temp = ModDB::with_parent(&env.db);
    temp.scale_add_list(&[modifier], mult);
    let mut out = None;
    temp.visit_mods(&name, &mut |m| {
        out = Some(m.clone());
    });
    out.unwrap_or_else(|| Mod::number(&name, ModType::Base, 0.0))
}

pub(in crate::calc) fn merge_mod(dest: &mut Vec<Mod>, candidate: Mod) {
    if candidate.mod_type != ModType::List
        && let Some(existing) = dest.iter_mut().find(|m| {
            m.name == candidate.name
                && m.mod_type == candidate.mod_type
                && m.flags == candidate.flags
                && m.keyword_flags == candidate.keyword_flags
                && m.tags == candidate.tags
        })
    {
        if let (ModValue::Number(cur), ModValue::Number(new)) = (&existing.value, &candidate.value)
            && *new > *cur
        {
            *existing = candidate;
        }
        return;
    }
    dest.push(candidate);
}

fn commit_buffs(env: &mut Env, collector: BuffCollector) {
    env.skill_exposure_effect = collector.exposure_effect;
    presence::apply_minion_limits(env, collector.minions);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exposure_effect_keeps_the_largest_skill_increase_per_source() {
        let exposure = Mod::number("ColdExposure", ModType::Base, 20.0).with_source("Skill:A");
        let mods = [
            Mod::number("ColdExposureEffect", ModType::Inc, 20.0),
            Mod::number("FireExposureEffect", ModType::Inc, 99.0),
        ];
        let mut out = BTreeMap::new();
        record_exposure_effect(&mods, &exposure, &mut out);
        record_exposure_effect(&[], &exposure, &mut out);
        let key = ("Skill:A".to_owned(), "ColdExposure".to_owned());
        assert_eq!(out.get(&key), Some(&20.0));
    }
}
