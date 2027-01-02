//! Support gem linking, level/quality bonuses, and gem stat-set matching (`CalcActiveSkill.lua`).

mod effect_levels;
mod gem_states;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};
use pob_data_gen::constants::{Poe2Constants, StatModTemplate};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef};
use serde_json::Value;

pub(in crate::calc) use self::effect_levels::effect_level_cfg;
pub use self::gem_states::gem_states;
use super::super::stat_map;
use super::{
    MinionUse, SkillSetup, active_skill_set, gem_def, gem_skill, group_active_skills,
    instance_stats,
};
use crate::mod_parser::with_gem_types;

/// Evaluates a skill type postfix expression (`calcLib.doesTypeExpressionMatch`).
fn does_type_expression_match(
    check_types: &[String],
    types: &BTreeSet<String>,
    minion_types: &[String],
) -> bool {
    let mut stack: Vec<bool> = Vec::new();
    for token in check_types {
        match token.as_str() {
            "OR" => {
                let b = stack.pop().unwrap_or(false);
                if let Some(a) = stack.last_mut() {
                    *a |= b;
                }
            }
            "AND" => {
                let b = stack.pop().unwrap_or(false);
                if let Some(a) = stack.last_mut() {
                    *a &= b;
                }
            }
            "NOT" => {
                if let Some(a) = stack.last_mut() {
                    *a = !*a;
                }
            }
            name => {
                stack.push(types.contains(name) || minion_types.iter().any(|kind| kind == name));
            }
        }
    }
    stack.into_iter().any(|b| b)
}

/// Returns whether `support` can support a skill with `types` whose minions use skills with
/// `minion_types` (`canGrantedEffectSupportActiveSkill`).
fn can_support(support: &SkillDef, types: &BTreeSet<String>, minion_types: &[String]) -> bool {
    if !support.exclude_skill_types.is_empty()
        && does_type_expression_match(&support.exclude_skill_types, types, &[])
    {
        return false;
    }
    let minion_types = if support.ignore_minion_types {
        &[]
    } else {
        minion_types
    };
    support.require_skill_types.is_empty()
        || does_type_expression_match(&support.require_skill_types, types, minion_types)
}

/// Whether `support` supports the skill `active` on its own, without the skill types that other
/// supports add.
#[must_use]
pub fn supports_skill(support: &SkillDef, active: &SkillDef) -> bool {
    let types = active.skill_types.iter().cloned().collect();
    can_support(support, &types, &active.minion_skill_types)
}

/// Support effects of a gem. Meta gems also grant their additional support effects to the
/// other skills of the group.
fn support_effects<'a>(
    data: &'a GameDataBundle,
    gem: &'a GemSpec,
) -> Vec<(&'a SkillDef, &'a GemSpec)> {
    let granted = gem_def(data, gem)
        .into_iter()
        .flat_map(|def| def.additional_granted_effect_ids.iter())
        .filter_map(|id| data.skill_by_id(id));
    gem_skill(data, gem)
        .into_iter()
        .chain(granted)
        .filter(|s| s.is_support)
        .map(|s| (s, gem))
        .collect()
}

pub(super) fn enabled_supports<'a>(
    group_gems: &'a [GemSpec],
    data: &'a GameDataBundle,
) -> impl Iterator<Item = (&'a SkillDef, &'a GemSpec)> {
    group_gems
        .iter()
        .filter(|g| g.enabled)
        .flat_map(|g| support_effects(data, g))
}

/// The enabled supports of a group that can apply (`CalcSetup.lua:583-626`). Of equal supports,
/// the one with the highest level and quality applies. A support replaces each earlier support
/// that shares a family with it, so it applies twice when it replaces two supports.
pub(super) fn support_candidates<'a>(
    group_gems: &'a [GemSpec],
    data: &'a GameDataBundle,
) -> Vec<(&'a SkillDef, &'a GemSpec)> {
    let rank = |gem: &GemSpec| (gem.level.unwrap_or(1), gem.quality.unwrap_or(0));
    let mut best: Vec<(&SkillDef, &GemSpec)> = Vec::new();
    for (support, gem) in enabled_supports(group_gems, data) {
        let mut add = true;
        for other in &mut best {
            if other.0.id == support.id {
                add = false;
                if rank(gem) > rank(other.1) {
                    *other = (support, gem);
                }
                break;
            }
            if support
                .gem_families
                .iter()
                .any(|family| other.0.gem_families.contains(family))
            {
                add = false;
                *other = (support, gem);
            }
        }
        if add {
            best.push((support, gem));
        }
    }
    best
}

