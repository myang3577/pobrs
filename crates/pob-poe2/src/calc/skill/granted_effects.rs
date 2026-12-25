//! The effects that a gem grants, and the active skills of a socket group.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup, SkillSet};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SideBar, SkillDef};

use super::super::setup::weapon_sets;
use super::{MainSkill, gem_def, gem_skill, link_supports};

/// The gem definition that lists the effects of `gem`. A gem instance without a gem id, such as
/// one that an item grants, has the definition that grants its skill.
fn granting_def<'a>(
    data: &'a GameDataBundle,
    gem: &GemSpec,
    primary: &SkillDef,
) -> Option<&'a GemDef> {
    gem_def(data, gem)
        .filter(|def| def.granted_effect_id == primary.id)
        .or_else(|| {
            data.gems
                .iter()
                .find(|def| def.granted_effect_id == primary.id)
        })
}

/// The gem definition of a gem instance, as upstream `gemInstance.gemData`: none for a gem whose
/// skill is not an active skill (`SkillsTab.lua:1346-1349`).
#[must_use]
pub fn gem_data<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a GemDef> {
    gem_def(data, gem).filter(|def| {
        data.skill_by_id(&def.granted_effect_id)
            .is_none_or(|skill| skill.side_bar == SideBar::Show)
    })
}

/// The effects of a gem definition in display order (`Data.lua:1040-1094`).
fn display_order<'a>(
    data: &'a GameDataBundle,
    primary: &'a SkillDef,
    def: Option<&GemDef>,
) -> Vec<&'a SkillDef> {
    let mut effects = vec![primary];
    let Some(def) = def else {
        return effects;
    };
    let additional = &def.additional_granted_effect_ids;
    effects.extend(additional.iter().filter_map(|id| data.skill_by_id(id)));
    let first: Vec<&SkillDef> = def
        .granted_effect_display_order
        .iter()
        .filter_map(|index| effects.get(*index).copied())
        .collect();
    effects.retain(|effect| !first.iter().any(|other| std::ptr::eq(*other, *effect)));
    first.into_iter().chain(effects).collect()
}

/// The effects that `gem` grants, in display order.
pub(in crate::calc) fn gem_effects<'a>(
    data: &'a GameDataBundle,
    gem: &GemSpec,
) -> Vec<&'a SkillDef> {
    gem_skill(data, gem).map_or_else(Vec::new, |primary| {
        display_order(data, primary, granting_def(data, gem, primary))
    })
}

/// The effect that sets which supports change the level and quality of `gem`: the first one that
/// it grants (`getSourceGemPropertyInfo`).
pub(super) fn first_granted_effect<'a>(
    data: &'a GameDataBundle,
    gem: Option<&GemSpec>,
    skill: &'a SkillDef,
) -> &'a SkillDef {
    let effects = gem.map_or_else(Vec::new, |gem| gem_effects(data, gem));
    let first = effects.first().copied().filter(|first| !first.is_support);
    first
        .filter(|_| effects.iter().any(|effect| effect.id == skill.id))
        .unwrap_or(skill)
}

/// The effects that `gem` grants, each with whether it is enabled. The `enableGlobal<index>`
/// toggle only gates effects with a global effect (`CalcSetup.lua:2321`), and only the first two
/// effects have one.
fn granted_effects<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Vec<(&'a SkillDef, bool)> {
    gem_effects(data, gem)
        .into_iter()
        .enumerate()
        .map(|(index, effect)| {
            let toggle = match index {
                0 => gem.enable_global1,
                1 => gem.enable_global2,
                _ => false,
            };
            (effect, toggle || !has_global_effect(effect))
        })
        .collect()
}

/// Attack and spell contexts supported by each support gem instance in a socket group
/// (`CalcSetup.lua:2433-2445`).
#[derive(Default, Clone, Copy)]
struct SupportedContexts {
    attack: bool,
    spell: bool,
}

impl SupportedContexts {
    fn has_any(self) -> bool {
        self.attack || self.spell
    }

    fn matches(self, context: &str) -> bool {
        match context {
            "attack" => self.attack,
            "spell" => self.spell,
            _ => false,
        }
    }
}

/// Filters support-granted skills with a `support_context` so a support that grants both an attack
/// and a spell version only grants the versions matching the skills it supports, or its first
/// version if it supports neither (`CalcSetup.lua:2431-2477`).
fn filter_support_contexts<'a>(
    candidates: Vec<(usize, MainSkill<'a>)>,
    gems: &'a [GemSpec],
    data: &'a GameDataBundle,
) -> Vec<(usize, MainSkill<'a>)> {
    if !candidates
        .iter()
        .any(|(_, main)| main.skill.support_context.is_some())
    {
        return candidates;
    }
    let mut supported: BTreeMap<*const GemSpec, SupportedContexts> = BTreeMap::new();
    for (_, main) in &candidates {
        if main.skill.support_context.is_some() {
            continue;
        }
        let mut types = main.skill.skill_types.iter().cloned().collect();
        let linked = link_supports(gems, data, main.skill, &mut types);
        let is_attack = types.contains("Attack");
        let is_spell = types.contains("Spell");
        for (_, support_gem) in linked {
            let entry = supported
                .entry(std::ptr::from_ref(support_gem))
                .or_default();
            entry.attack |= is_attack;
            entry.spell |= is_spell;
        }
    }
    let mut seen_context: BTreeSet<usize> = BTreeSet::new();
    candidates
        .into_iter()
        .filter(|(index, main)| {
            let Some(context) = main.skill.support_context.as_deref() else {
                return true;
            };
            let first = seen_context.insert(*index);
            let contexts = main
                .gem
                .and_then(|gem| supported.get(&std::ptr::from_ref(gem)).copied());
            match contexts {
                Some(contexts) if contexts.has_any() => contexts.matches(context),
                _ => first,
            }
        })
        .collect()
}

