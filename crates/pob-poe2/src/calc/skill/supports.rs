//! Support gem linking, level/quality bonuses, and gem stat-set matching (`CalcActiveSkill.lua`).

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::mod_db::{Mod, ModType};
use pob_data_gen::constants::{GameConstantsBundle, StatModTemplate};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef};
use serde_json::Value;

use super::super::stat_map;
use super::{
    SkillSetup, active_skill_set, gem_def, gem_skill, group_active_skills, instance_stats,
};

/// Evaluates a skill type postfix expression (`calcLib.doesTypeExpressionMatch`).
fn does_type_expression_match(check_types: &[String], types: &BTreeSet<String>) -> bool {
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
            name => stack.push(types.contains(name)),
        }
    }
    stack.into_iter().any(|b| b)
}

/// Returns whether `support` can support a skill with `types`
/// (`canGrantedEffectSupportActiveSkill`).
pub(super) fn can_support(support: &SkillDef, types: &BTreeSet<String>) -> bool {
    can_support_types(support, types, types)
}

fn can_support_types(
    support: &SkillDef,
    active_types: &BTreeSet<String>,
    require_types: &BTreeSet<String>,
) -> bool {
    if !support.exclude_skill_types.is_empty()
        && does_type_expression_match(&support.exclude_skill_types, active_types)
    {
        return false;
    }
    support.require_skill_types.is_empty()
        || does_type_expression_match(&support.require_skill_types, require_types)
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

fn support_candidates<'a>(
    group_gems: &'a [GemSpec],
    data: &'a GameDataBundle,
) -> Vec<(&'a SkillDef, &'a GemSpec)> {
    group_gems
        .iter()
        .filter(|g| g.enabled)
        .flat_map(|g| support_effects(data, g))
        .collect()
}

/// Links a minion's supports using the summoning skill for exclusions. Requirements can also
/// match minion skill types (`CalcTools.lua:121-133`).
pub(super) fn link_minion_supports<'a>(
    group_gems: &'a [GemSpec],
    data: &'a GameDataBundle,
    summon_types: &BTreeSet<String>,
    types: &mut BTreeSet<String>,
) -> Vec<(&'a SkillDef, &'a GemSpec)> {
    let require_types = summon_types.union(types).cloned().collect();
    let mut candidates = support_candidates(group_gems, data);
    candidates.retain(|(support, _)| can_support_types(support, summon_types, &require_types));
    types.extend(
        candidates
            .iter()
            .flat_map(|(support, _)| support.add_skill_types.iter().cloned()),
    );
    candidates
}

