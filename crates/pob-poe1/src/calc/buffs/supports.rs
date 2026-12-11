//! Support effects of a socket group: item `ExtraSupport` entries, the imbued support, and the
//! socketed support gems, deduplicated as upstream does.

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef};

use super::gems::{
    GemEffect, active_skill_set, can_support_types, effective_slot, gem_level, gem_tags,
    has_global_effect, link_supports, quality_bonus, resolve_gem_skills, slot_in_active_set,
    use_second_weapon_set,
};
use super::socket_quality;

/// A support granted by an item or an imbued support: no quality and global effects on.
fn granted_effect(skill: &SkillDef, level: u32) -> GemEffect<'_> {
    GemEffect {
        skill,
        level,
        quality: 0,
        enable_global: true,
        skill_part: None,
        skill_mine_count: None,
        skill_stage_count: None,
        skill_minion_item_set: None,
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "extra support gem levels are small non-negative integers"
)]
/// Extra support gems granted to a socket group by `ExtraSupport` modifiers (e.g. item mods).
/// Item-granted groups only get entries that apply to granted skills (`CalcSetup.lua:1737-1741`).
fn extra_supports<'a>(
    db: &dyn ModStore,
    data: &'a GameDataBundle,
    group: &SkillGroup,
) -> Vec<GemEffect<'a>> {
    let Some(slot) = group.slot.as_deref() else {
        return Vec::new();
    };
    let cfg = EvalConfig {
        slot_name: Some(effective_slot(slot)),
        ..EvalConfig::default()
    };
    db.list(&["ExtraSupport"], &cfg)
        .iter()
        .filter_map(|v| match v {
            ModValue::ListEntry(entry) => Some(entry),
            _ => None,
        })
        .filter(|entry| {
            group.source.is_none()
                || matches!(
                    entry.get("applies_to_granted_skills"),
                    Some(ModValue::Bool(true))
                )
        })
        .filter_map(|entry| {
            let level = entry.get("level")?.as_number()?.max(1.0).round() as u32;
            if let Some(ModValue::Text(id)) = entry.get("skillId") {
                let skill = support_by_id(data, id)?;
                return Some(vec![granted_effect(skill, level)]);
            }
            let Some(ModValue::Text(name)) = entry.get("name") else {
                return None;
            };
            let gem = data.gem_by_name(name).or_else(|| {
                data.gems
                    .iter()
                    .find(|g| g.is_support && g.name.eq_ignore_ascii_case(name))
            })?;
            let skills = gem_support_skills(data, gem);
            Some(skills.map(|skill| granted_effect(skill, level)).collect())
        })
        .flatten()
        .collect()
}

/// The support effect with the id, or the support version of the skill with the id.
fn support_by_id<'a>(data: &'a GameDataBundle, id: &str) -> Option<&'a SkillDef> {
    let effect = data.skill_by_id(id).filter(|skill| skill.is_support);
    effect.or_else(|| data.skill_by_id(&format!("Support{id}")))
}

/// Gem name without a trailing " Support", in lower case.
fn support_key(name: &str) -> String {
    let lower = name.to_lowercase();
    lower
        .strip_suffix(" support")
        .map_or_else(|| lower.clone(), str::to_owned)
}

/// Finds the support gem of an imbued support name (`SkillsTab.lua:1104-1110`). The name matches
/// with or without the " Support" suffix, ignoring case.
fn find_imbued_support<'a>(data: &'a GameDataBundle, name: &str) -> Option<&'a GemDef> {
    let wanted = support_key(name);
    data.gems
        .iter()
        .find(|gem| gem.is_support && support_key(&gem.name) == wanted)
}

/// Support effects of the imbued support of a socket group at level 1 and quality 0.
///
/// Upstream keeps one imbued gem for each raw slot, from the last group of the slot with a valid
/// support (`RebuildImbuedSupportBySlot`, `SkillsTab.lua:1520-1531`). A group applies it when it
/// has an imbued support itself and its swap-stripped slot names the slot (`CalcSetup.lua:1743`).
/// It also adds a support `secondaryGrantedEffect`.
fn imbued_supports<'a>(
    doc: &BuildDocument,
    data: &'a GameDataBundle,
    group: &SkillGroup,
) -> Vec<GemEffect<'a>> {
    let (Some(slot), Some(_)) = (group.slot.as_deref(), group.imbued_support.as_deref()) else {
        return Vec::new();
    };
    let slot = effective_slot(slot);
    let gem = active_skill_set(doc).and_then(|set| {
        set.groups
            .iter()
            .rev()
            .filter(|g| g.slot.as_deref() == Some(slot.as_str()))
            .find_map(|g| find_imbued_support(data, g.imbued_support.as_deref()?))
    });
    gem.into_iter()
        .flat_map(|gem| gem_support_skills(data, gem))
        .map(|skill| granted_effect(skill, 1))
        .collect()
}