/// Whether a granted effect can become an active skill of a socket group (`CalcSetup.lua:2336`).
fn is_active_effect(effect: &SkillDef, enabled: bool) -> bool {
    enabled
        && !effect.is_support
        && effect.side_bar == SideBar::Show
        && !effect.stat_sets.is_empty()
}

/// The active skills that the enabled gems of a socket group grant, with the index of the gem:
/// the skill of each gem, its additional skills, and the skills that support gems grant.
pub(super) fn active_skills<'a>(
    gems: &'a [GemSpec],
    data: &'a GameDataBundle,
) -> impl Iterator<Item = (usize, MainSkill<'a>)> {
    let candidates: Vec<_> = gems
        .iter()
        .enumerate()
        .filter(|(_, gem)| gem.enabled)
        .flat_map(move |(index, gem)| {
            let granted_by_support = gem_skill(data, gem).is_some_and(|skill| skill.is_support);
            granted_effects(data, gem)
                .into_iter()
                .filter(|(effect, enabled)| is_active_effect(effect, *enabled))
                .map(move |(skill, _)| {
                    let main = MainSkill {
                        skill,
                        gem: Some(gem),
                        default_level: 1,
                        group_gems: gems,
                        minion: None,
                        granted_by_support,
                        from_item: false,
                        use_default_curse_stats: false,
                    };
                    (index, main)
                })
        })
        .collect();
    filter_support_contexts(candidates, gems, data).into_iter()
}

/// The supports of the group that support any active skill of `gem`. Their supported gem
/// properties change every skill of the gem (`CalcActiveSkill.lua:217-219`, `:247-249`).
pub(super) fn gem_supports<'a>(
    data: &'a GameDataBundle,
    gem: &GemSpec,
    group_gems: &'a [GemSpec],
) -> Vec<(&'a SkillDef, &'a GemSpec)> {
    let mut supports: Vec<(&SkillDef, &GemSpec)> = Vec::new();
    let actives = granted_effects(data, gem)
        .into_iter()
        .filter(|(effect, enabled)| is_active_effect(effect, *enabled));
    for (effect, _) in actives {
        let mut types = effect.skill_types.iter().cloned().collect();
        for (support, support_gem) in link_supports(group_gems, data, effect, &mut types) {
            let known = supports.iter().any(|(other, other_gem)| {
                std::ptr::eq(*other, support) && std::ptr::eq(*other_gem, support_gem)
            });
            if !known {
                supports.push((support, support_gem));
            }
        }
    }
    supports
}

/// The skill whose level a skill that a support gem grants inherits: the first skill of the socket
/// group that the support gem supports (`CalcActiveSkill.lua:439-460`).
pub(in crate::calc) fn supported_skill<'a>(
    granted: &MainSkill<'a>,
    data: &'a GameDataBundle,
) -> Option<MainSkill<'a>> {
    let support_gem = granted.gem.filter(|_| granted.granted_by_support)?;
    active_skills(granted.group_gems, data)
        .map(|(_, main)| main)
        .filter(|main| !main.granted_by_support)
        .find(|main| {
            let mut types = main.skill.skill_types.iter().cloned().collect();
            link_supports(main.group_gems, data, main.skill, &mut types)
                .iter()
                .any(|(_, gem)| std::ptr::eq(*gem, support_gem))
        })
}

/// Upstream `hasGlobalEffect` (`Data.lua:72-82`): a base modifier or a skill stat map entry of
/// the effect has a `GlobalEffect` tag.
#[must_use]
pub fn has_global_effect(effect: &SkillDef) -> bool {
    effect.stat_sets.iter().any(|set| {
        set.base_mods
            .iter()
            .chain(set.stat_map.values().flat_map(|mapping| {
                mapping
                    .mods
                    .iter()
                    .chain(mapping.groups.iter().flat_map(|group| &group.mods))
            }))
            .any(|template| template.tags.iter().any(|t| t.tag_type == "GlobalEffect"))
    })
}

/// Returns the active skill set, falling back to the first skill set.
pub(in crate::calc) fn active_skill_set(doc: &BuildDocument) -> Option<&SkillSet> {
    doc.skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set)
        .or_else(|| doc.skill_sets.first())
}

/// Like [`active_skill_set`], for a change of the set.
pub(in crate::calc) fn active_skill_set_mut(doc: &mut BuildDocument) -> Option<&mut SkillSet> {
    let active = doc.active_skill_set;
    let index = doc.skill_sets.iter().position(|set| set.id == active);
    doc.skill_sets.get_mut(index.unwrap_or(0))
}

/// Enabled skill groups in the active skill set, of both weapon sets.
pub(in crate::calc) fn enabled_groups(doc: &BuildDocument) -> impl Iterator<Item = &SkillGroup> {
    active_skill_set(doc)
        .into_iter()
        .flat_map(|set| &set.groups)
        .filter(|group| group.enabled)
}

/// Skill groups in active-set order and whether they are enabled and use `weapon_set`.
pub(in crate::calc) fn groups_with_activity(
    doc: &BuildDocument,
    weapon_set: u32,
) -> impl Iterator<Item = (&SkillGroup, bool)> {
    active_skill_set(doc)
        .into_iter()
        .flat_map(|set| &set.groups)
        .map(move |group| {
            (
                group,
                group.enabled && weapon_sets::in_use(doc, group, weapon_set),
            )
        })
}
