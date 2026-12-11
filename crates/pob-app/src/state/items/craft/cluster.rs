//! `PoE` 1 Cluster Jewel catalog, rollable affix queries, and canonical item crafting.

use std::collections::HashSet;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::{
    AffixSource, AffixType, ClusterJewelDef, ClusterJewelSkillDef, GameDataBundle, ItemAffixDef,
};
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use pob_poe1::calc::{cluster_subgraphs, expansion_socket_max_size, is_child_expansion_socket};
use serde::{Deserialize, Serialize};

use super::super::{new_raw_item, next_item_id};
use super::affix_pool::{AffixGroupOption, EffectiveItemTags, affix_spawn_weight, group_affixes};
use super::{checked_text, invalid};
use crate::state::edit::{active_spec_mut, not_found};
use crate::state::jewels::validate_socket_node;
use crate::{AppError, AppState};

/// Legacy small cluster skills hidden by upstream `PoB` (`ItemsTab.lua`).
const UNAVAILABLE_CLUSTER_SKILLS: [&str; 3] = [
    "affliction_strength",
    "affliction_dexterity",
    "affliction_intelligence",
];

const DEFAULT_CLUSTER_ITEM_LEVEL: u16 = 84;
const DEFAULT_CLUSTER_NAME: &str = "Crafted Cluster Jewel";
const NOTABLE_PREFIX: &str = "1 Added Passive Skill is ";

/// Catalog of `PoE` 1 cluster jewel sizes, node ranges, and enchantment skills.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterJewelCatalog {
    /// Available cluster jewel definitions ordered Small, Medium, Large.
    pub jewels: Vec<ClusterJewelDef>,
}

/// One rollable notable passive option on a cluster jewel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterJewelNotableOption {
    /// Affix identifier in `GameDataBundle::item_affixes`.
    pub id: String,
    /// Passive tree notable name (for example `Feed the Fury`).
    pub name: String,
    /// Prefix or suffix slot of the notable.
    pub affix_type: AffixType,
    /// Required item level.
    pub level: u16,
    /// Spawn weight for the selected size and skill.
    pub weight: u32,
    /// Semantic modifier tags.
    pub mod_tags: Vec<String>,
}

/// Rollable notables and small-passive prefix/suffix groups for a `(base_name, skill_id)` pair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterJewelAffixPool {
    /// Cluster jewel base name (`Small`, `Medium`, or `Large Cluster Jewel`).
    pub base_name: String,
    /// Selected enchantment skill ID.
    pub skill_id: String,
    /// Human-readable enchantment skill name.
    pub skill_name: String,
    /// Rollable notable passives sorted by name.
    pub notables: Vec<ClusterJewelNotableOption>,
    /// Rollable non-notable prefix groups (for example increased effect or added life).
    pub prefixes: Vec<AffixGroupOption>,
    /// Rollable non-notable suffix groups (for example resistances or attributes).
    pub suffixes: Vec<AffixGroupOption>,
}

/// Specification for crafting a `PoE` 1 Cluster Jewel into canonical `PoB` item text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterJewelCraftSpec {
    /// `Small Cluster Jewel`, `Medium Cluster Jewel`, or `Large Cluster Jewel`.
    pub base_name: String,
    /// Number of added passive skills within the size's `min_nodes..=max_nodes`.
    pub passive_count: u8,
    /// Enchantment skill ID from [`ClusterJewelDef::skills`].
    pub skill_id: String,
    /// Up to `max_notables` notable affix IDs or notable display names.
    #[serde(default)]
    pub notables: Vec<String>,
    /// Additional prefix/suffix affix IDs from `ModJewelCluster.lua`.
    #[serde(default)]
    pub extra_affix_ids: Vec<String>,
    /// Number of added jewel sockets (`0` for Small, `1` for Medium, `2` for Large).
    ///
    /// When omitted (`None`), defaults to the base jewel's canonical fixed `max_sockets`, matching
    /// upstream `PoB` (`ItemsTab:CraftClusterJewel`). Passing `Some(n)` overrides the socket count
    /// up to `max_sockets`.
    #[serde(default)]
    pub sockets: Option<u8>,
    /// Item level written to the item header (defaults to 84).
    #[serde(default)]
    pub item_level: Option<u16>,
    /// Custom rare item title (defaults to `Crafted Cluster Jewel`).
    #[serde(default)]
    pub name: Option<String>,
    /// Optional allocated passive tree jewel socket node ID to socket the crafted jewel into.
    #[serde(default)]
    pub equip_socket_node_id: Option<u32>,
}