/// Adds a support effect unless a better one of the same granted effect is present
/// (`addBestSupport`, `CalcSetup.lua:440-469`). The higher level wins and quality breaks a tie.
/// A `plusVersionOf` support replaces its base support, and a base support is dropped when its
/// plus version is present.
pub(in crate::calc) fn add_best_support<'a>(list: &mut Vec<GemEffect<'a>>, effect: GemEffect<'a>) {
    let mut add = true;
    for other in list.iter_mut() {
        if effect.skill.id == other.skill.id {
            add = false;
            if (effect.level, effect.quality) > (other.level, other.quality) {
                *other = effect.clone();
            }
            break;
        } else if effect.skill.plus_version_of.as_deref() == Some(other.skill.id.as_str()) {
            add = false;
            *other = effect.clone();
        } else if other.skill.plus_version_of.as_deref() == Some(effect.skill.id.as_str()) {
            add = false;
        }
    }
    if add {
        list.push(effect);
    }
}

/// True when `group` is a granted skill whose `noSupports` flag prevents supports from applying
/// (`CalcSetup.lua:1556, 1575, 1882`).
fn group_no_supports(data: &GameDataBundle, db: &dyn ModStore, group: &SkillGroup) -> bool {
    let Some(source) = group.source.as_deref() else {
        return false;
    };
    if source == "Explode" {
        return true;
    }
    let cfg = EvalConfig::default();
    db.tabulate(Some(ModType::List), &["ExtraSkill"], &cfg)
        .into_iter()
        .any(|tab| {
            if tab.source_mod.source.as_deref() != Some(source) {
                return false;
            }
            let ModValue::ListEntry(entry) = &tab.value else {
                return false;
            };
            if entry.get("noSupports") != Some(&ModValue::Bool(true)) {
                return false;
            }
            let Some(ModValue::Text(wanted)) = entry.get("skillName") else {
                return true;
            };
            group.gems.iter().any(|spec| {
                spec.name_spec.eq_ignore_ascii_case(wanted)
                    || spec
                        .skill_id
                        .as_deref()
                        .is_some_and(|id| id.eq_ignore_ascii_case(wanted))
                    || resolve_gem_skills(data, spec)
                        .into_iter()
                        .any(|(skill, _)| skill.name.eq_ignore_ascii_case(wanted))
            })
        })
}

/// Support effects that apply to the skills of a socket group. A skill granted by an item also
/// takes the supports of every other enabled group in the same slot, unless it has `noSupports`
/// (`CalcSetup.lua:1882-1901`).
pub(in crate::calc) fn group_supports<'a>(
    doc: &BuildDocument,
    data: &'a GameDataBundle,
    db: &dyn ModStore,
    group: &SkillGroup,
) -> Vec<GemEffect<'a>> {
    if group_no_supports(data, db, group) {
        return Vec::new();
    }
    let mut list = own_supports(doc, data, db, group);
    let (Some(slot), Some(_)) = (group.slot.as_deref(), group.source.as_deref()) else {
        return list;
    };
    let slot = effective_slot(slot);
    let use_second = use_second_weapon_set(doc);
    for other in active_skill_set(doc).iter().flat_map(|set| &set.groups) {
        let same_slot = other.slot.as_deref().map(effective_slot).as_deref() == Some(slot.as_str());
        if same_slot && other.enabled && slot_in_active_set(other.slot.as_deref(), use_second) {
            for effect in own_supports(doc, data, db, other) {
                add_best_support(&mut list, effect);
            }
        }
    }
    list
}

/// Support effects of the gems of one socket group in upstream order: `ExtraSupport` entries,
/// the imbued support, then the socketed gems. Each goes through [`add_best_support`].
fn own_supports<'a>(
    doc: &BuildDocument,
    data: &'a GameDataBundle,
    db: &dyn ModStore,
    group: &SkillGroup,
) -> Vec<GemEffect<'a>> {
    let effective = group.slot.as_deref().map(effective_slot);
    let slot = effective.as_deref();
    let mut list = Vec::new();
    for effect in extra_supports(db, data, group)
        .into_iter()
        .chain(imbued_supports(doc, data, group))
    {
        add_best_support(&mut list, effect);
    }
    for (index, spec) in group.gems.iter().enumerate().filter(|(_, s)| s.enabled) {
        // Meta gems such as Automation also grant a support effect (`secondaryGrantedEffect`).
        let tags = gem_tags(data, spec);
        for (skill, enable_global) in resolve_gem_skills(data, spec)
            .into_iter()
            .filter(|(skill, _)| skill.is_support)
        {
            let effect = GemEffect {
                skill,
                level: gem_level(db, skill, tags, slot, spec.level.unwrap_or(1)),
                quality: spec.quality.unwrap_or(0)
                    + quality_bonus(db, skill, tags, slot)
                    + socket_quality::bonus(doc, data, db, group, index),
                enable_global,
                skill_part: None,
                skill_mine_count: None,
                skill_stage_count: None,
                skill_minion_item_set: None,
            };
            add_best_support(&mut list, effect);
        }
    }
    list
}

