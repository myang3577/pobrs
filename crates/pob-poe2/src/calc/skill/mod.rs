//! Active skill and support gems (`CalcActiveSkill.lua` and `CalcTools.lua` upstream): stat
//! interpolation, per-skill and shared `SkillStatMap` templates, quality stats, and support links.

mod forms;
mod legacy_groups;
pub(super) mod presence;
mod scalar;
mod supports;
pub(super) mod totems;

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::mod_db::{KeywordFlags, Mod, ModType};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::{
    GameDataBundle, GemDef, SkillDef, SkillLevelDef, StatLevelDef, StatSetDef,
};

use super::items;
use super::setup::active_item_set;
use super::stat_map::{self, Sink};
pub(super) use forms::apply_form;
pub(super) use legacy_groups::with_adopted_legacy_groups;
use supports::support_gem_bonuses;
pub(super) use supports::{
    gem_level, link_supports, with_alt_quality_stats, with_global_quality,
    without_granted_corruption,
};

/// The skill that the build marks as main skill, with the gems of its socket group.
pub(super) struct MainSkill<'a> {
    pub skill: &'a SkillDef,
    /// Gem instance of the skill. `None` for the default attack.
    pub gem: Option<&'a GemSpec>,
    /// Granted skill level when `gem` is `None` (default weapon/unarmed attack).
    pub default_level: u32,
    /// Gems of the socket group, which can link supports. Empty for the default attack.
    pub group_gems: &'a [GemSpec],
}

/// Skill types that map directly to [`KeywordFlags`].
const SKILL_KEYWORDS: [(&str, KeywordFlags); 13] = [
    ("Physical", KeywordFlags::PHYSICAL),
    ("Lightning", KeywordFlags::LIGHTNING),
    ("Cold", KeywordFlags::COLD),
    ("Fire", KeywordFlags::FIRE),
    ("Chaos", KeywordFlags::CHAOS),
    ("Attack", KeywordFlags::ATTACK),
    ("Spell", KeywordFlags::SPELL),
    ("Minion", KeywordFlags::MINION),
    ("Aura", KeywordFlags::AURA),
    ("AppliesCurse", KeywordFlags::CURSE),
    ("Warcry", KeywordFlags::WARCRY),
    ("Movement", KeywordFlags::MOVEMENT),
    ("Vaal", KeywordFlags::VAAL),
];

/// Derives keyword flags from a skill's resolved `skill_types` set.
pub(super) fn keyword_flags_for_types(types: &BTreeSet<String>) -> KeywordFlags {
    let mut keywords = KeywordFlags::NONE;
    for (name, kw) in SKILL_KEYWORDS {
        if types.contains(name) {
            keywords |= kw;
        }
    }
    keywords
}

/// Skill that a build without an active skill uses (`MeleeUnarmedPlayer` upstream).
const DEFAULT_ATTACK: &str = "MeleeUnarmedPlayer";

fn default_attack_id(weapon_kind: Option<&str>, offhand_kind: Option<&str>) -> &'static str {
    let mace_offhand = matches!(offhand_kind, Some("One Hand Mace" | "Two Hand Mace"));
    match weapon_kind {
        Some("Bow") => "MeleeBowPlayer",
        Some("Crossbow") => "MeleeCrossbowPlayer",
        Some("Staff") => "MeleeQuarterstaffPlayer",
        Some("Spear") => match offhand_kind {
            Some(k) if k.contains("Buckler") => "MeleeSpearOffHandPlayer",
            _ => "MeleeSpearPlayer",
        },
        Some("One Hand Mace") => {
            if mace_offhand {
                "MeleeMaceMacePlayer"
            } else {
                "Melee1HMacePlayer"
            }
        }
        Some("Two Hand Mace") => {
            if mace_offhand {
                "MeleeMaceMacePlayer"
            } else {
                "Melee2HMacePlayer"
            }
        }
        _ => DEFAULT_ATTACK,
    }
}

pub(super) fn granted_skill_level(skill: &SkillDef, char_level: u32) -> u32 {
    skill
        .levels
        .iter()
        .filter(|l| l.level <= 20 && l.level_requirement <= char_level)
        .map(|l| l.level)
        .max()
        .or_else(|| skill.levels.iter().map(|l| l.level).min())
        .unwrap_or(1)
}

