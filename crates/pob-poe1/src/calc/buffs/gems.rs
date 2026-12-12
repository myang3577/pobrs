//! Gem effects: enabled skill groups, level/quality stats, and `SkillStatMap` conversion.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{GemSpec, SkillGroup};
use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::constants::{Poe1Constants, Poe1GameConstants, StatModTemplate};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef, SkillLevelDef, StatSetDef};

pub(in crate::calc) mod ally_pools;
pub(in crate::calc) mod buff_effect;
pub(in crate::calc) mod guardian;
pub(in crate::calc) mod minion_buffs;
pub(in crate::calc) mod minion_counts;
mod properties;
mod socketed;
mod support_rules;

pub(in crate::calc) use properties::support_gem_bonus;
pub(in crate::calc) use socketed::{Socketing, count_gem_colors, gem_slot};
pub(in crate::calc) use support_rules::{can_support, link_supports};

use super::skill_types::skill_type_id;
pub(in crate::calc) use super::stat_map::{GlobalEffectMeta, stat_map_entries, stat_map_mods};
pub(in crate::calc) use super::supports::group_supports;
use crate::calc::modlib::{round, skill_data};
use crate::calc::offence::skill::groups::skill_groups;
use crate::calc::setup::Env;

/// `statInterpolation` value that interpolates a stat between two gem levels.
const LINEAR_INTERPOLATION: u8 = 2;

/// `statInterpolation` value that scales a stat with the damage effectiveness of the gem level.
const EFFECTIVENESS_INTERPOLATION: u8 = 3;

/// One gem of an enabled socket group at its effective level and quality.
#[derive(Debug, Clone)]
pub(in crate::calc) struct GemEffect<'a> {
    pub(in crate::calc) skill: &'a SkillDef,
    pub(in crate::calc) level: u32,
    pub(in crate::calc) quality: u32,
    pub(in crate::calc) enable_global: bool,
    pub(in crate::calc) skill_part: Option<u32>,
    pub(in crate::calc) skill_mine_count: Option<u32>,
    pub(in crate::calc) skill_stage_count: Option<u32>,
    /// Level of the minion that uses the skill. `None` for the player.
    pub(in crate::calc) actor_level: Option<u32>,
    /// Tags of the gem. Empty for a skill or a support that is not a gem.
    pub(in crate::calc) tags: &'a [String],
    /// The gem that gives the effect (`srcInstance`). `None` for an effect of an item, of the
    /// imbued support, or of a minion.
    pub(in crate::calc) source: Option<&'a GemSpec>,
}

/// Selected part of a multi-part skill. Upstream leaves single-part skills unset.
pub(in crate::calc) fn gem_skill_part(skill: &SkillDef, spec: &GemSpec) -> Option<u32> {
    (skill.part_count() > 1).then(|| spec.skill_part.unwrap_or(1).clamp(1, skill.part_count()))
}

/// Adds `Multiplier:ActiveMineCount` when a mine skill has a positive active mine count
/// (`CalcActiveSkill.lua:659-664`). Returns the applied count.
pub(in crate::calc) fn add_mine_modifiers(
    db: &mut ModDB<'_>,
    types: &BTreeSet<String>,
    mine_count: Option<u32>,
) -> Option<f64> {
    if !types.contains("RemoteMined") {
        return None;
    }
    let count = f64::from(mine_count.filter(|&n| n > 0)?);
    db.add_mod(Mod::number("Multiplier:ActiveMineCount", ModType::Base, count).with_source("Base"));
    Some(count)
}

/// Stages after the first one of the part of Scorching Ray that shows its maximum stages.
const SCORCHING_RAY_STAGES: f64 = 7.0;

/// Highest number of stages of a multi-stage skill.
pub(in crate::calc) fn max_stages(
    db: &ModDB<'_>,
    skill: &SkillDef,
    cfg: &EvalConfig,
) -> Option<f64> {
    let name = format!("Multiplier:{}MaxStages", skill.name.replace(' ', ""));
    let stages = db.sum(ModType::Base, &[&name], cfg);
    (stages > 0.0).then_some(stages)
}