/// Skill ids of the support gems that can support a skill of socket group `group_index` of the
/// active skill set and are not in the group yet, sorted and without duplicates.
///
/// A support qualifies when it can support an active skill of the group, or a skill of a minion
/// that an active skill summons, with the skill types after the enabled supports of the group
/// are linked. Supports that the group has enabled, and the base or `plusVersionOf` (Awakened)
/// counterparts of them, are excluded. The list is empty when the group does not exist, has no
/// enabled active skill, or takes no supports.
#[must_use]
pub fn compatible_support_skill_ids(
    doc: &BuildDocument,
    group_index: usize,
    data: &GameDataBundle,
) -> Vec<String> {
    let Some(group) = active_skill_set(doc).and_then(|set| set.groups.get(group_index)) else {
        return Vec::new();
    };
    // Item modifiers need the full calculation environment, so `ExtraSupport` entries and the
    // item `noSupports` flags of `ExtraSkill` entries do not apply here.
    let db = ModDB::new();
    if group_no_supports(data, &db, group) {
        return Vec::new();
    }
    let linked = group_supports(doc, data, &db, group);
    let type_sets = supported_type_sets(data, group, &linked);
    if type_sets.is_empty() {
        return Vec::new();
    }
    let socketed = socketed_supports(data, group);
    let mut ids: Vec<&str> = data
        .gems
        .iter()
        .filter(|gem| gem.is_support)
        .filter(|gem| is_compatible_support_gem(data, gem, &socketed, &type_sets))
        .map(|gem| gem.granted_effect_id.as_str())
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids.into_iter().map(str::to_owned).collect()
}

/// Support skills granted by `gem`: its primary effect and any support `secondaryGrantedEffect`.
fn gem_support_skills<'a>(
    data: &'a GameDataBundle,
    gem: &GemDef,
) -> impl Iterator<Item = &'a SkillDef> {
    [
        data.skill_for_gem(gem),
        gem.secondary_granted_effect_id
            .as_deref()
            .and_then(|id| data.skill_by_id(id)),
    ]
    .into_iter()
    .flatten()
    .filter(|skill| skill.is_support)
}

/// True when `gem` grants at least one support skill that fits `type_sets` and none of its
/// support skills collides with `socketed`.
fn is_compatible_support_gem(
    data: &GameDataBundle,
    gem: &GemDef,
    socketed: &[&SkillDef],
    type_sets: &[BTreeSet<String>],
) -> bool {
    let mut fits = false;
    for skill in gem_support_skills(data, gem) {
        if collides_with_any(skill, socketed) {
            return false;
        }
        if type_sets
            .iter()
            .any(|types| can_support_types(skill, types))
        {
            fits = true;
        }
    }
    fits
}

/// Enabled active skills of a group, as the calculation collects them.
fn enabled_active_skills<'a>(data: &'a GameDataBundle, group: &SkillGroup) -> Vec<&'a SkillDef> {
    group
        .gems
        .iter()
        .filter(|spec| spec.enabled)
        .flat_map(|spec| resolve_gem_skills(data, spec))
        .filter(|(skill, global)| !skill.is_support && (*global || !has_global_effect(skill)))
        .map(|(skill, _)| skill)
        .collect()
}

/// Effective skill types of each active skill of a group and of each skill of the minions that
/// they summon, after `linked` supports add their types.
fn supported_type_sets(
    data: &GameDataBundle,
    group: &SkillGroup,
    linked: &[GemEffect<'_>],
) -> Vec<BTreeSet<String>> {
    let actives = enabled_active_skills(data, group);
    let minion_skills = actives
        .iter()
        .flat_map(|skill| &skill.minion_list)
        .filter_map(|id| data.minions.get(id))
        .flat_map(|minion| &minion.skill_list)
        .filter_map(|id| data.skill_by_id(id));
    actives
        .iter()
        .copied()
        .chain(minion_skills)
        .map(|skill| link_supports(linked, skill).1)
        .collect()
}

/// Support skills of the enabled gems of a group.
fn socketed_supports<'a>(data: &'a GameDataBundle, group: &SkillGroup) -> Vec<&'a SkillDef> {
    group
        .gems
        .iter()
        .filter(|spec| spec.enabled)
        .flat_map(|spec| resolve_gem_skills(data, spec))
        .map(|(skill, _)| skill)
        .filter(|skill| skill.is_support)
        .collect()
}

/// True when `support` is one of `others`, or the base or plus version of one of them, so that
/// [`add_best_support`] would keep only one of the two.
fn collides_with_any(support: &SkillDef, others: &[&SkillDef]) -> bool {
    others.iter().any(|other| {
        other.id == support.id
            || support.plus_version_of.as_deref() == Some(other.id.as_str())
            || other.plus_version_of.as_deref() == Some(support.id.as_str())
    })
}
