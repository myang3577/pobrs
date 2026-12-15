//! Enchantments of an existing cluster jewel (`ItemsTab.lua`, `CraftClusterJewel`).

use std::ops::Range;

use pob_data_gen::game_data::{ClusterJewelDef, ClusterJewelSkillDef, GameDataBundle};
use pob_poe2::item::{LineFlag, parse_mod_line};
use serde::{Deserialize, Serialize};

use crate::AppError;
use crate::state::items::craft::invalid;
use crate::state::items::craft::text::CraftText;

/// Legacy small cluster skills hidden by upstream `PoB` (`ItemsTab.lua`).
const UNAVAILABLE_CLUSTER_SKILLS: [&str; 3] = [
    "affliction_strength",
    "affliction_dexterity",
    "affliction_intelligence",
];

const SKILL_PROPERTY: &str = "Cluster Jewel Skill:";
const GRANT_PREFIX: &str = "Added Small Passive Skills grant:";
const COUNT_PROPERTY: &str = "Cluster Jewel Node Count:";

/// The enchantments of a cluster jewel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterState {
    /// Number of added passive skills.
    pub passive_count: u8,
    /// Smallest number of added passive skills of the base.
    pub min_passives: u8,
    /// Largest number of added passive skills of the base.
    pub max_passives: u8,
    /// Enchantment skill, if the item has one of `skills`.
    pub skill_id: Option<String>,
    /// Enchantment skills of the base, sorted by name.
    pub skills: Vec<ClusterSkillOption>,
}

/// An enchantment skill of a cluster jewel base.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterSkillOption {
    /// Enchantment skill ID.
    pub id: String,
    /// Name of the skill.
    pub name: String,
}

/// New enchantments of a cluster jewel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClusterPatch {
    /// Enchantment skill ID.
    pub skill_id: String,
    /// Number of added passive skills.
    pub passive_count: u8,
}

/// The enchantment lines of a cluster jewel.
pub(super) fn cluster_enchants(
    passive_count: u8,
    sockets: u8,
    skill: &ClusterJewelSkillDef,
) -> Vec<String> {
    let mut enchants = vec![format!("Adds {passive_count} Passive Skills")];
    match sockets {
        0 => {}
        1 => enchants.push("1 Added Passive Skill is a Jewel Socket".to_owned()),
        n => enchants.push(format!("{n} Added Passive Skills are Jewel Sockets")),
    }
    enchants.extend(skill.enchant.iter().cloned());
    enchants
}

/// The skills of a base that upstream offers, sorted by name.
pub(super) fn available_skills(jewel: &ClusterJewelDef) -> Vec<&ClusterJewelSkillDef> {
    let mut skills: Vec<_> = jewel
        .skills
        .iter()
        .filter(|skill| !UNAVAILABLE_CLUSTER_SKILLS.contains(&skill.id.as_str()))
        .collect();
    skills.sort_by_cached_key(|skill| (skill.name.to_ascii_lowercase(), skill.id.clone()));
    skills
}

fn is_enchant(text: &str) -> bool {
    let parsed = parse_mod_line(text);
    parsed.has(LineFlag::Enchant)
        || parsed.has(LineFlag::Crafted)
        || parsed.line.starts_with("Adds ")
        || parsed.line.starts_with(GRANT_PREFIX)
        || parsed.line.ends_with(" a Jewel Socket")
        || parsed.line.ends_with(" are Jewel Sockets")
}

fn added_passives(line: &str) -> Option<u8> {
    line.strip_prefix("Adds ")?
        .strip_suffix(" Passive Skills")?
        .parse()
        .ok()
}

impl CraftText {
    fn cluster_base<'a>(&self, data: Option<&'a GameDataBundle>) -> Option<&'a ClusterJewelDef> {
        if matches!(self.properties.rarity.as_str(), "UNIQUE" | "RELIC") {
            return None;
        }
        data?.cluster_jewel_by_base(&self.properties.base_name)
    }

    fn property(&self, key: &str) -> Option<String> {
        self.current_text().lines().find_map(|line| {
            line.trim()
                .strip_prefix(key)
                .map(|text| text.trim().to_owned())
        })
    }

    /// A two-line enchantment counts as one implicit in upstream item text.
    fn cluster_grants(&self) -> impl Iterator<Item = (Range<usize>, String)> {
        self.source_lines().filter_map(|(index, source)| {
            let line = parse_mod_line(self.text_at(index)).line;
            line.starts_with(GRANT_PREFIX).then_some((source, line))
        })
    }

    /// The enchantments of the item, when it is a cluster jewel that is not unique.
    pub(in crate::state::items::craft) fn cluster_state(
        &self,
        data: Option<&GameDataBundle>,
    ) -> Option<ClusterState> {
        let jewel = self.cluster_base(data)?;
        let grants: Vec<_> = self.cluster_grants().map(|(_, line)| line).collect();
        let skills = available_skills(jewel);
        let skill = self
            .property(SKILL_PROPERTY)
            .and_then(|id| skills.iter().find(|skill| skill.id == id))
            .or_else(|| {
                skills.iter().find(|skill| {
                    skill
                        .enchant
                        .iter()
                        .all(|line| grants.iter().any(|text| text.eq_ignore_ascii_case(line)))
                })
            });
        let passive_count = self
            .property(COUNT_PROPERTY)
            .and_then(|count| count.parse().ok())
            .or_else(|| {
                self.implicit_texts()
                    .find_map(|text| added_passives(&parse_mod_line(text).line))
            })
            .unwrap_or(jewel.min_nodes);
        Some(ClusterState {
            passive_count: passive_count.clamp(jewel.min_nodes, jewel.max_nodes),
            min_passives: jewel.min_nodes,
            max_passives: jewel.max_nodes,
            skill_id: skill.map(|skill| skill.id.clone()),
            skills: skills
                .iter()
                .map(|skill| ClusterSkillOption {
                    id: skill.id.clone(),
                    name: skill.name.clone(),
                })
                .collect(),
        })
    }

    /// Replaces the enchantments of a cluster jewel. The modifiers stay.
    pub(in crate::state::items::craft) fn set_cluster(
        &mut self,
        patch: &ClusterPatch,
        data: Option<&GameDataBundle>,
    ) -> Result<(), AppError> {
        let jewel = self
            .cluster_base(data)
            .ok_or_else(|| invalid("this item is not a cluster jewel that can be crafted"))?;
        let skill = available_skills(jewel)
            .into_iter()
            .find(|skill| skill.id == patch.skill_id)
            .ok_or_else(|| invalid(format!("unknown cluster jewel skill '{}'", patch.skill_id)))?;
        let count = patch.passive_count;
        if !(jewel.min_nodes..=jewel.max_nodes).contains(&count) {
            return Err(invalid(format!(
                "{} requires {} to {} passive skills",
                jewel.base_name, jewel.min_nodes, jewel.max_nodes
            )));
        }
        self.set_properties(
            |line| line.starts_with(SKILL_PROPERTY) || line.starts_with(COUNT_PROPERTY),
            [
                format!("{SKILL_PROPERTY} {}", skill.id),
                format!("{COUNT_PROPERTY} {count}"),
            ],
        );
        self.remove_implicits(is_enchant);
        let rest: Vec<_> = self.cluster_grants().map(|(source, _)| source).collect();
        for lines in rest {
            self.remove_source(&lines);
        }
        for line in cluster_enchants(count, jewel.max_sockets, skill) {
            self.insert_mod(format!("{{enchant}}{line}"), true);
        }
        self.refresh_implicit_header();
        Ok(())
    }
}