/// Returns the default attack for the equipped weapon pair (`CharacterMeleeSkills` upstream).
pub(super) fn default_attack<'a>(
    data: &'a GameDataBundle,
    weapon_kind: Option<&str>,
    offhand_kind: Option<&str>,
    char_level: u32,
) -> Option<MainSkill<'a>> {
    let id = default_attack_id(weapon_kind, offhand_kind);
    let (skill, default_level) =
        if let Some(s) = data.skill_by_id(id).filter(|_| id != DEFAULT_ATTACK) {
            (s, granted_skill_level(s, char_level))
        } else {
            (data.skill_by_id(DEFAULT_ATTACK)?, 1)
        };
    Some(MainSkill {
        skill,
        gem: None,
        default_level,
        group_gems: &[],
    })
}

/// Modifiers and data that an active skill and its supports add.
#[derive(Debug, Default)]
pub(super) struct SkillSetup {
    /// Modifiers for the skill modifier list (excluding `GlobalEffect` mods).
    pub mods: Vec<Mod>,
    /// `GlobalEffect` modifiers collected from the skill and its supports.
    pub global_mods: Vec<GlobalMod>,
    /// `SkillData` entries, for example `FireMin`.
    pub data: BTreeMap<String, f64>,
    /// Skill types of the active skill, including the types that supports add.
    pub types: BTreeSet<String>,
    /// Skill flags set by `stat_set.base_flags` and `stat_map` entries (`skillFlag`).
    pub skill_flags: BTreeSet<String>,
    /// Active `stat_sets` index selected for the main skill (`gem.stat_set_indexes`).
    pub stat_set_index: usize,
    /// Extra gem levels granted by linked supports (`SupportedGemProperty`).
    pub support_level_bonus: f64,
    /// Extra gem quality granted by linked supports (`SupportedGemProperty`).
    pub support_quality_bonus: u32,
    /// Names of the linked support gems.
    pub supports: Vec<String>,
    /// True when the gem is corrupted. It sets the skill condition `GemCorrupted`.
    pub gem_corrupted: bool,
    /// Indexes into `mods` and the `scalar` stat map name that scales each value.
    pub scaled_mods: Vec<(usize, String)>,
}

/// One converted modifier tagged with a `GlobalEffect`.
#[derive(Debug, Clone)]
pub(super) struct GlobalMod {
    /// Effect type, for example `"Buff"`, `"Aura"`, `"Debuff"`, or `"Curse"`.
    pub effect_type: String,
    /// Effect name, or the owning skill name when omitted.
    pub effect_name: String,
    /// Optional condition required on the player for this buff to apply (`effectCond`).
    pub effect_cond: Option<String>,
    /// True when `GlobalEffect` sets `applyNotPlayer = true` (`CalcActiveSkill.lua:1094`).
    pub apply_not_player: bool,
    /// True when the modifier came from the active skill rather than a linked support.
    pub from_active_skill: bool,
    /// Converted modifier (including `ModTag::Unscalable` when `unscalable` is true).
    pub modifier: Mod,
    /// Name of the `scalar` multiplier that scales the modifier value, if any.
    pub scalar: Option<String>,
}

/// Deterministic 32-bit FNV-1a id for a `PoE` 2 skill type name.
pub(crate) fn skill_type_id(name: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in name.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// Resolves the gem definition of a gem instance, if available.
pub(super) fn gem_def<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a GemDef> {
    gem.gem_id
        .as_deref()
        .and_then(|id| data.gem_by_id(id))
        .or_else(|| data.gem_by_name(&gem.name_spec))
}

/// Resolves the skill of a gem instance.
pub(super) fn gem_skill<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a SkillDef> {
    let by_id = gem.skill_id.as_deref().and_then(|id| data.skill_by_id(id));
    by_id.or_else(|| data.skill_for_gem(gem_def(data, gem)?))
}

/// Finds the main skill: the main active gem of the main socket group of the active skill set.
pub(super) fn find_main_skill<'a>(
    doc: &'a BuildDocument,
    data: &'a GameDataBundle,
) -> Option<MainSkill<'a>> {
    let set = active_skill_set(doc)?;
    let group: &SkillGroup = set.groups.get(
        usize::try_from(doc.meta.main_socket_group)
            .ok()?
            .checked_sub(1)?,
    )?;
    let actives: Vec<MainSkill<'a>> = group_active_skills(group, data).collect();
    let index = usize::try_from(group.main_active_skill)
        .ok()
        .unwrap_or(1)
        .saturating_sub(1);
    let clamped = index.min(actives.len().saturating_sub(1));
    actives.into_iter().nth(clamped)
}

