//! Support effects of a socket group: item `ExtraSupport` entries, the imbued support, and the
//! socketed support gems, deduplicated as upstream does.

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef, SupportedSkills};

use super::gems::{
    GemEffect, Socketing, active_skill_set, can_support, effective_slot, gem_tags,
    has_global_effect, link_supports, resolve_gem, resolve_gem_skills, slot_in_active_set,
    use_second_weapon_set,
};
use crate::calc::gear::{self, SlotItem};
use crate::calc::setup::effect_names::{support_effects, support_version};
use crate::calc::setup::granted_skills::{self, GrantedSkill};
use crate::mod_parser::ModParser;

/// Slot of the skills that passives grant, for supports.
const TREE_SLOT: &str = "Passive Tree";

/// An effect that an item, an imbued support, or a modifier grants: no quality and global effects
/// on.
pub(super) fn granted_effect(skill: &SkillDef, level: u32) -> GemEffect<'_> {
    GemEffect {
        skill,
        level,
        quality: 0,
        enable_global: true,
        skill_part: None,
        skill_mine_count: None,
        skill_stage_count: None,
        actor_level: None,
        tags: &[],
        source: None,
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
    let of_tree = || {
        group
            .source
            .as_deref()?
            .starts_with("Tree:")
            .then_some(TREE_SLOT)
    };
    let Some(slot) = group.slot.as_deref().or_else(of_tree) else {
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
            let skills = match (entry.get("skillId"), entry.get("name")) {
                (Some(ModValue::Text(id)), _) => {
                    let skill = data.skill_by_id(id).map_or_else(
                        || data.skill_by_id(&format!("Support{id}")),
                        |skill| support_version(data, skill),
                    );
                    skill.into_iter().collect()
                }
                (_, Some(ModValue::Text(name))) => support_effects(data, name),
                _ => Vec::new(),
            };
            let supports = skills.into_iter().filter(|skill| skill.is_support);
            Some(supports.map(move |skill| granted_effect(skill, level)))
        })
        .flatten()
        .collect()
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

/// True when no support applies to the granted skill of `group` (`CalcSetup.lua:1556, 1575, 1882`).
fn group_no_supports(granted: &[GrantedSkill], group: &SkillGroup) -> bool {
    group.source.as_deref() == Some("Explode")
        || granted_skills::of_group(granted, group).is_some_and(|skill| skill.no_supports)
}

/// True when `support` supports the kind of skill in `group`. Granted skills are not gems
/// (`CalcTools.lua:90`).
fn supports_kind(support: &SkillDef, group: &SkillGroup) -> bool {
    group.source.is_none() || support.supported_skills == SupportedSkills::Any
}

/// Support effects that apply to the skills of a socket group. A skill granted by an item also
/// takes the supports of every other enabled group in the same slot, unless it has `noSupports`
/// (`CalcSetup.lua:1882-1901`).
pub(in crate::calc) fn group_supports<'a>(
    socketing: Socketing<'a, '_>,
    group: &'a SkillGroup,
) -> Vec<GemEffect<'a>> {
    if group_no_supports(socketing.granted, group) {
        return Vec::new();
    }
    let mut list = slot_supports(socketing, group);
    list.retain(|effect| supports_kind(effect.skill, group));
    list
}

/// Support effects of a group, of the other groups in its slot for a granted skill, and of the
/// slots that an item links to its slot.
fn slot_supports<'a>(socketing: Socketing<'a, '_>, group: &'a SkillGroup) -> Vec<GemEffect<'a>> {
    let Socketing { data, db, .. } = socketing;
    let mut list = Vec::new();
    let extra = extra_supports(db, data, group);
    for effect in extra.into_iter().chain(own_supports(socketing, group)) {
        add_best_support(&mut list, effect);
    }
    let Some(slot) = group.slot.as_deref().map(effective_slot) else {
        return list;
    };
    // The supports that the item gives to its sockets do not apply to the skills that it grants
    // (`CalcTools.lua:95`).
    if group.source.is_some() {
        add_slot_supports(socketing, &slot, &mut list);
    }
    // Supports of another slot that an item links to this slot (`crossLinkedSupportGroups`).
    let linked = db.tabulate(
        Some(ModType::List),
        &["LinkedSupport"],
        &EvalConfig::default(),
    );
    for entry in linked {
        let ModValue::ListEntry(fields) = &entry.value else {
            continue;
        };
        let text = |key: &str| match fields.get(key) {
            Some(ModValue::Text(text)) => Some(text.as_str()),
            _ => None,
        };
        if text("targetSlotName") == Some(slot.as_str())
            && let Some(source) = text("sourceSlot")
        {
            add_slot_supports(socketing, source, &mut list);
        }
    }
    list
}