/// Applies stage multipliers (`CalcActiveSkill.lua:682-691`), defaulting to `max_stages` when
/// no manual stage count is saved.
pub(in crate::calc) fn add_stage_modifiers(
    db: &mut ModDB<'_>,
    skill: &SkillDef,
    cfg: &EvalConfig,
    stage_count: Option<u32>,
) {
    let name = skill.name.replace(' ', "");
    if cfg.skill_part == Some(2) && matches!(skill.id.as_str(), "ScorchingRay" | "ScorchingRayAltX")
    {
        let stages = SCORCHING_RAY_STAGES;
        db.state
            .set_multiplier(&format!("{name}StageAfterFirst"), stages);
        return;
    }
    if let Some(max_stages) = max_stages(db, skill, cfg) {
        let min_stages = 1.0
            + db.sum(
                ModType::Base,
                &[&format!("Multiplier:{name}MinimumStage")],
                cfg,
            );
        let raw_stage = stage_count.map_or(max_stages, f64::from).max(min_stages);
        if raw_stage > 0.0 {
            let stage = raw_stage.min(max_stages);
            db.state.set_multiplier(&format!("{name}Stage"), stage);
            db.state.set_multiplier(
                &format!("{name}StageAfterFirst"),
                (raw_stage - 1.0).min(max_stages - 1.0).max(0.0),
            );
        }
    }
}

impl<'a> GemEffect<'a> {
    /// Adds the level and quality that supports give. They can be negative.
    pub(in crate::calc) fn add_support_bonus(&mut self, level: i32, quality: i32) {
        self.level = self.level.saturating_add_signed(level).max(1);
        self.quality = self.quality.saturating_add_signed(quality);
    }

    /// Level data of the gem level, or of the highest level below it.
    pub(in crate::calc) fn level_def(&self) -> Option<&'a SkillLevelDef> {
        let levels = &self.skill.levels;
        levels
            .iter()
            .find(|l| l.level == self.level)
            .or_else(|| levels.iter().rfind(|l| l.level <= self.level))
            .or_else(|| levels.first())
    }
}

/// Skill type ids for all known `SkillType` names in `types`.
pub(in crate::calc) fn type_ids_of(types: &BTreeSet<String>) -> BTreeSet<u32> {
    types.iter().filter_map(|t| skill_type_id(t)).collect()
}

/// Keyword flags that skill types give (`CalcActiveSkill.lua`, "Build skill keyword flag set").
pub(in crate::calc) fn type_keywords(types: &BTreeSet<String>) -> KeywordFlags {
    const TYPE_KEYWORDS: [(&str, KeywordFlags); 10] = [
        ("Physical", KeywordFlags::PHYSICAL),
        ("Fire", KeywordFlags::FIRE),
        ("Cold", KeywordFlags::COLD),
        ("Lightning", KeywordFlags::LIGHTNING),
        ("Chaos", KeywordFlags::CHAOS),
        ("Aura", KeywordFlags::AURA),
        ("AppliesCurse", KeywordFlags::CURSE),
        ("Warcry", KeywordFlags::WARCRY),
        ("Movement", KeywordFlags::MOVEMENT),
        ("Vaal", KeywordFlags::VAAL),
    ];
    TYPE_KEYWORDS
        .into_iter()
        .filter(|(name, _)| types.contains(*name))
        .fold(KeywordFlags::NONE, |all, (_, keyword)| all | keyword)
}

/// Maps active skill types onto `KeywordFlags`, preserving `initial` bits.
pub(in crate::calc) fn skill_keywords(
    types: &BTreeSet<String>,
    initial: KeywordFlags,
) -> KeywordFlags {
    const FLAG_KEYWORDS: [(&str, KeywordFlags); 7] = [
        ("Minion", KeywordFlags::MINION),
        ("Brand", KeywordFlags::BRAND),
        ("Totem", KeywordFlags::TOTEM),
        ("SummonsTotem", KeywordFlags::TOTEM),
        ("Trapped", KeywordFlags::TRAP),
        ("RemoteMined", KeywordFlags::MINE),
        ("Damage", KeywordFlags::HIT),
    ];
    let is_attack = types.contains("Attack");
    FLAG_KEYWORDS
        .into_iter()
        .filter(|(name, _)| (*name != "Damage" || !is_attack) && types.contains(*name))
        .fold(initial | type_keywords(types), |all, (_, keyword)| {
            all | keyword
        })
}