/// Enabled active (non-support) skills of a socket group, each with the gems of the group.
pub(super) fn group_active_skills<'a>(
    group: &'a SkillGroup,
    data: &'a GameDataBundle,
) -> impl Iterator<Item = MainSkill<'a>> {
    group
        .gems
        .iter()
        .filter(|gem| gem.enabled)
        .filter_map(|gem| {
            let skill = gem_skill(data, gem).filter(|s| !s.is_support)?;
            Some(MainSkill {
                skill,
                gem: Some(gem),
                default_level: 1,
                group_gems: &group.gems,
            })
        })
}

/// Returns the active skill set, falling back to the first skill set.
pub(super) fn active_skill_set(doc: &BuildDocument) -> Option<&pob_core::build_xml::SkillSet> {
    doc.skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set)
        .or_else(|| doc.skill_sets.first())
}

/// Returns the level definition of `skill` at `level`: exact match, else highest below, else first.
pub(super) fn level_def(skill: &SkillDef, level: u32) -> Option<&SkillLevelDef> {
    skill
        .levels
        .iter()
        .find(|l| l.level == level)
        .or_else(|| skill.levels.iter().rfind(|l| l.level <= level))
        .or_else(|| skill.levels.first())
}

/// Base crit chance of `skill` at `level`. Upstream copies the stat set level row over the skill
/// level row, so a stat set `crit_chance` replaces the skill one.
pub(super) fn base_crit_chance(skill: &SkillDef, stat_set_index: usize, level: u32) -> Option<f64> {
    skill
        .stat_sets
        .get(stat_set_index)
        .and_then(|set| set.levels.iter().find(|l| l.level == level))
        .and_then(|l| l.crit_chance)
        .or_else(|| level_def(skill, level).and_then(|l| l.crit_chance))
}

/// Returns the level definition that applies at `level`: the exact level, else the highest below.
fn level_requirement(skill: &SkillDef, level: u32) -> f64 {
    level_def(skill, level).map_or(1.0, |l| f64::from(l.level_requirement))
}

/// Value of a stat with effectiveness interpolation (type 3).
fn effectiveness_value(set: &StatSetDef, actor_level: f64, raw: f64, base: f64) -> f64 {
    let incremental = set.incremental_effectiveness.unwrap_or(0.0);
    let dmg_incremental = set.damage_incremental_effectiveness.unwrap_or(0.0);
    let available = base
        * set.base_effectiveness.unwrap_or(1.0)
        * (1.0 + incremental * (actor_level - 1.0))
        * (1.0 + dmg_incremental).powf(actor_level - 1.0);
    (available * raw).round()
}

/// Value of a stat with linear interpolation between two levels (type 2).
fn linear_value(skill: &SkillDef, set: &StatSetDef, index: usize, level: u32, actor: f64) -> f64 {
    let mut ordered: Vec<_> = set.levels.iter().collect();
    ordered.sort_by_key(|l| l.level);
    let Some(current) = ordered.iter().position(|l| l.level == level) else {
        return 1.0;
    };
    let value_of = |i: usize| ordered[i].values.get(index).copied().unwrap_or(1.0);
    let next = (current + 1).min(ordered.len() - 1);
    if next == current {
        return value_of(current).round();
    }
    let next_req = level_requirement(skill, ordered[next].level);
    let prev_req = level_requirement(skill, ordered[next - 1].level);
    let (prev, last) = (value_of(next - 1), value_of(next));
    if (next_req - prev_req).abs() < f64::EPSILON {
        return prev.round();
    }
    (prev + (last - prev) * (actor - prev_req) / (next_req - prev_req)).round()
}

fn add_quality_stats(skill: &SkillDef, quality: u32, stats: &mut BTreeMap<String, f64>) {
    if quality == 0 {
        return;
    }
    for q in &skill.quality_stats {
        let added = (q.per_quality * f64::from(quality)).trunc();
        if added != 0.0 {
            *stats.entry(q.stat.clone()).or_insert(0.0) += added;
        }
    }
}