/// Links the supports of a minion skill. They match the types of the skill that summons the minion
/// (`CalcTools.lua:121-133`).
pub(super) fn link_minion_supports<'a>(
    group_gems: &'a [GemSpec],
    data: &'a GameDataBundle,
    minion: &MinionUse<'_>,
    types: &mut BTreeSet<String>,
) -> Vec<(&'a SkillDef, &'a GemSpec)> {
    let mut candidates = support_candidates(group_gems, data);
    candidates.retain(|(support, _)| {
        can_support(
            support,
            minion.summon_types,
            &minion.summon.minion_skill_types,
        )
    });
    types.extend(
        candidates
            .iter()
            .flat_map(|(support, _)| support.add_skill_types.iter().cloned()),
    );
    candidates
}

/// Links compatible supports from `group_gems` to `skill`. A fixpoint loop adds the types of the
/// supports to `types` first (`CalcActiveSkill.lua:187-237`).
pub(in crate::calc) fn link_supports<'a>(
    group_gems: &'a [GemSpec],
    data: &'a GameDataBundle,
    skill: &SkillDef,
    types: &mut BTreeSet<String>,
) -> Vec<(&'a SkillDef, &'a GemSpec)> {
    let candidates = support_candidates(group_gems, data);
    let mut added = vec![false; candidates.len()];
    loop {
        let mut progress = false;
        for (i, (support, _)) in candidates.iter().enumerate() {
            if !added[i] && can_support(support, types, &skill.minion_skill_types) {
                added[i] = true;
                types.extend(support.add_skill_types.iter().cloned());
                progress = true;
            }
        }
        if !progress {
            break;
        }
    }
    // The types that a support adds can exclude a support that matched before them.
    let mut linked = candidates;
    linked.retain(|(support, _)| can_support(support, types, &skill.minion_skill_types));
    linked
}

fn gem_matches_tag(tag_name: &str, active_gem: Option<&GemDef>, active_skill: &SkillDef) -> bool {
    let lower = tag_name.to_ascii_lowercase();
    active_gem.is_some_and(|g| g.tags.iter().any(|t| t.eq_ignore_ascii_case(&lower)))
        || active_skill
            .skill_types
            .iter()
            .any(|t| t.eq_ignore_ascii_case(tag_name))
}

fn gem_matches_template(
    tpl: &StatModTemplate,
    active_gem: Option<&GemDef>,
    active_skill: &SkillDef,
    support_count: f64,
) -> bool {
    if tpl.name != "SupportedGemProperty" || tpl.mod_type != "LIST" {
        return false;
    }
    if tpl.value.get("keyword").and_then(Value::as_str) != Some("grants_active_skill") {
        return false;
    }
    tpl.tags.iter().all(|t| {
        if stat_map::text(t, "var") == Some("SupportCount") {
            // Upstream only counts the supports of these modifiers for an exact threshold.
            return t.fields.get("threshold").and_then(Value::as_f64) == Some(support_count);
        }
        if t.tag_type != "GemTag" {
            return false;
        }
        let mut list = stat_map::names(t, "gemTagList");
        list.extend(stat_map::text(t, "gemTag").map(str::to_owned));
        list.iter()
            .any(|tag| gem_matches_tag(tag, active_gem, active_skill))
    })
}

fn collect_support_bonuses(
    support: &SkillDef,
    (level, quality): (u32, u32),
    active_gem: Option<&GemDef>,
    active_skill: &SkillDef,
    constants: &Poe2Constants,
    (include_alt_quality, base_eff): (bool, f64),
    support_count: f64,
) -> (f64, f64) {
    let Some(set) = support.stat_sets.first() else {
        return (0.0, 0.0);
    };
    let stats = instance_stats(
        support,
        set,
        level,
        quality,
        include_alt_quality,
        base_eff,
        None,
    );
    let mut level_bonus = 0.0;
    let mut quality_bonus = 0.0;
    for (stat, val) in stats {
        let Some(mapping) = set
            .stat_map
            .get(&stat)
            .or_else(|| constants.skill_stat_map.get(&stat))
        else {
            continue;
        };
        let scaled = mapping.scaled_value(val);
        for tpl in &mapping.mods {
            if !gem_matches_template(tpl, active_gem, active_skill, support_count) {
                continue;
            }
            match tpl.value.get("key").and_then(Value::as_str) {
                Some("level") => level_bonus += scaled,
                Some("quality") => quality_bonus += scaled,
                _ => {}
            }
        }
    }
    (level_bonus, quality_bonus)
}

