//! Skills that items and passives grant, and their socket groups (`CalcSetup.lua:1476-1625`).

pub(in crate::calc) mod explode_sources;

use std::cell::OnceCell;
use std::collections::BTreeMap;

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup, SkillSet, Unmodelled};
use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType, ModValue};
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use super::effect_names::{effect_named, support_effects};
use super::items::ItemEntry;
use crate::calc::buffs::gems::{effective_slot, slot_in_active_set, use_second_weapon_set};

/// Source of the group of monster explosions.
const EXPLODE_SOURCE: &str = "Explode";

/// Skill of a monster explosion.
const EXPLODE_SKILL: &str = "EnemyExplode";

/// Start of the source of a skill that a passive grants.
const TREE_SOURCE: &str = "Tree:";

/// Source of a skill that a custom modifier grants.
const CONFIG_SOURCE: &str = "Config";

/// A skill that an item or a passive grants.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::calc) struct GrantedSkill {
    skill_id: String,
    name: String,
    level: u32,
    source: String,
    /// Slot of the item, for example `Body Armour`.
    slot: Option<String>,
    /// Whether no support applies to the skill.
    pub(in crate::calc) no_supports: bool,
    /// Whether the item or the passive triggers the skill.
    pub(in crate::calc) triggered: bool,
    /// Trigger chance in percent.
    pub(in crate::calc) trigger_chance: Option<f64>,
}

impl GrantedSkill {
    fn new(skill: &SkillDef, fields: &BTreeMap<String, ModValue>, source: &str) -> Option<Self> {
        let is_set = |key: &str| fields.get(key).is_some_and(ModValue::is_truthy);
        Some(Self {
            skill_id: skill.id.clone(),
            name: skill.name.clone(),
            level: level_of(fields)?,
            source: source.to_owned(),
            slot: None,
            no_supports: is_set("noSupports"),
            triggered: is_set("triggered"),
            trigger_chance: fields.get("triggerChance").and_then(ModValue::as_number),
        })
    }

    /// Whether `group` is a socket group of the skill.
    fn is_in(&self, group: &SkillGroup) -> bool {
        let Some(source) = group.source.as_deref() else {
            return false;
        };
        let same_source = source == self.source
            || (source.starts_with(TREE_SOURCE) && self.source.starts_with(TREE_SOURCE));
        let first = group.gems.first();
        same_source
            && group.slot.as_deref().map(effective_slot) == self.slot
            && first.and_then(|gem| gem.skill_id.as_deref()) == Some(self.skill_id.as_str())
    }

    fn group(&self, use_second_weapon_set: bool) -> SkillGroup {
        let in_second_set = use_second_weapon_set
            && self
                .slot
                .as_deref()
                .is_some_and(|slot| slot.starts_with("Weapon "));
        SkillGroup {
            slot: self
                .slot
                .as_ref()
                .map(|slot| format!("{slot}{}", if in_second_set { " Swap" } else { "" })),
            enabled: true,
            label: Some(String::new()),
            source: Some(self.source.clone()),
            main_active_skill: 1,
            main_active_skill_calcs: 1,
            gems: vec![GemSpec {
                name_spec: self.name.clone(),
                skill_id: Some(self.skill_id.clone()),
                level: Some(self.level),
                quality: Some(0),
                enabled: true,
                count: 1,
                enable_global1: true,
                ..GemSpec::default()
            }],
            ..SkillGroup::default()
        }
    }
}

/// The granted skill of a socket group.
pub(in crate::calc) fn of_group<'g>(
    granted: &'g [GrantedSkill],
    group: &SkillGroup,
) -> Option<&'g GrantedSkill> {
    granted.iter().find(|skill| skill.is_in(group))
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Skill levels are small and positive."
)]
fn level_of(fields: &BTreeMap<String, ModValue>) -> Option<u32> {
    Some(fields.get("level")?.as_number()?.max(1.0).round() as u32)
}

fn text<'m>(fields: &'m BTreeMap<String, ModValue>, key: &str) -> Option<&'m str> {
    match fields.get(key)? {
        ModValue::Text(text) => Some(text),
        _ => None,
    }
}