fn require_poe1_data(state: &AppState) -> Result<&GameDataBundle, AppError> {
    if let Some(doc) = state.active_build()
        && doc.game != Game::Poe1
    {
        return Err(invalid("cluster jewels require Path of Exile 1"));
    }
    let bundle = state
        .bundle(Game::Poe1)
        .ok_or(AppError::BundleNotLoaded(Game::Poe1))?;
    Ok(&bundle.data)
}

fn resolve_cluster_and_skill<'a>(
    data: &'a GameDataBundle,
    base_name: &str,
    skill_id: &str,
) -> Result<(&'a ClusterJewelDef, &'a ClusterJewelSkillDef), AppError> {
    let jewel = data
        .cluster_jewel_by_base(base_name.trim())
        .ok_or_else(|| invalid(format!("unknown cluster jewel base '{base_name}'")))?;
    let skill = jewel
        .skills
        .iter()
        .find(|skill| skill.id.eq_ignore_ascii_case(skill_id.trim()))
        .ok_or_else(|| {
            invalid(format!(
                "unknown cluster jewel skill '{skill_id}' for '{}'",
                jewel.base_name
            ))
        })?;
    Ok((jewel, skill))
}

fn cluster_tags(jewel: &ClusterJewelDef, skill: &ClusterJewelSkillDef) -> HashSet<String> {
    let size_tag = format!("expansion_jewel_{}", jewel.size.to_ascii_lowercase());
    HashSet::from([
        "default".to_owned(),
        "jewel".to_owned(),
        size_tag,
        skill.tag.clone(),
    ])
}

fn notable_name_from_affix(affix: &ItemAffixDef) -> Option<&str> {
    affix
        .lines
        .first()
        .and_then(|line| line.strip_prefix(NOTABLE_PREFIX))
        .map(str::trim)
        .filter(|name| !name.is_empty() && !name.eq_ignore_ascii_case("a Jewel Socket"))
}

fn rollable_cluster_affixes<'a>(
    data: &'a GameDataBundle,
    jewel: &ClusterJewelDef,
    skill: &ClusterJewelSkillDef,
) -> Vec<(&'a ItemAffixDef, u32)> {
    let tags = EffectiveItemTags::from_tags(cluster_tags(jewel, skill));
    data.item_affixes
        .iter()
        .filter(|affix| {
            affix.source == AffixSource::ClusterJewel
                && matches!(affix.affix_type, AffixType::Prefix | AffixType::Suffix)
        })
        .filter_map(|affix| {
            let weight = affix_spawn_weight(affix, None, &tags)?;
            Some((affix, weight))
        })
        .collect()
}

fn resolve_notables<'a>(
    requested: &[String],
    rollable: &[(&'a ItemAffixDef, u32)],
    max_notables: u8,
) -> Result<Vec<&'a ItemAffixDef>, AppError> {
    if requested.len() > usize::from(max_notables) {
        return Err(invalid(format!(
            "at most {max_notables} notables allowed on this cluster jewel"
        )));
    }
    let mut chosen = Vec::with_capacity(requested.len());
    let mut seen_ids = HashSet::new();
    for entry in requested {
        let needle = entry.trim();
        let matched = rollable
            .iter()
            .map(|&(affix, _)| affix)
            .find(|affix| {
                notable_name_from_affix(affix).is_some_and(|notable| {
                    affix.id.eq_ignore_ascii_case(needle) || notable.eq_ignore_ascii_case(needle)
                })
            })
            .ok_or_else(|| {
                invalid(format!(
                    "notable '{entry}' is not rollable on this cluster jewel skill"
                ))
            })?;
        if !seen_ids.insert(matched.id.as_str()) {
            return Err(invalid(format!("duplicate notable '{entry}'")));
        }
        chosen.push(matched);
    }
    Ok(chosen)
}

fn resolve_extra_affixes<'a>(
    requested: &[String],
    rollable: &[(&'a ItemAffixDef, u32)],
) -> Result<Vec<&'a ItemAffixDef>, AppError> {
    let mut chosen = Vec::with_capacity(requested.len());
    for affix_id in requested {
        let needle = affix_id.trim();
        let matched = rollable
            .iter()
            .map(|&(affix, _)| affix)
            .find(|affix| affix.id == needle)
            .ok_or_else(|| {
                invalid(format!(
                    "cluster affix '{affix_id}' is not rollable on this cluster jewel"
                ))
            })?;
        if matched
            .lines
            .first()
            .is_some_and(|line| line.starts_with(NOTABLE_PREFIX))
        {
            return Err(invalid(format!(
                "notable affix '{}' must be passed in notables, not extra_affix_ids",
                matched.id
            )));
        }
        chosen.push(matched);
    }
    Ok(chosen)
}