/// Computes `(level_bonus, quality_bonus)` granted to the active gem by linked supports.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Gem quality bonuses are small non-negative integers."
)]
pub(super) fn support_gem_bonuses(
    linked: &[(&SkillDef, &GemSpec)],
    active_skill: &SkillDef,
    active_spec: Option<&GemSpec>,
    (data, level_db): (&GameDataBundle, &dyn ModStore),
    constants: &Poe2Constants,
    include_alt_quality: bool,
    base_eff: f64,
) -> (f64, u32) {
    let active_gem = active_spec.and_then(|g| gem_def(data, g));
    // The hidden supports of meta gems do not count.
    let support_count = linked
        .iter()
        .filter(|(_, spec)| gem_skill(data, spec).is_some_and(|skill| skill.is_support))
        .count();
    let support_count = f64::from(u32::try_from(support_count).unwrap_or(u32::MAX));
    let mut level_bonus = 0.0;
    let mut quality_bonus = 0.0;
    for (support, spec) in linked {
        let level = support_level(support, spec, data, level_db);
        let (dl, dq) = collect_support_bonuses(
            support,
            (level, spec.quality.unwrap_or(0)),
            active_gem,
            active_skill,
            constants,
            (include_alt_quality, base_eff),
            support_count,
        );
        level_bonus += dl;
        quality_bonus += dq;
    }
    (level_bonus, quality_bonus.max(0.0).trunc() as u32)
}

/// Level of a gem instance with its corruption level, with a floor of 1 (`CalcSetup.lua:2297`).
pub(in crate::calc) fn instance_level(gem: &GemSpec) -> i32 {
    (gem.level.unwrap_or(1).cast_signed() + gem.corrupt_level).max(1)
}

/// Level of a gem instance with `bonus` levels, which can be higher than the levels that the skill
/// defines.
fn uncapped_gem_level(gem: Option<&GemSpec>, bonus: f64) -> f64 {
    (f64::from(gem.map_or(1, instance_level)) + bonus).max(1.0)
}

/// Difference between the level that a support-granted skill inherits from its supported skill
/// and the level of the granting support gem. The skill inherits the level of the supported gem
/// with `supported_bonus` levels, before the limit of the supported skill and without the
/// corruption level, with a floor of 1 (`CalcActiveSkill.lua:474`).
pub(in crate::calc) fn inherited_level_offset(
    supported_bonus: f64,
    supported_gem: Option<&GemSpec>,
    support_gem: &GemSpec,
) -> f64 {
    let corrupt = supported_gem.map_or(0, |gem| gem.corrupt_level);
    let level = uncapped_gem_level(supported_gem, supported_bonus);
    (level - f64::from(corrupt)).max(1.0) - f64::from(instance_level(support_gem))
}

/// Level of a support effect: the gem level modifiers of the player apply when they match the gem
/// that grants the support (`CalcSetup.lua:647`), such as the Blasphemy support of the Blasphemy
/// gem with `+3 to Level of all Blasphemy Skills`.
pub(in crate::calc) fn support_level(
    support: &SkillDef,
    gem: &GemSpec,
    data: &GameDataBundle,
    level_db: &dyn ModStore,
) -> u32 {
    let cfg = with_gem_types(EvalConfig::default(), gem_def(data, gem));
    let bonus = level_db.sum(ModType::Base, &["GemLevel"], &cfg);
    gem_level(support, Some(gem), bonus)
}

/// Level of a gem instance with `bonus` levels, kept inside the levels that the skill defines.
pub(in crate::calc) fn gem_level(skill: &SkillDef, gem: Option<&GemSpec>, bonus: f64) -> u32 {
    let wanted = uncapped_gem_level(gem, bonus);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The value is clamped to 1..=40."
    )]
    let wanted = wanted.min(40.0).round() as u32;
    let highest = skill.levels.iter().map(|l| l.level).max().unwrap_or(1);
    let level = wanted.min(highest).max(1);
    // A skill without the level, such as one with only level 20, has its first level.
    match skill.levels.first() {
        Some(first) if first.level > level => first.level,
        _ => level,
    }
}

/// Returns a copy of `doc` where the granted gem of item, tree, and default attack socket groups is
/// not corrupted. Upstream resets `corrupted` and `corruptLevel` of the granted gem
/// (`CalcSetup.lua:2005-2006`) and skips the corruption mods of `fromItem` and `fromTree` gems
/// (`CalcActiveSkill.lua:799`). The socketed gems after it keep their corruption. `None` when no
/// such gem is corrupted.
pub(in crate::calc) fn without_granted_corruption(doc: &BuildDocument) -> Option<BuildDocument> {
    let is_granted = |group: &SkillGroup| {
        group.source.as_deref().is_some_and(|source| {
            source.starts_with("Item") || source.starts_with("Tree") || source == "Default Attack"
        })
    };
    let needs_fix = doc.skill_sets.iter().any(|set| {
        set.groups.iter().any(|group| {
            is_granted(group)
                && group
                    .gems
                    .first()
                    .is_some_and(|gem| gem.corrupted || gem.corrupt_level != 0)
        })
    });
    if !needs_fix {
        return None;
    }
    let mut fixed = doc.clone();
    for group in fixed.skill_sets.iter_mut().flat_map(|set| &mut set.groups) {
        if is_granted(group)
            && let Some(gem) = group.gems.first_mut()
        {
            gem.corrupted = false;
            gem.corrupt_level = 0;
        }
    }
    Some(fixed)
}