/// An active skill and the socketed gem that grants it.
#[derive(Debug, Clone)]
pub(in crate::calc) struct ActiveGem<'a> {
    pub(in crate::calc) effect: GemEffect<'a>,
    pub(in crate::calc) spec: &'a GemSpec,
}

/// An enabled socket group: active skills and the supports linked to them.
#[derive(Debug, Clone)]
pub(in crate::calc) struct GemGroup<'a> {
    /// Slot of the gems. `None` for a skill that an item grants.
    pub(in crate::calc) slot: Option<String>,
    pub(in crate::calc) spec: &'a SkillGroup,
    pub(in crate::calc) actives: Vec<ActiveGem<'a>>,
    /// Gem names in socket order, including disabled gems. The curse priority reads the socket
    /// of the gem with the name of the curse.
    pub(in crate::calc) gem_names: Vec<String>,
    pub(in crate::calc) supports: Vec<GemEffect<'a>>,
}

/// Returns true when a skill has any `GlobalEffect` modifier in its `stat_map` or `base_mods`
/// (`hasGlobalEffect`, `Data.lua:1048-1062`). Skill types do not count.
#[must_use]
pub fn has_global_effect(skill: &SkillDef) -> bool {
    let is_global = |t: &StatModTemplate| t.tags.iter().any(|tag| tag.tag_type == "GlobalEffect");
    skill.base_mods.iter().any(is_global)
        || skill.stat_sets.iter().any(|ss| {
            ss.stat_map.values().any(|mapping| {
                mapping
                    .mods
                    .iter()
                    .chain(mapping.groups.iter().flat_map(|g| &g.mods))
                    .any(is_global)
            })
        })
}

fn gem_matches_target(gem: &GemDef, target: &str) -> bool {
    gem.granted_effect_id.eq_ignore_ascii_case(target)
        || gem
            .secondary_granted_effect_id
            .as_deref()
            .is_some_and(|sec| sec.eq_ignore_ascii_case(target))
}

fn gem_matches_spec(gem: &GemDef, spec: &GemSpec) -> bool {
    if spec.skill_id.is_none() && spec.variant_id.is_none() {
        return true;
    }
    [spec.skill_id.as_deref(), spec.variant_id.as_deref()]
        .into_iter()
        .flatten()
        .any(|target| gem_matches_target(gem, target))
}

fn find_gem_by_effect<'a>(
    data: &'a GameDataBundle,
    target: &str,
    name_spec: &str,
) -> Option<&'a GemDef> {
    let pick = |predicate: fn(&GemDef, &str) -> bool| {
        let mut iter = data.gems.iter().filter(|g| predicate(g, target));
        let first = iter.next()?;
        std::iter::once(first)
            .chain(iter)
            .find(|g| g.name.eq_ignore_ascii_case(name_spec))
            .or(Some(first))
    };
    pick(|g, t| g.granted_effect_id.eq_ignore_ascii_case(t)).or_else(|| {
        pick(|g, t| {
            g.secondary_granted_effect_id
                .as_deref()
                .is_some_and(|sec| sec.eq_ignore_ascii_case(t))
        })
    })
}

/// The transfigured version of the gem `id` that the variant id names. Builds store the id of the
/// base gem for both.
fn transfigured_gem<'a>(
    data: &'a GameDataBundle,
    id: &str,
    variant_id: Option<&str>,
) -> Option<&'a GemDef> {
    let suffix = ["AltX", "AltY"]
        .into_iter()
        .find(|suffix| variant_id.is_some_and(|variant| variant.ends_with(suffix)))?;
    data.gem_by_id(&format!("{id}{suffix}"))
}