fn validate_affix_budget(affixes: &[&ItemAffixDef], item_level: u16) -> Result<(), AppError> {
    let mut groups = HashSet::new();
    let mut prefixes = 0usize;
    let mut suffixes = 0usize;
    for &affix in affixes {
        if affix.level > item_level {
            return Err(invalid(format!(
                "cluster affix '{}' requires item level {} (got {item_level})",
                affix.id, affix.level
            )));
        }
        let group = if affix.group.is_empty() {
            affix.id.as_str()
        } else {
            affix.group.as_str()
        };
        if !groups.insert(group) {
            return Err(invalid(format!("duplicate cluster affix group '{group}'")));
        }
        match affix.affix_type {
            AffixType::Prefix => prefixes += 1,
            AffixType::Suffix => suffixes += 1,
            _ => {}
        }
    }
    if prefixes > 2 || suffixes > 2 {
        return Err(invalid(format!(
            "cluster jewels allow at most 2 prefixes and 2 suffixes (got {prefixes}P/{suffixes}S)"
        )));
    }
    Ok(())
}

fn cluster_size_index(size: &str) -> Option<u32> {
    match size.to_ascii_lowercase().as_str() {
        "small" => Some(0),
        "medium" => Some(1),
        "large" => Some(2),
        _ => None,
    }
}

fn expansion_size_name(size: u32) -> &'static str {
    match size {
        0 => "Small",
        1 => "Medium",
        2 => "Large",
        _ => "unknown",
    }
}

fn validate_cluster_destination_socket(
    doc: &BuildDocument,
    tree: Option<&PassiveTreeData>,
    node_id: u32,
    jewel: &ClusterJewelDef,
) -> Result<(), AppError> {
    validate_socket_node(doc, tree, node_id)?;
    let Some(max_size) = expansion_socket_max_size(node_id) else {
        return Err(invalid(format!(
            "jewel socket {node_id} is not a cluster jewel expansion socket"
        )));
    };
    let jewel_size = cluster_size_index(&jewel.size)
        .ok_or_else(|| invalid(format!("unknown cluster jewel size '{}'", jewel.size)))?;
    if jewel_size > max_size {
        return Err(invalid(format!(
            "{} does not fit in {} expansion socket {node_id}",
            jewel.base_name,
            expansion_size_name(max_size)
        )));
    }
    if is_child_expansion_socket(node_id)
        && let Some(tree) = tree
        && !cluster_subgraphs(doc, tree)
            .nodes
            .iter()
            .any(|node| node.id == node_id && node.kind == NodeKind::JewelSocket)
    {
        return Err(invalid(format!(
            "expansion socket {node_id} is not mounted by a parent cluster jewel"
        )));
    }
    Ok(())
}

fn build_cluster_item_text(
    spec: &ClusterJewelCraftSpec,
    jewel: &ClusterJewelDef,
    skill: &ClusterJewelSkillDef,
    affixes: &[&ItemAffixDef],
    sockets: u8,
    item_level: u16,
) -> Result<String, AppError> {
    let name = match spec.name.as_deref() {
        Some(raw) if !raw.trim().is_empty() => checked_text(raw)?,
        _ => DEFAULT_CLUSTER_NAME,
    };
    let mut enchants = vec![format!("Adds {} Passive Skills", spec.passive_count)];
    match sockets {
        0 => {}
        1 => enchants.push("1 Added Passive Skill is a Jewel Socket".to_owned()),
        n => enchants.push(format!("{n} Added Passive Skills are Jewel Sockets")),
    }
    enchants.extend(skill.enchant.iter().cloned());

    let mut lines = vec![
        "Rarity: RARE".to_owned(),
        name.to_owned(),
        jewel.base_name.clone(),
        format!("Item Level: {item_level}"),
        format!("Implicits: {}", enchants.len()),
    ];
    for enchant in enchants {
        lines.push(format!("{{enchant}}{enchant}"));
    }
    for affix in affixes {
        for line in &affix.lines {
            lines.push(line.clone());
        }
    }
    Ok(lines.join("\n"))
}

impl AppState {
    /// Returns the `PoE` 1 cluster jewel catalog (sizes, node ranges, and enchantment skills).
    ///
    /// # Errors
    ///
    /// Returns an error if the active build is `PoE` 2 or the `PoE` 1 game bundle is not loaded.
    pub fn cluster_jewel_catalog(&self) -> Result<ClusterJewelCatalog, AppError> {
        let data = require_poe1_data(self)?;
        let jewels = data
            .cluster_jewels
            .iter()
            .cloned()
            .map(|mut jewel| {
                jewel
                    .skills
                    .retain(|skill| !UNAVAILABLE_CLUSTER_SKILLS.contains(&skill.id.as_str()));
                jewel.skills.sort_by(|a, b| {
                    a.name
                        .to_ascii_lowercase()
                        .cmp(&b.name.to_ascii_lowercase())
                        .then_with(|| a.id.cmp(&b.id))
                });
                jewel
            })
            .collect();
        Ok(ClusterJewelCatalog { jewels })
    }

