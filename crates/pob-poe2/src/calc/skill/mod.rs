//! Active skill and support gems (`CalcActiveSkill.lua` and `CalcTools.lua` upstream): stat
//! interpolation, per-skill and shared `SkillStatMap` templates, quality stats, and support links.

mod forms;
mod legacy_groups;
#[cfg(test)]
mod legacy_groups_tests;
pub(super) mod minions;
pub(super) mod presence;
mod scalar;
mod stats;
mod supports;
#[cfg(test)]
mod supports_tests;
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
pub use legacy_groups::apply_adopted_group_target;
pub(super) use legacy_groups::with_adopted_legacy_groups;
pub use stats::gem_instance_stats;
pub(super) use stats::instance_stats;
pub use supports::compatible_support_skill_ids;
use supports::support_gem_bonuses;
pub(super) use supports::{
    gem_level, link_supports, with_global_quality, without_granted_corruption,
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
    /// Types of the summoning skill when this skill belongs to a minion.
    pub summon_types: Option<&'a BTreeSet<String>>,
}

impl MainSkill<'_> {
    /// True when the skill comes from a gem instance (upstream `srcInstance`). The weapon default
    /// attacks come from the `Default Attack` socket group (`CalcSetup.lua:1848`); only the
    /// unarmed fallback has no source (`CalcSetup.lua:2450`).
    pub(super) fn has_source(&self) -> bool {
        self.gem.is_some() || self.skill.id != DEFAULT_ATTACK
    }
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
        summon_types: None,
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
    /// Modifiers that `MinionModifier` stats give to the minions of the skill.
    pub minion_mods: Vec<Mod>,
    /// `data` keys whose value a `Multiplier` tag scales, with the multiplier name.
    pub scaled_data: Vec<(String, String)>,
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
    group_active_gems(group, data).map(|(gem, skill)| MainSkill {
        skill,
        gem: Some(gem),
        default_level: 1,
        group_gems: &group.gems,
        summon_types: None,
    })
}

/// Enabled gems of a socket group that grant an active (non-support) skill.
fn group_active_gems<'a>(
    group: &'a SkillGroup,
    data: &'a GameDataBundle,
) -> impl Iterator<Item = (&'a GemSpec, &'a SkillDef)> {
    group
        .gems
        .iter()
        .filter(|gem| gem.enabled)
        .filter_map(|gem| Some((gem, gem_skill(data, gem).filter(|s| !s.is_support)?)))
}

/// Returns display names of enabled active skills in `group`, in `main_active_skill` index order.
#[must_use]
pub fn group_active_skill_names(data: &GameDataBundle, group: &SkillGroup) -> Vec<String> {
    group_active_gems(group, data)
        .map(|(gem, skill)| {
            if skill.name.is_empty() {
                gem.name_spec.clone()
            } else {
                skill.name.clone()
            }
        })
        .collect()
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

/// Row value of `skill` at `level`. Upstream copies the stat set level row over the skill level
/// row, so a value of the stat set row replaces the one of the skill row
/// (`CalcActiveSkill.lua:816-821`).
fn stat_set_row_value(
    skill: &SkillDef,
    stat_set_index: usize,
    level: u32,
    stat_set_value: impl Fn(&StatLevelDef) -> Option<f64>,
    skill_value: impl Fn(&SkillLevelDef) -> Option<f64>,
) -> Option<f64> {
    skill
        .stat_sets
        .get(stat_set_index)
        .and_then(|set| set.levels.iter().find(|l| l.level == level))
        .and_then(stat_set_value)
        .or_else(|| level_def(skill, level).and_then(skill_value))
}

/// Base damage multiplier of `skill` at `level`.
pub(super) fn base_multiplier(skill: &SkillDef, stat_set_index: usize, level: u32) -> Option<f64> {
    stat_set_row_value(
        skill,
        stat_set_index,
        level,
        |l| l.base_multiplier,
        |l| l.base_multiplier,
    )
}

/// Base crit chance of `skill` at `level`.
pub(super) fn base_crit_chance(skill: &SkillDef, stat_set_index: usize, level: u32) -> Option<f64> {
    stat_set_row_value(
        skill,
        stat_set_index,
        level,
        |l| l.crit_chance,
        |l| l.crit_chance,
    )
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
    options: BuildOptions<'a>,
}

/// Switches of a skill build.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct BuildOptions<'a> {
    /// Collect the global stat mods of the entries.
    pub collect_globals: bool,
    /// Apply the alternate quality stats (`GemlingQuality`).
    pub include_alt_quality: bool,
    /// Types that govern support compatibility for a minion's skill.
    pub summon_types: Option<&'a BTreeSet<String>>,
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
        collect_globals: ctx.options.collect_globals,
        only_globals: false,
        is_active_skill,
        selected_globals: BTreeSet::new(),
        setup,
    };
    let mut merge_set = |set: &StatSetDef, only_globals: bool| {
        sink.only_globals = only_globals;
        let stats = instance_stats(
            entry_skill,
            set,
            entry_level,
            entry_quality,
            ctx.options.include_alt_quality,
            ctx.base,
        );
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
    if !ctx.options.collect_globals {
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
    options: BuildOptions<'_>,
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
    let linked = if let Some(types) = options.summon_types {
        supports::link_minion_supports(group_gems, data, types, &mut setup.types)
    } else {
        link_supports(group_gems, data, &mut setup.types)
    };
    for (support, _) in &linked {
        setup.supports.push(support.name.clone());
    }
    // Totem supports add the `totem` flag together with the `UsedByTotem` type (`addFlags`).
    if setup.types.contains("UsedByTotem") {
        setup.skill_flags.insert("totem".to_owned());
    }
    let (supp_lvl, supp_qual) = support_gem_bonuses(
        &linked,
        skill,
        gem,
        data,
        constants,
        options.include_alt_quality,
        base,
    );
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
        options,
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
    include_alt_quality: bool,
) -> SkillSetup {
    build_skill(
        main.skill,
        main.gem,
        main.group_gems,
        data,
        constants,
        level_bonus,
        BuildOptions {
            collect_globals: false,
            include_alt_quality,
            summon_types: main.summon_types,
        },
    )
}

/// Enabled skill groups in the active skill set whose equipment slot is currently active.
pub(super) fn active_groups(doc: &BuildDocument) -> Vec<&SkillGroup> {
    groups_with_activity(doc)
        .filter_map(|(group, active)| active.then_some(group))
        .collect()
}

/// Skill groups in active-set order and whether they participate in the calculation.
pub(super) fn groups_with_activity(
    doc: &BuildDocument,
) -> impl Iterator<Item = (&SkillGroup, bool)> {
    let second_set = active_item_set(doc).is_some_and(|s| s.use_second_weapon_set);
    active_skill_set(doc)
        .into_iter()
        .flat_map(|set| &set.groups)
        .map(move |group| {
            let active = group.enabled
                && group
                    .slot
                    .as_deref()
                    .is_none_or(|slot| items::slot_in_use(slot, second_set));
            (group, active)
        })
}