/// Links compatible supports from `group_gems` in a fixpoint loop and updates `types`.
pub(in crate::calc) fn link_supports<'a>(
    group_gems: &'a [GemSpec],
    data: &'a GameDataBundle,
    types: &mut BTreeSet<String>,
) -> Vec<(&'a SkillDef, &'a GemSpec)> {
    let candidates = support_candidates(group_gems, data);
    let mut added = vec![false; candidates.len()];
    loop {
        let mut progress = false;
        for (i, (support, _)) in candidates.iter().enumerate() {
            if !added[i] && can_support(support, types) {
                added[i] = true;
                types.extend(support.add_skill_types.iter().cloned());
                progress = true;
            }
        }
        if !progress {
            break;
        }
    }
    candidates
        .into_iter()
        .zip(added)
        .filter_map(|(pair, ok)| ok.then_some(pair))
        .collect()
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
) -> bool {
    if tpl.name != "SupportedGemProperty" || tpl.mod_type != "LIST" {
        return false;
    }
    if tpl.value.get("keyword").and_then(Value::as_str) != Some("grants_active_skill") {
        return false;
    }
    tpl.tags.iter().all(|t| {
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
    spec: &GemSpec,
    active_gem: Option<&GemDef>,
    active_skill: &SkillDef,
    constants: Option<&GameConstantsBundle>,
    include_alt_quality: bool,
    base_eff: f64,
) -> (f64, f64) {
    let Some(set) = support.stat_sets.first() else {
        return (0.0, 0.0);
    };
    let level = gem_level(support, Some(spec), 0.0);
    let quality = spec.quality.unwrap_or(0);
    let stats = instance_stats(support, set, level, quality, include_alt_quality, base_eff);
    let mut level_bonus = 0.0;
    let mut quality_bonus = 0.0;
    for (stat, val) in stats {
        let Some(mapping) = set
            .stat_map
            .get(&stat)
            .or_else(|| constants.and_then(|c| c.skill_stat(&stat)))
        else {
            continue;
        };
        let scaled = mapping.scaled_value(val);
        for tpl in &mapping.mods {
            if !gem_matches_template(tpl, active_gem, active_skill) {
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
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    include_alt_quality: bool,
    base_eff: f64,
) -> (f64, u32) {
    let active_gem = active_spec.and_then(|g| gem_def(data, g));
    let mut level_bonus = 0.0;
    let mut quality_bonus = 0.0;
    for (support, spec) in linked {
        let (dl, dq) = collect_support_bonuses(
            support,
            spec,
            active_gem,
            active_skill,
            constants,
            include_alt_quality,
            base_eff,
        );
        level_bonus += dl;
        quality_bonus += dq;
    }
    (level_bonus, quality_bonus.max(0.0).trunc() as u32)
}

/// Level of a gem instance with `bonus` levels, kept inside the levels that the skill defines.
/// The corruption level applies to the gem first, with a floor of 1 (`CalcSetup.lua:2297`).
pub(in crate::calc) fn gem_level(skill: &SkillDef, gem: Option<&GemSpec>, bonus: f64) -> u32 {
    let base = gem.map_or(1, |g| g.level.unwrap_or(1).cast_signed() + g.corrupt_level);
    let wanted = f64::from(base.max(1)) + bonus;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The value is clamped to 1..=40."
    )]
    let wanted = wanted.clamp(1.0, 40.0).round() as u32;
    let highest = skill.levels.iter().map(|l| l.level).max().unwrap_or(1);
    wanted.min(highest).max(1)
}

/// Returns a copy of `doc` where the gems of item, tree, and default attack socket groups are not
/// corrupted. Upstream resets `corrupted` and `corruptLevel` of granted gems
/// (`CalcSetup.lua:1947-1957`) and skips the corruption mods of `fromItem` and `fromTree` gems
/// (`CalcActiveSkill.lua:794`). `None` when no such gem is corrupted.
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
                    .iter()
                    .any(|gem| gem.corrupted || gem.corrupt_level != 0)
        })
    });
    if !needs_fix {
        return None;
    }
    let mut fixed = doc.clone();
    for group in fixed.skill_sets.iter_mut().flat_map(|set| &mut set.groups) {
        if is_granted(group) {
            for gem in &mut group.gems {
                gem.corrupted = false;
                gem.corrupt_level = 0;
            }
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
/// `ModCache.lua:252`). Quality does not go below zero. `None` when the bonus is zero.
///
/// `ModCache` has `keyword="all"` only for +2, +4, +5, +7, +8 and +10. Other values parse with
/// `keyword="grants_active_skill"` (`ModParser.lua:3535`), which matches the same gems, so one
/// path covers all values. Upstream does not clamp at zero (`CalcSetup.lua:569`) and boosts
/// tree-granted gems too; neither has a visible effect on `PoE` 2 supports.
pub(in crate::calc) fn with_global_quality(
    doc: &BuildDocument,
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
        for gem in set.groups.iter_mut().flat_map(|group| &mut group.gems) {
            let quality = (i64::from(gem.quality.unwrap_or(0)) + bonus).max(0);
            gem.quality = Some(u32::try_from(quality).unwrap_or(u32::MAX));
        }
    }
    Some(boosted)
}

/// Skill types that the exclusions and the requirements of a support check against.
struct SupportTarget {
    exclude_types: BTreeSet<String>,
    require_types: BTreeSet<String>,
}

impl SupportTarget {
    fn accepts(&self, support: &SkillDef) -> bool {
        can_support_types(support, &self.exclude_types, &self.require_types)
    }
}

/// Resolves `(adopted_doc, mapped_group_index)` after adopting legacy item-granted groups,
/// matching `evaluate_build`. Returns `None` when `group_index` is out of range.
fn adopt_for_group(
    doc: &BuildDocument,
    group_index: usize,
    data: &GameDataBundle,
) -> Option<(Option<BuildDocument>, usize)> {
    let groups = active_skill_set(doc)?.groups.as_slice();
    if group_index >= groups.len() {
        return None;
    }
    let main_matches = usize::try_from(doc.meta.main_socket_group)
        .ok()
        .and_then(|main| main.checked_sub(1))
        == Some(group_index);
    let adopted = if main_matches {
        super::with_adopted_legacy_groups(doc, data)
    } else {
        // Check without cloning first; only clone when the build actually has a legacy group.
        super::with_adopted_legacy_groups(doc, data).and_then(|_| {
            let mut target = doc.clone();
            target.meta.main_socket_group = u32::try_from(group_index + 1).ok()?;
            super::with_adopted_legacy_groups(&target, data)
        })
    };
    let Some(adopted) = adopted else {
        return Some((None, group_index));
    };
    let mapped = usize::try_from(adopted.doc.meta.main_socket_group)
        .ok()
        .and_then(|main| main.checked_sub(1))?;
    Some((Some(adopted.doc), mapped))
}

/// Skill ids of the support gems that can support a skill of socket group `group_index` of the
/// active skill set and are not in the group yet, sorted and without duplicates.
///
/// A support qualifies when it can support an active skill of the group, or a skill of a minion
/// that an active skill summons, with the skill types after the enabled supports of the group
/// are linked. Supports that an enabled gem of the group grants are excluded. Legacy item-granted
/// groups are adopted first so the check sees the same merged supports as `evaluate_build`. The
/// list is empty when the group does not exist or has no enabled active skill.
#[must_use]
pub fn compatible_support_skill_ids(
    doc: &BuildDocument,
    group_index: usize,
    data: &GameDataBundle,
) -> Vec<String> {
    let Some((adopted, mapped_index)) = adopt_for_group(doc, group_index, data) else {
        return Vec::new();
    };
    let effective_doc = adopted.as_ref().unwrap_or(doc);
    let groups = active_skill_set(effective_doc).map_or(&[][..], |set| set.groups.as_slice());
    let Some(group) = groups.get(mapped_index) else {
        return Vec::new();
    };
    let targets = support_targets(group, data);
    if targets.is_empty() {
        return Vec::new();
    }
    let socketed: BTreeSet<&str> = support_candidates(&group.gems, data)
        .into_iter()
        .map(|(support, _)| support.id.as_str())
        .collect();
    let ids: BTreeSet<&str> = data
        .gems
        .iter()
        .filter_map(|gem| data.skill_for_gem(gem).filter(|_| gem.is_support))
        .filter(|support| support.is_support && !socketed.contains(support.id.as_str()))
        .filter(|support| targets.iter().any(|target| target.accepts(support)))
        .map(|support| support.id.as_str())
        .collect();
    ids.into_iter().map(str::to_owned).collect()
}

/// Skills of the minions that `summon` creates.
fn minion_skills<'a>(data: &'a GameDataBundle, summon: &SkillDef) -> Vec<&'a SkillDef> {
    let mut skills = Vec::new();
    for minion in summon
        .minion_list
        .iter()
        .filter_map(|id| data.minions.get(id))
    {
        skills.extend(
            minion
                .skill_list
                .iter()
                .filter_map(|id| data.skill_by_id(id)),
        );
    }
    skills
}

/// Effective skill types of each enabled active skill of a group and of each skill of the
/// minions that they summon, after the enabled supports of the group are linked.
fn support_targets(group: &SkillGroup, data: &GameDataBundle) -> Vec<SupportTarget> {
    let mut targets = Vec::new();
    for active in group_active_skills(group, data) {
        let mut types: BTreeSet<String> = active.skill.skill_types.iter().cloned().collect();
        link_supports(&group.gems, data, &mut types);
        for minion_skill in minion_skills(data, active.skill) {
            let mut minion_types = minion_skill.skill_types.iter().cloned().collect();
            link_minion_supports(&group.gems, data, &types, &mut minion_types);
            targets.push(SupportTarget {
                exclude_types: types.clone(),
                require_types: types.union(&minion_types).cloned().collect(),
            });
        }
        targets.push(SupportTarget {
            exclude_types: types.clone(),
            require_types: types,
        });
    }
    targets
}