fn interpolated_stat_value(
    skill: &SkillDef,
    set: &StatSetDef,
    level_def: Option<&StatLevelDef>,
    index: usize,
    level: u32,
    own_actor: f64,
    effectiveness_base: f64,
) -> f64 {
    let raw = level_def
        .and_then(|l| l.values.get(index).copied())
        .unwrap_or(1.0);
    let kind = level_def.and_then(|l| l.stat_interpolation.get(index).copied());
    let actor = level_def.and_then(|l| l.actor_level).unwrap_or(own_actor);
    match kind {
        Some(3) => effectiveness_value(set, actor, raw, effectiveness_base),
        Some(2) => linear_value(skill, set, index, level, actor),
        _ => raw,
    }
}

/// Stat values of a skill instance at `level` and `quality` (`calcLib.buildSkillInstanceStats`).
pub(super) fn instance_stats(
    skill: &SkillDef,
    set: &StatSetDef,
    level: u32,
    quality: u32,
    effectiveness_base: f64,
) -> BTreeMap<String, f64> {
    let mut stats = BTreeMap::new();
    add_quality_stats(skill, quality, &mut stats);
    let level_def = set
        .levels
        .iter()
        .find(|l| l.level == level)
        .or_else(|| set.levels.first());
    let own_actor = level_requirement(skill, level);
    for (index, key) in set.stat_keys.iter().enumerate() {
        let value = interpolated_stat_value(
            skill,
            set,
            level_def,
            index,
            level,
            own_actor,
            effectiveness_base,
        );
        *stats.entry(key.clone()).or_insert(0.0) += value;
    }
    for constant in &set.constant_stats {
        *stats.entry(constant.key.clone()).or_insert(0.0) += constant.value;
    }
    stats
}

/// Resolves the 0-based active `stat_sets` index for `skill` from `gem.stat_set_indexes`.
pub(super) fn selected_stat_set_index(skill: &SkillDef, gem: Option<&GemSpec>) -> usize {
    let raw = gem
        .and_then(|g| g.stat_set_indexes.get(&skill.id))
        .copied()
        .and_then(|idx| idx.checked_sub(1))
        .map_or(0, |idx| idx as usize);
    if raw < skill.stat_sets.len() { raw } else { 0 }
}

struct EntryMergeCtx<'a> {
    owner_name: &'a str,
    base: f64,
    types: &'a BTreeSet<String>,
    constants: Option<&'a GameConstantsBundle>,
    collect_globals: bool,
}

fn merge_entry_stat_sets(
    entry_skill: &SkillDef,
    entry_gem: Option<&GemSpec>,
    entry_level: u32,
    entry_quality: u32,
    is_active_skill: bool,
    ctx: &EntryMergeCtx<'_>,
    setup: &mut SkillSetup,
) {
    let primary_idx = selected_stat_set_index(entry_skill, entry_gem);
    let source = format!("Skill:{}", entry_skill.id);
    let mut sink = Sink {
        owner_name: ctx.owner_name,
        source: &source,
        types: ctx.types,
        collect_globals: ctx.collect_globals,
        only_globals: false,
        is_active_skill,
        selected_globals: BTreeSet::new(),
        setup,
    };
    let mut merge_set = |set: &StatSetDef, only_globals: bool| {
        sink.only_globals = only_globals;
        let stats = instance_stats(entry_skill, set, entry_level, entry_quality, ctx.base);
        stat_map::merge_stats(set, &stats, ctx.constants, &mut sink);
        stat_map::merge_base_mods(set, &mut sink);
    };
    if !is_active_skill {
        for set in &entry_skill.stat_sets {
            merge_set(set, false);
        }
        return;
    }
    if let Some(set) = entry_skill.stat_sets.get(primary_idx) {
        merge_set(set, false);
    }
    if !ctx.collect_globals {
        return;
    }
    for (idx, set) in entry_skill.stat_sets.iter().enumerate() {
        if idx != primary_idx {
            merge_set(set, true);
        }
    }
}

/// Adds the `reservationMultiplier` of a skill level (`CalcActiveSkill.lua:753`, `832`).
fn add_reservation_multiplier(skill: &SkillDef, lvl: &SkillLevelDef, setup: &mut SkillSetup) {
    if let Some(res_mult) = lvl.reservation.get("reservationMultiplier").copied() {
        let source = format!("Skill:{}", skill.id);
        setup.mods.push(
            Mod::number("ReservationMultiplier", ModType::More, res_mult).with_source(&source),
        );
    }
}