/// The skill of an `ExtraSkill` or `ExtraCurse` entry.
pub(in crate::calc) fn entry_skill<'a>(
    data: &'a GameDataBundle,
    fields: &BTreeMap<String, ModValue>,
) -> Option<&'a SkillDef> {
    text(fields, "skillId").map_or_else(
        || effect_named(data, text(fields, "skillName")?),
        |id| data.skill_by_id(id),
    )
}

/// Whether the build has the items of the influence that the skill needs.
fn has_required_items(db: &ModDB<'_>, fields: &BTreeMap<String, ModValue>) -> bool {
    let Some(multiplier) = text(fields, "itemRequirement") else {
        return true;
    };
    let count = fields.get("itemCount").and_then(ModValue::as_number);
    db.get_multiplier(multiplier, &EvalConfig::default()) >= count.unwrap_or(0.0)
}

/// The skills that a modifier grants. The support gem of an item can also grant a skill.
fn skills_of(
    data: &GameDataBundle,
    db: &ModDB<'_>,
    (name, value): (&str, &ModValue),
    source: &str,
) -> Vec<GrantedSkill> {
    let ModValue::ListEntry(fields) = value else {
        return Vec::new();
    };
    let skills = match name {
        "ExtraSkill" if has_required_items(db, fields) => {
            entry_skill(data, fields).into_iter().collect()
        }
        "ExtraSupport" => text(fields, "name").map_or_default(|name| {
            let effects = support_effects(data, name).into_iter();
            effects.filter(|effect| !effect.is_support).collect()
        }),
        _ => Vec::new(),
    };
    skills
        .into_iter()
        .filter_map(|skill| GrantedSkill::new(skill, fields, source))
        .collect()
}

/// Finds the skills that the passives in `db`, the custom modifiers, and the items grant. Items
/// that another item disables (`unworn`) grant their skills too, because upstream collects the
/// skills before it removes these items (`CalcSetup.lua:838, 997`).
pub(super) fn collect(
    db: &ModDB<'_>,
    data: &GameDataBundle,
    (worn, unworn): (&[ItemEntry], &[ItemEntry]),
) -> Vec<GrantedSkill> {
    let mut granted = Vec::new();
    let entries = db.tabulate(Some(ModType::List), &["ExtraSkill"], &EvalConfig::default());
    for entry in entries {
        let source = entry.source_mod.source.as_deref().unwrap_or_default();
        let of_config = source.starts_with(CONFIG_SOURCE)
            && matches!(&entry.value, ModValue::ListEntry(fields) if fields.contains_key("itemRequirement"));
        if source.starts_with(TREE_SOURCE) || of_config {
            granted.extend(skills_of(data, db, ("ExtraSkill", &entry.value), source));
        }
    }
    let order: Vec<String> = explode_sources::ordered_slots().collect();
    let rank = |slot: &str| order.iter().position(|name| name == slot);
    let mut items: Vec<_> = worn.iter().chain(unworn).collect();
    items.sort_by_key(|(item, _, _)| rank(&item.slot).unwrap_or(order.len()));
    for (item, _, mods) in items {
        for m in mods {
            let source = m.source.as_deref().unwrap_or_default();
            let skills = skills_of(data, db, (&m.name, &m.value), source);
            granted.extend(skills.into_iter().map(|skill| GrantedSkill {
                slot: Some(item.slot.clone()),
                ..skill
            }));
        }
    }
    granted
}

/// Position of the group of a granted skill. A group of the same level can be one that an
/// earlier grant took, so that two equal grants share one group (`CalcSetup.lua:1525-1530`).
/// Else a group of another level that `taken` does not have.
fn find_group(groups: &[SkillGroup], taken: &[bool], skill: &GrantedSkill) -> Option<usize> {
    let same_level = |group: &SkillGroup| group.gems[0].level == Some(skill.level);
    groups
        .iter()
        .position(|group| skill.is_in(group) && same_level(group))
        .or_else(|| {
            groups
                .iter()
                .zip(taken)
                .position(|(group, taken)| !taken && skill.is_in(group))
        })
}