/// Resolves the [`GemDef`] for a build gem, honoring variant/skill overrides when `gem_id`
/// points to a shared or legacy base gem (`SkillsTab.lua:462-486`, `CalcSetup.lua:19-30`).
pub(in crate::calc) fn resolve_gem<'a>(
    data: &'a GameDataBundle,
    spec: &GemSpec,
) -> Option<&'a GemDef> {
    let by_id = spec.gem_id.as_deref().and_then(|id| {
        transfigured_gem(data, id, spec.variant_id.as_deref()).or_else(|| data.gem_by_id(id))
    });
    if let Some(gem) = by_id
        && gem_matches_spec(gem, spec)
    {
        return Some(gem);
    }
    let by_name = data.gem_by_name(&spec.name_spec);
    if let Some(gem) = by_name
        && gem_matches_spec(gem, spec)
    {
        return Some(gem);
    }
    for target in [spec.variant_id.as_deref(), spec.skill_id.as_deref()]
        .into_iter()
        .flatten()
    {
        if let Some(gem) = find_gem_by_effect(data, target, &spec.name_spec) {
            return Some(gem);
        }
    }
    by_id.or(by_name)
}

/// Adds the `mana_multiplier` of a support gem level as a local `SupportManaMultiplier MORE`
/// modifier, and the mana that the level reserves (`CalcActiveSkill.lua:558-565`).
pub(in crate::calc) fn add_support_level_mods(db: &mut ModDB<'_>, support: &GemEffect<'_>) {
    const RESERVATION: &str = "manaReservationPercent";
    let Some(level) = support.level_def() else {
        return;
    };
    if let Some(reserved) = level.reservation.get(RESERVATION) {
        db.add_mod(skill_data(RESERVATION, ModValue::Number(*reserved)));
    }
    if let Some(mult) = level.mana_multiplier {
        db.add_mod(
            Mod::number("SupportManaMultiplier", ModType::More, mult)
                .with_source(&format!("Skill:{}", support.skill.name)),
        );
    }
}

/// Adds the player versus player damage modifier of the level of an active skill or support
/// (`CalcActiveSkill.lua`).
pub(in crate::calc) fn add_pvp_level_mod(db: &mut ModDB<'_>, gem: &GemEffect<'_>) {
    if let Some(value) = gem
        .level_def()
        .and_then(|level| level.pvp_damage_multiplier)
    {
        db.add_mod(
            Mod::number("PvpDamageMultiplier", ModType::More, value)
                .with_source(&format!("Skill:{}", gem.skill.name)),
        );
    }
}

pub(in crate::calc) fn resolve_gem_skills<'a>(
    data: &'a GameDataBundle,
    spec: &GemSpec,
) -> Vec<(&'a SkillDef, bool)> {
    let gem = resolve_gem(data, spec);
    if let Some(gem) = gem
        && let Some(sec_id) = gem.secondary_granted_effect_id.as_deref()
    {
        let mut out = Vec::new();
        if let Some(primary) = data.skill_by_id(&gem.granted_effect_id) {
            out.push((primary, spec.enable_global1));
        }
        if let Some(secondary) = data.skill_by_id(sec_id) {
            out.push((secondary, spec.enable_global2));
        }
        return out;
    }
    let skill = spec
        .skill_id
        .as_deref()
        .and_then(|id| data.skill_by_id(id))
        .or_else(|| gem.and_then(|g| data.skill_for_gem(g)));
    skill
        .into_iter()
        .map(|s| (s, spec.enable_global1))
        .collect()
}

/// The active skill set of the build, or the first one.
pub(in crate::calc) fn active_skill_set(
    doc: &pob_core::build_xml::BuildDocument,
) -> Option<&pob_core::build_xml::SkillSet> {
    let first = doc.skill_sets.first();
    let active = doc
        .skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set);
    active.or(first)
}