fn add_support_level_mods(support: &SkillDef, sup_level: u32, setup: &mut SkillSetup) {
    let Some(lvl) = level_def(support, sup_level) else {
        return;
    };
    let source = format!("Skill:{}", support.id);
    if let Some(mana_mult) = lvl.mana_multiplier {
        setup.mods.push(
            Mod::number("SupportManaMultiplier", ModType::More, mana_mult).with_source(&source),
        );
    }
    add_reservation_multiplier(support, lvl, setup);
    if let Some(extra_spirit) = lvl.reservation.get("spiritReservationFlat").copied() {
        setup
            .mods
            .push(Mod::number("ExtraSpirit", ModType::Base, extra_spirit).with_source(&source));
    }
}

/// Builds the modifiers of an active skill and its linked supports.
pub(super) fn build_skill(
    skill: &SkillDef,
    gem: Option<&GemSpec>,
    group_gems: &[GemSpec],
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    env_level_bonus: f64,
    collect_globals: bool,
) -> SkillSetup {
    let active_set_idx = selected_stat_set_index(skill, gem);
    let mut setup = SkillSetup {
        types: skill.skill_types.iter().cloned().collect(),
        stat_set_index: active_set_idx,
        ..SkillSetup::default()
    };
    if let Some(active_set) = skill.stat_sets.get(active_set_idx) {
        setup
            .skill_flags
            .extend(active_set.base_flags.iter().cloned());
    }
    let base = constants
        .and_then(|c| {
            c.game_constants
                .get("SkillDamageBaseEffectiveness")
                .copied()
        })
        .unwrap_or(1.0);
    let linked = link_supports(group_gems, data, &mut setup.types);
    for (support, _) in &linked {
        setup.supports.push(support.name.clone());
    }
    // Totem supports add the `totem` flag together with the `UsedByTotem` type (`addFlags`).
    if setup.types.contains("UsedByTotem") {
        setup.skill_flags.insert("totem".to_owned());
    }
    let (supp_lvl, supp_qual) = support_gem_bonuses(&linked, skill, gem, data, constants, base);
    setup.support_level_bonus = supp_lvl;
    setup.support_quality_bonus = supp_qual;
    if let Some(gem) = gem {
        supports::add_corruption_mods(gem, &mut setup);
    }
    let types = setup.types.clone();
    let level = gem_level(skill, gem, env_level_bonus + supp_lvl);
    let quality = gem.and_then(|g| g.quality).unwrap_or(0) + supp_qual;
    if let Some(lvl) = level_def(skill, level) {
        add_reservation_multiplier(skill, lvl, &mut setup);
    }
    let mut all = vec![(skill, gem, level, quality, true)];
    for (support, support_gem) in &linked {
        let sup_level = gem_level(support, Some(support_gem), 0.0);
        add_support_level_mods(support, sup_level, &mut setup);
        all.push((
            *support,
            Some(*support_gem),
            sup_level,
            support_gem.quality.unwrap_or(0),
            false,
        ));
    }
    let ctx = EntryMergeCtx {
        owner_name: &skill.name,
        base,
        types: &types,
        constants,
        collect_globals,
    };
    for (entry_skill, entry_gem, entry_level, entry_quality, is_active) in all {
        merge_entry_stat_sets(
            entry_skill,
            entry_gem,
            entry_level,
            entry_quality,
            is_active,
            &ctx,
            &mut setup,
        );
    }
    setup
}

/// Builds the modifiers of the main skill and the supports of its socket group.
pub(super) fn build(
    main: &MainSkill<'_>,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    level_bonus: f64,
) -> SkillSetup {
    build_skill(
        main.skill,
        main.gem,
        main.group_gems,
        data,
        constants,
        level_bonus,
        false,
    )
}

/// Enabled skill groups in the active skill set whose equipment slot is currently active.
pub(super) fn active_groups(doc: &BuildDocument) -> Vec<&SkillGroup> {
    let Some(set) = active_skill_set(doc) else {
        return Vec::new();
    };
    let second_set = active_item_set(doc).is_some_and(|s| s.use_second_weapon_set);
    set.groups
        .iter()
        .filter(|g| {
            g.enabled
                && g.slot
                    .as_deref()
                    .is_none_or(|slot| items::slot_in_use(slot, second_set))
        })
        .collect()
}