/// Adds the supports of the enabled groups of `slot` in the active weapon set.
fn add_slot_supports<'a>(socketing: Socketing<'a, '_>, slot: &str, list: &mut Vec<GemEffect<'a>>) {
    let doc = socketing.doc;
    let use_second = use_second_weapon_set(doc);
    for other in active_skill_set(doc).iter().flat_map(|set| &set.groups) {
        let same_slot = other.slot.as_deref().map(effective_slot).as_deref() == Some(slot);
        if same_slot && other.enabled && slot_in_active_set(other.slot.as_deref(), use_second) {
            for effect in own_supports(socketing, other) {
                add_best_support(list, effect);
            }
        }
    }
}

/// Support effects of the sockets of one group in upstream order: the imbued support, then the
/// socketed gems. Each goes through [`add_best_support`].
fn own_supports<'a>(socketing: Socketing<'a, '_>, group: &'a SkillGroup) -> Vec<GemEffect<'a>> {
    let Socketing { doc, data, db, .. } = socketing;
    let mut list = Vec::new();
    for effect in imbued_supports(doc, data, group) {
        add_best_support(&mut list, effect);
    }
    let cfg = EvalConfig {
        slot_name: group.slot.as_deref().map(effective_slot),
        ..EvalConfig::default()
    };
    let no_effect = db.flag(&["SocketedSupportGemsHaveNoEffect"], &cfg);
    for (index, spec) in group.gems.iter().enumerate().filter(|(_, s)| s.enabled) {
        if no_effect && resolve_gem(data, spec).is_some_and(|gem| gem.is_support) {
            continue;
        }
        // Meta gems such as Automation also grant a support effect (`secondaryGrantedEffect`).
        for (skill, enable_global) in resolve_gem_skills(data, spec)
            .into_iter()
            .filter(|(skill, _)| skill.is_support)
        {
            let (level, quality) = socketing.level_and_quality((group, index), skill);
            let effect = GemEffect {
                skill,
                level,
                quality,
                enable_global,
                skill_part: None,
                skill_mine_count: None,
                skill_stage_count: None,
                actor_level: None,
                tags: gem_tags(data, spec),
                source: Some(spec),
            };
            add_best_support(&mut list, effect);
        }
    }
    list
}

/// Skill ids of the support gems that can support a skill of socket group `group_index` of the
/// active skill set and are not in the group yet, sorted and without duplicates.
///
/// A support qualifies when it can support an active skill of the group, with the skill types after
/// the enabled supports of the group are linked. Supports that the group has enabled, and the base
/// or `plusVersionOf` (Awakened) counterparts of them, are excluded. The list is empty when the
/// group does not exist, has no enabled active skill, or takes no supports.
#[must_use]
pub fn compatible_support_skill_ids(
    doc: &BuildDocument,
    group_index: usize,
    data: &GameDataBundle,
    parser: &ModParser,
) -> Vec<String> {
    let Some(group) = active_skill_set(doc).and_then(|set| set.groups.get(group_index)) else {
        return Vec::new();
    };
    // Item modifiers need the full calculation environment, so `ExtraSupport` entries and the
    // item `noSupports` flags of `ExtraSkill` entries do not apply here.
    let db = ModDB::new();
    if group_no_supports(&[], group) {
        return Vec::new();
    }
    let gear = gear::wielded(doc, data, parser);
    let socketing = Socketing {
        doc,
        data,
        db: &db,
        gear: &gear,
        granted: &[],
        // Quality does not change which supports apply, so the socket bonus is not needed.
        matching_socket_quality: 0,
    };
    let linked = group_supports(socketing, group);
    let actives = active_skill_types(data, group, &linked, &gear);
    if actives.is_empty() {
        return Vec::new();
    }
    let socketed = socketed_supports(data, group);
    let mut ids: Vec<&str> = data
        .gems
        .iter()
        .filter(|gem| gem.is_support)
        .filter(|gem| gem_support_skills(data, gem).all(|support| supports_kind(support, group)))
        .filter(|gem| is_compatible_support_gem(data, gem, &socketed, &actives, &gear))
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

/// True when `gem` grants at least one support skill that fits `actives` and none of its
/// support skills collides with `socketed`.
fn is_compatible_support_gem(
    data: &GameDataBundle,
    gem: &GemDef,
    socketed: &[&SkillDef],
    actives: &[(&SkillDef, BTreeSet<String>)],
    gear: &[SlotItem],
) -> bool {
    let mut fits = false;
    for skill in gem_support_skills(data, gem) {
        if collides_with_any(skill, socketed) {
            return false;
        }
        if actives
            .iter()
            .any(|(active, types)| can_support(skill, active, types, gear))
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

/// Each active skill of a group with its skill types after `linked` supports add their types.
fn active_skill_types<'a>(
    data: &'a GameDataBundle,
    group: &SkillGroup,
    linked: &[GemEffect<'_>],
    gear: &[SlotItem],
) -> Vec<(&'a SkillDef, BTreeSet<String>)> {
    enabled_active_skills(data, group)
        .into_iter()
        .map(|skill| (skill, link_supports(linked, skill, gear).1))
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