/// Adds `GemCorruptionLevel` and the `GemCorrupted` skill condition of a corrupted gem
/// (`CalcActiveSkill.lua:794-797`).
pub(super) fn add_corruption_mods(gem: &GemSpec, setup: &mut SkillSetup) {
    if !gem.corrupted {
        return;
    }
    setup.gem_corrupted = true;
    setup.mods.push(
        Mod::number(
            "GemCorruptionLevel",
            ModType::Base,
            f64::from(gem.corrupt_level),
        )
        .with_source("Corruption"),
    );
}

/// Returns a copy of `doc` where every gem has `bonus` more quality, for the
/// `+#% to Quality of all Skills` modifiers (`GemProperty` with `keyword="all"`,
/// `ModCache.lua:252`). Quality does not go below zero. `None` when the bonus is zero. A skill
/// without a gem, such as Thorns, keeps its quality: upstream applies the modifiers only to an
/// instance with gem data (`CalcSetup.lua:2359-2361`).
///
/// `ModCache` has `keyword="all"` only for +2, +4, +5, +7, +8 and +10. Other values parse with
/// `keyword="grants_active_skill"` (`ModParser.lua:3535`), which matches the same gems, so one
/// path covers all values. Upstream does not clamp at zero (`CalcSetup.lua:569`) and boosts
/// tree-granted gems too; neither has a visible effect on `PoE` 2 supports.
pub(in crate::calc) fn with_global_quality(
    doc: &BuildDocument,
    data: &GameDataBundle,
    bonus: f64,
) -> Option<BuildDocument> {
    // Quality is a whole number of percent.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the bonus is a small whole percent"
    )]
    let bonus = bonus.round() as i64;
    if bonus == 0 {
        return None;
    }
    let mut boosted = doc.clone();
    for set in &mut boosted.skill_sets {
        for group in &mut set.groups {
            let from_item = group
                .source
                .as_deref()
                .is_some_and(|source| source.starts_with("Item:"));
            for gem in &mut group.gems {
                let eligible = gem_def(data, gem).is_some()
                    || (from_item && gem_skill(data, gem).is_some_and(|s| s.levels.len() > 1));
                if eligible {
                    let quality = (i64::from(gem.quality.unwrap_or(0)) + bonus).max(0);
                    gem.quality = Some(u32::try_from(quality).unwrap_or(u32::MAX));
                }
            }
        }
    }
    Some(boosted)
}

/// Skill ids of the support gems that can support a skill of socket group `group_index` of the
/// active skill set and are not in the group yet, sorted and without duplicates.
///
/// A support qualifies when it can support an active skill of the group with the skill types after
/// the enabled supports of the group are linked. Supports that an enabled gem of the group grants
/// are excluded. The list is empty when the group does not exist or has no enabled active skill.
#[must_use]
pub fn compatible_support_skill_ids(
    doc: &BuildDocument,
    group_index: usize,
    data: &GameDataBundle,
) -> Vec<String> {
    if group_index >= active_skill_set(doc).map_or(0, |set| set.groups.len()) {
        return Vec::new();
    }
    let Some(group) = active_skill_set(doc).and_then(|set| set.groups.get(group_index)) else {
        return Vec::new();
    };
    let targets = support_targets(group, data);
    if targets.is_empty() {
        return Vec::new();
    }
    let socketed: BTreeSet<&str> = enabled_supports(&group.gems, data)
        .map(|(support, _)| support.id.as_str())
        .collect();
    let ids: BTreeSet<&str> = data
        .gems
        .iter()
        .filter_map(|gem| data.skill_for_gem(gem).filter(|_| gem.is_support))
        .filter(|support| support.is_support && !socketed.contains(support.id.as_str()))
        .filter(|support| {
            targets
                .iter()
                .any(|(skill, types)| can_support(support, types, &skill.minion_skill_types))
        })
        .map(|support| support.id.as_str())
        .collect();
    ids.into_iter().map(str::to_owned).collect()
}

/// Each enabled active skill of a group, and its skill types after the enabled supports of the
/// group are linked.
fn support_targets<'a>(
    group: &'a SkillGroup,
    data: &'a GameDataBundle,
) -> Vec<(&'a SkillDef, BTreeSet<String>)> {
    group_active_skills(group, data)
        .map(|active| {
            let mut types = active.skill.skill_types.iter().cloned().collect();
            link_supports(&group.gems, data, active.skill, &mut types);
            (active.skill, types)
        })
        .collect()
}