/// Name of the gem of a socket (`gemData.name`), or the name of the gem spec.
fn gem_name<'a>(data: &'a GameDataBundle, spec: &'a GemSpec) -> &'a str {
    resolve_gem(data, spec).map_or(spec.name_spec.as_str(), |gem| gem.name.as_str())
}

/// Gem tags of a socket, which `calcLib.gemIsType` matches gem property keywords against.
pub(in crate::calc) fn gem_tags<'a>(data: &'a GameDataBundle, spec: &GemSpec) -> &'a [String] {
    resolve_gem(data, spec).map_or(&[], |gem| gem.tags.as_slice())
}

fn collect_group<'a>(socketing: Socketing<'a, '_>, group: &'a SkillGroup) -> GemGroup<'a> {
    let data = socketing.data;
    let mut out = GemGroup {
        slot: gem_slot(group),
        spec: group,
        actives: Vec::new(),
        gem_names: group
            .gems
            .iter()
            .map(|spec| gem_name(data, spec).to_owned())
            .collect(),
        supports: group_supports(socketing, group),
    };
    for (index, spec) in group.gems.iter().enumerate().filter(|(_, s)| s.enabled) {
        for (skill, global_enabled) in resolve_gem_skills(data, spec) {
            if skill.is_support || (has_global_effect(skill) && !global_enabled) {
                continue;
            }
            let (level, quality) = socketing.level_and_quality((group, index), skill);
            out.actives.push(ActiveGem {
                spec,
                effect: GemEffect {
                    skill,
                    level,
                    quality,
                    enable_global: global_enabled,
                    skill_part: gem_skill_part(skill, spec),
                    skill_mine_count: spec.skill_mine_count,
                    skill_stage_count: spec.skill_stage_count,
                    actor_level: None,
                    tags: if group.source.is_none() {
                        gem_tags(data, spec)
                    } else {
                        &[]
                    },
                    source: Some(spec),
                },
            });
        }
    }
    out
}

/// Slot name used to match item modifiers. Swap weapons use the names of the main slots
/// (`CalcSetup.lua:1688`).
pub(in crate::calc) fn effective_slot(slot: &str) -> String {
    slot.replace(" Swap", "")
}

/// Returns `true` when the socket group slot belongs to the active weapon set.
#[must_use]
pub fn slot_in_active_set(slot: Option<&str>, use_second_weapon_set: bool) -> bool {
    let Some(slot) = slot else {
        return true;
    };
    let is_swap = if slot.starts_with("Weapon 1 Swap") || slot.starts_with("Weapon 2 Swap") {
        Some(true)
    } else if slot.starts_with("Weapon 1") || slot.starts_with("Weapon 2") {
        Some(false)
    } else {
        None
    };
    is_swap.is_none_or(|swap| swap == use_second_weapon_set)
}

/// Returns `true` when the active item set uses the second weapon set.
#[must_use]
pub fn use_second_weapon_set(doc: &pob_core::build_xml::BuildDocument) -> bool {
    doc.item_sets
        .iter()
        .find(|set| set.id == doc.active_item_set)
        .or_else(|| doc.item_sets.first())
        .is_some_and(|set| set.use_second_weapon_set)
}

/// Collects the groups whose skills upstream creates, including gem level and quality bonuses:
/// the main group, also when it is disabled or in the other weapon set, and the enabled groups of
/// the active weapon set (`CalcSetup.lua:1826`).
pub(in crate::calc) fn enabled_groups<'a>(env: &Env<'a>) -> Vec<GemGroup<'a>> {
    skill_groups(env.doc)
        .map(|(_, group)| collect_group(env.socketing(), group))
        .collect()
}

fn effectiveness(skill: &SkillDef, actor_level: f64, scale: &Poe1GameConstants) -> f64 {
    (scale.skill_damage_base_effectiveness
        + scale.skill_damage_incremental_effectiveness * (actor_level - 1.0))
        * skill.base_effectiveness.unwrap_or(1.0)
        * (1.0 + skill.incremental_effectiveness.unwrap_or(0.0)).powf(actor_level - 1.0)
}