    /// Returns the rollable notables, prefixes, and suffixes for a `PoE` 1 cluster jewel base and
    /// enchantment skill.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build is `PoE` 2, the `PoE` 1 game bundle is not loaded, or
    /// `base_name` / `skill_id` is unknown.
    pub fn cluster_jewel_affixes(
        &self,
        base_name: &str,
        skill_id: &str,
    ) -> Result<ClusterJewelAffixPool, AppError> {
        let data = require_poe1_data(self)?;
        let (jewel, skill) = resolve_cluster_and_skill(data, base_name, skill_id)?;
        let rollable = rollable_cluster_affixes(data, jewel, skill);

        let mut notables = Vec::new();
        let mut prefix_entries = Vec::new();
        let mut suffix_entries = Vec::new();
        for (affix, weight) in rollable {
            if let Some(name) = notable_name_from_affix(affix) {
                notables.push(ClusterJewelNotableOption {
                    id: affix.id.clone(),
                    name: name.to_owned(),
                    affix_type: affix.affix_type,
                    level: affix.level,
                    weight,
                    mod_tags: affix.mod_tags.clone(),
                });
            } else if affix.affix_type == AffixType::Prefix {
                prefix_entries.push((affix, weight));
            } else if affix.affix_type == AffixType::Suffix {
                suffix_entries.push((affix, weight));
            }
        }
        notables.sort_by(|a, b| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });

        Ok(ClusterJewelAffixPool {
            base_name: jewel.base_name.clone(),
            skill_id: skill.id.clone(),
            skill_name: skill.name.clone(),
            notables,
            prefixes: group_affixes(prefix_entries),
            suffixes: group_affixes(suffix_entries),
        })
    }

    /// Crafts a `PoE` 1 Cluster Jewel, adds it to the build's item pool, optionally sockets it
    /// into an allocated passive tree jewel socket, and returns the new item ID.
    ///
    /// Records a single undo step and invalidates cached build calculations.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, the build is not `PoE` 1, the `PoE` 1 game bundle
    /// is not loaded, any field of `spec` is invalid, or `equip_socket_node_id` is not an
    /// allocated cluster jewel expansion socket compatible with the crafted jewel size.
    pub fn craft_cluster_jewel(&mut self, spec: &ClusterJewelCraftSpec) -> Result<u32, AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            if doc.game != Game::Poe1 {
                return Err(invalid("cluster jewels require Path of Exile 1"));
            }
            let data = &state
                .bundle(Game::Poe1)
                .ok_or(AppError::BundleNotLoaded(Game::Poe1))?
                .data;
            let (jewel, skill) = resolve_cluster_and_skill(data, &spec.base_name, &spec.skill_id)?;
            if let Some(node_id) = spec.equip_socket_node_id {
                validate_cluster_destination_socket(doc, state.active_tree()?, node_id, jewel)?;
            }
            if spec.passive_count < jewel.min_nodes || spec.passive_count > jewel.max_nodes {
                return Err(invalid(format!(
                    "{} requires {}..={} passive skills (got {})",
                    jewel.base_name, jewel.min_nodes, jewel.max_nodes, spec.passive_count
                )));
            }
            let sockets = spec.sockets.unwrap_or(jewel.max_sockets);
            if sockets > jewel.max_sockets {
                return Err(invalid(format!(
                    "{} allows at most {} jewel sockets (got {sockets})",
                    jewel.base_name, jewel.max_sockets
                )));
            }
            let item_level = spec.item_level.unwrap_or(DEFAULT_CLUSTER_ITEM_LEVEL);
            let rollable = rollable_cluster_affixes(data, jewel, skill);
            let mut affixes = resolve_notables(&spec.notables, &rollable, jewel.max_notables)?;
            affixes.extend(resolve_extra_affixes(&spec.extra_affix_ids, &rollable)?);
            validate_affix_budget(&affixes, item_level)?;
            let text = build_cluster_item_text(spec, jewel, skill, &affixes, sockets, item_level)?;

            let doc = state.active_build_mut()?;
            let item_id = next_item_id(doc);
            doc.items.push(new_raw_item(item_id, &text));
            if let Some(node_id) = spec.equip_socket_node_id {
                let spec_mut =
                    active_spec_mut(doc).ok_or_else(|| not_found("passive tree spec"))?;
                spec_mut.sockets.insert(node_id, item_id);
            }
            Ok(item_id)
        })
    }
}