/// The build with exactly one socket group for each granted skill, and one group of monster
/// explosions with a gem for each of `explode_sources`. `own_doc` keeps it when it is not `doc`.
pub(super) fn doc_with_groups<'a>(
    doc: &'a BuildDocument,
    (granted, explode_sources): (&[GrantedSkill], &[String]),
    own_doc: &'a OnceCell<BuildDocument>,
) -> &'a BuildDocument {
    with_groups(doc, granted, explode_sources)
        .map_or(doc, |with_groups| own_doc.get_or_init(|| with_groups))
}

/// The group of monster explosions, with one gem for each source (`CalcSetup.lua:1564`). A gem
/// of the saved group keeps its choices.
fn explosion_group(saved: Option<&SkillGroup>, sources: &[String]) -> SkillGroup {
    let gem = |index: usize| {
        saved
            .and_then(|group| group.gems.get(index))
            .filter(|gem| gem.skill_id.as_deref() == Some(EXPLODE_SKILL))
            .cloned()
            .unwrap_or_else(|| GemSpec {
                skill_id: Some(EXPLODE_SKILL.to_owned()),
                level: Some(1),
                quality: Some(0),
                enabled: true,
                count: 1,
                enable_global1: true,
                ..GemSpec::default()
            })
    };
    SkillGroup {
        gems: (0..sources.len()).map(gem).collect(),
        ..saved.cloned().unwrap_or_else(|| SkillGroup {
            label: Some("On Kill Monster Explosion".to_owned()),
            enabled: true,
            source: Some(EXPLODE_SOURCE.to_owned()),
            main_active_skill: 1,
            main_active_skill_calcs: 1,
            ..SkillGroup::default()
        })
    }
}

/// The build with exactly one socket group for each granted skill. `None` when `doc` is this
/// build. A group whose skill is not granted any more is removed, and the number of the main group
/// stays in the list (`CalcSetup.lua:1607-1651`). Upstream reads the skills of all weapon slots;
/// `granted` has those of the active weapon set, so the groups of the other set stay.
fn with_groups(
    doc: &BuildDocument,
    granted: &[GrantedSkill],
    explode_sources: &[String],
) -> Option<BuildDocument> {
    let use_second = use_second_weapon_set(doc);
    let active = doc
        .skill_sets
        .iter()
        .position(|set| set.id == doc.active_skill_set)
        .unwrap_or(0);
    let mut groups = doc
        .skill_sets
        .get(active)
        .map_or_default(|set| set.groups.clone());
    let mut taken = vec![false; groups.len()];
    let mut added = Vec::new();
    for skill in granted {
        let Some(index) = find_group(&groups, &taken, skill) else {
            let group = skill.group(use_second);
            if !added.contains(&group) {
                added.push(group);
            }
            continue;
        };
        taken[index] = true;
        groups[index].gems[0].level = Some(skill.level);
    }
    let explosions = groups
        .iter()
        .position(|group| group.source.as_deref() == Some(EXPLODE_SOURCE));
    if !explode_sources.is_empty() {
        let saved = explosions.map(|index| &groups[index]);
        let group = explosion_group(saved, explode_sources);
        match explosions {
            Some(index) => {
                groups[index] = group;
                taken[index] = true;
            }
            None => added.push(group),
        }
    }
    let mut taken = taken.into_iter();
    groups.retain(|group| {
        let taken = taken.next().unwrap_or(true);
        taken || group.source.is_none() || !slot_in_active_set(group.slot.as_deref(), use_second)
    });
    groups.extend(added);
    let main = clamped_main_group(doc.meta.main_socket_group, groups.len());
    let same_groups = match doc.skill_sets.get(active) {
        Some(set) => set.groups == groups,
        None => groups.is_empty(),
    };
    if same_groups && main == doc.meta.main_socket_group {
        return None;
    }
    let mut doc = doc.clone();
    doc.meta.main_socket_group = main;
    if let Some(set) = doc.skill_sets.get_mut(active) {
        set.groups = groups;
    } else {
        doc.skill_sets.push(SkillSet {
            id: doc.active_skill_set,
            title: None,
            groups,
            unmodelled: Unmodelled::default(),
        });
    }
    Some(doc)
}

/// The number of the main group in a list of `count` groups (`CalcSetup.lua:1650`).
fn clamped_main_group(main: u32, count: usize) -> u32 {
    let last = u32::try_from(count.max(1)).unwrap_or(u32::MAX);
    main.min(last)
}