fn add_quality_stats(gem: &GemEffect<'_>, stats: &mut BTreeMap<String, f64>) {
    if gem.quality == 0 {
        return;
    }
    for q in &gem.skill.quality_stats {
        if !q.stat_set_indexes.is_empty() && !q.stat_set_indexes.contains(&0) {
            continue;
        }
        let added = (q.per_quality * f64::from(gem.quality)).trunc();
        if added != 0.0 {
            *stats.entry(q.stat.clone()).or_insert(0.0) += added;
        }
    }
}

fn add_set_level_stats(
    gem: &GemEffect<'_>,
    set: &StatSetDef,
    constants: &Poe1Constants,
    stats: &mut BTreeMap<String, f64>,
) {
    let Some(level) = set
        .levels
        .iter()
        .find(|l| l.level == gem.level)
        .or_else(|| set.levels.iter().rfind(|l| l.level <= gem.level))
        .or_else(|| set.levels.first())
    else {
        return;
    };
    let requirement = gem.level_def().map_or(1, |l| l.level_requirement);
    let actor = gem
        .actor_level
        .map(f64::from)
        .or(level.actor_level)
        .unwrap_or_else(|| f64::from(requirement));
    for (index, key) in set.stat_keys.iter().enumerate() {
        let raw = level.values.get(index).copied().unwrap_or(1.0);
        let kind = level.stat_interpolation.get(index).copied().unwrap_or(1);
        let value = match kind {
            EFFECTIVENESS_INTERPOLATION => {
                round(effectiveness(gem.skill, actor, &constants.game_constants) * raw)
            }
            LINEAR_INTERPOLATION => interpolated(gem.skill, set, level.level, index, actor),
            _ => raw,
        };
        *stats.entry(key.clone()).or_insert(0.0) += value;
    }
}

/// Value of the stat `index` of `set` between `level` and the next one, at the level `actor` of
/// the actor.
fn interpolated(skill: &SkillDef, set: &StatSetDef, level: u32, index: usize, actor: f64) -> f64 {
    let value = |at: usize| set.levels[at].values.get(index).copied().unwrap_or(1.0);
    let last = set.levels.len() - 1;
    let current = set
        .levels
        .iter()
        .position(|l| l.level == level)
        .unwrap_or(0);
    let Some(prev) = (current + 1).min(last).checked_sub(1) else {
        return round(value(current));
    };
    let requirement = |at: usize| {
        let found = skill
            .levels
            .iter()
            .find(|l| l.level == set.levels[at].level);
        f64::from(found.map_or(1, |l| l.level_requirement))
    };
    let (low, high) = (requirement(prev), requirement(prev + 1));
    round(value(prev) + (value(prev + 1) - value(prev)) * (actor - low) / (high - low))
}

/// Stat values of a gem level and quality (`calcLib.buildSkillInstanceStats`).
pub(in crate::calc) fn level_stats(
    gem: &GemEffect<'_>,
    constants: &Poe1Constants,
) -> BTreeMap<String, f64> {
    let mut stats = BTreeMap::new();
    add_quality_stats(gem, &mut stats);
    let Some(set) = gem.skill.stat_sets.first() else {
        return stats;
    };
    add_set_level_stats(gem, set, constants, &mut stats);
    for constant in &set.constant_stats {
        *stats.entry(constant.key.clone()).or_insert(0.0) += constant.value;
    }
    stats
}

/// Adds the stats that items and passives give to the skill of `cfg` (`ExtraSkillStat`).
pub(in crate::calc) fn add_extra_stats(
    stats: &mut BTreeMap<String, f64>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) {
    for value in db.list(&["ExtraSkillStat"], cfg) {
        if let ModValue::ListEntry(entry) = value
            && let Some(ModValue::Text(key)) = entry.get("key")
            && let Some(value) = entry.get("value").and_then(ModValue::as_number)
        {
            *stats.entry(key.clone()).or_insert(0.0) += value;
        }
    }
}

#[cfg(test)]
mod tests;
