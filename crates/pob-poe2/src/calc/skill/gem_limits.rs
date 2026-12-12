//! Socket groups and gems over their limits: supports in a group, copies of a lineage support,
//! and groups that use skill slots (`CalcSetup.lua:2593-2621`, `CalcPerform.lua:3769-3784`, and
//! `SkillsTab:UpdateGlobalGemCountAssignments`).

use pob_core::CalcWarnings;
use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::calc_mode::{GemGroupCount, LineageLimit};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillOrigin};

use super::{active_skill_set, gem_def, gem_skill};
use crate::calc::setup::Env;

/// Supports that a socket group can have.
const MAX_GROUP_SUPPORTS: usize = 5;

/// The limits of the build: its skill slots and the copies of each lineage support.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct GemLimits {
    /// `SkillSlots`.
    pub(in crate::calc) skill_slots: u32,
    /// `MaxLineageCount`.
    pub(in crate::calc) lineage_copies: u32,
}

impl GemLimits {
    /// The limits of the player of `env`.
    pub(in crate::calc) fn of(env: &Env<'_>) -> Self {
        let cfg = EvalConfig::default();
        let limit = |name: &str| {
            let value = env.db.sum(ModType::Base, &[name], &cfg);
            // The value is whole and in the range of `u32`.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "see above"
            )]
            let value = value.round().clamp(0.0, f64::from(u32::MAX)) as u32;
            value
        };
        Self {
            skill_slots: limit("SkillSlots"),
            lineage_copies: limit("MaxLineageCount"),
        }
    }
}

/// A gem that more than one group can have.
struct GemUse<'a> {
    name: &'a str,
    lineage_support: bool,
    groups: Vec<String>,
}

/// Adds the socket groups and gems of `doc` that are over their limits to `warnings`.
pub(in crate::calc) fn add_gem_warnings(
    doc: &BuildDocument,
    data: &GameDataBundle,
    limits: GemLimits,
    warnings: &mut CalcWarnings,
) {
    let groups = active_skill_set(doc).map_or(&[][..], |set| &set.groups);
    let enabled = || groups.iter().filter(|group| group.enabled);
    warnings.socket_limit = enabled()
        .filter(|group| support_count(group, data) > MAX_GROUP_SUPPORTS)
        .map(|group| display_label(group, data))
        .collect();
    let used = enabled()
        .filter(|group| uses_skill_slot(group, data))
        .count();
    let used = u32::try_from(used).unwrap_or(u32::MAX);
    warnings.gem_groups = (used > limits.skill_slots).then_some(GemGroupCount {
        max: limits.skill_slots,
        used,
    });
    warnings.lineage_limit = gem_uses(enabled(), data)
        .into_iter()
        .filter(|gem| gem.lineage_support && gem.groups.len() > count(limits.lineage_copies))
        .map(|gem| LineageLimit {
            gem: gem.name.to_owned(),
            max: limits.lineage_copies,
            groups: gem.groups,
        })
        .collect();
}

fn count(value: u32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

/// The supports of a group that count towards its limit: its enabled support gems
/// (`gem.supportEffect` without the hidden ones). The supports that hide are parts of skill
/// gems.
fn support_count(group: &SkillGroup, data: &GameDataBundle) -> usize {
    group
        .gems
        .iter()
        .filter(|gem| gem.enabled && gem_skill(data, gem).is_some_and(|skill| skill.is_support))
        .count()
}

/// Whether a group uses a skill slot: it has an enabled gem that is not a support and that no
/// item or passive grants. Only the first gem of a group that an item or a passive grants comes
/// from it (`activeGemInstance.fromItem` and `fromTree` in `CalcSetup.lua:1999-2001`).
fn uses_skill_slot(group: &SkillGroup, data: &GameDataBundle) -> bool {
    let granted_group = group.source.as_deref().is_some_and(|source| {
        source.starts_with("Item:") || source.starts_with("Tree:") || source == "Default Attack"
    });
    group
        .gems
        .iter()
        .enumerate()
        .filter(|(_, gem)| gem.enabled)
        .any(|(index, gem)| {
            // A gem without data is a skill gem that nothing grants.
            let skill = gem_skill(data, gem);
            let support = skill.is_some_and(|skill| skill.is_support);
            let from_source = skill.is_some_and(|skill| skill.origin != SkillOrigin::Gem);
            let first_of_granted = granted_group && index == 0;
            !(support || from_source || first_of_granted)
        })
}

/// The gems of the groups, each with the labels of the groups that have it, in the order of their
/// first group.
fn gem_uses<'a>(
    groups: impl Iterator<Item = &'a SkillGroup>,
    data: &'a GameDataBundle,
) -> Vec<GemUse<'a>> {
    let mut uses: Vec<GemUse<'a>> = Vec::new();
    for group in groups {
        let label = display_label(group, data);
        for gem in group.gems.iter().filter(|gem| gem.enabled) {
            let Some(def) = gem_def(data, gem) else {
                continue;
            };
            let index = uses.iter().position(|other| other.name == def.name);
            let index = index.unwrap_or_else(|| {
                uses.push(GemUse {
                    name: &def.name,
                    lineage_support: def.is_support && def.is_lineage,
                    groups: Vec::new(),
                });
                uses.len() - 1
            });
            if let Some(gem_use) = uses.get_mut(index) {
                gem_use.groups.push(label.clone());
            }
        }
    }
    uses
}

/// The label of a group: its own label, or the names of its enabled skill gems
/// (`group.displayLabel` in `CalcSetup.lua:2459-2477`).
pub(in crate::calc) fn display_label(group: &SkillGroup, data: &GameDataBundle) -> String {
    if let Some(label) = group
        .label
        .as_deref()
        .filter(|label| !label.trim().is_empty())
    {
        return label.to_owned();
    }
    let names: Vec<&str> = group
        .gems
        .iter()
        .filter(|gem| gem.enabled)
        .filter_map(|gem| Some((gem, gem_skill(data, gem)?)))
        .filter(|(_, skill)| !skill.is_support)
        .map(|(gem, skill)| gem_name(gem, skill, data))
        .collect();
    if names.is_empty() {
        "<No active skills>".to_owned()
    } else {
        names.join(", ")
    }
}

fn gem_name<'a>(gem: &'a GemSpec, skill: &'a SkillDef, data: &'a GameDataBundle) -> &'a str {
    if skill.name.starts_with("Companion:") || skill.name.starts_with("Spectre:") {
        return &gem.name_spec;
    }
    gem_def(data, gem).map_or(&skill.name, |def| &def.name)
}
