//! Reader for `<Spec>` passive tree elements.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::reader::Reader;
use super::unmodelled::{Unmodelled, part_key};
use super::{AttributeOverride, BuildXmlError, NodeOverride, TreeSpec};

/// Format of the node IDs of cluster jewel passives in a spec (`clusterHashFormatVersion`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClusterHashFormat {
    /// Version 1: upstream saved the spec before the format had a version. A load converts the
    /// IDs to the current format.
    Legacy,
    /// Version 2.
    #[default]
    Current,
}

impl ClusterHashFormat {
    /// The `clusterHashFormatVersion` value.
    #[must_use]
    pub const fn version(self) -> u32 {
        match self {
            Self::Legacy => 1,
            Self::Current => 2,
        }
    }

    /// The format of a spec: the attribute, or version 1 when the spec has a `nodes` attribute
    /// and no version (`PassiveSpec:Load`).
    fn read(node: &mut Reader<'_, '_>) -> Self {
        let version = node
            .text("clusterHashFormatVersion")
            .and_then(|text| text.trim().parse::<f64>().ok());
        let legacy = version.map_or_else(|| node.attribute("nodes").is_some(), |v| v < 2.0);
        if legacy { Self::Legacy } else { Self::Current }
    }
}

/// An `<other>` child of an `<AttributeOverride>`: a node switched to an attribute option that has
/// no node list of its own, for example `Damage` (`PassiveSpec:Save`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtherAttribute {
    /// Switched node ID (`id`).
    pub node_id: u32,
    /// Name of the attribute option (`dn`).
    pub name: String,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

/// A `<VariantOverride>`: the chosen variant of a multiple-choice variant node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariantOverride {
    /// Multiple-choice variant node ID (`nodeId`).
    pub node_id: u32,
    /// Effect ID of the chosen variant (`effectId`).
    pub effect_id: u32,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

/// Reads all `<Spec>` children of a `<Tree>` element.
pub(super) fn read_specs(tree: &mut Reader<'_, '_>) -> Result<Vec<TreeSpec>, BuildXmlError> {
    tree.children("Spec").into_iter().map(read_spec).collect()
}

fn read_spec(mut node: Reader<'_, '_>) -> Result<TreeSpec, BuildXmlError> {
    let mut spec = TreeSpec {
        title: node.text("title"),
        tree_version: node.text("treeVersion"),
        cluster_hash_format: ClusterHashFormat::read(&mut node),
        class_id: node.parse("classId")?,
        ascend_class_id: node.parse("ascendClassId")?,
        secondary_ascend_class_id: node.parse("secondaryAscendClassId")?.unwrap_or(0),
        class_internal_id: node.parse("classInternalId")?,
        ascendancy_internal_id: node.text("ascendancyInternalId"),
        nodes: node.id_list("nodes")?,
        mastery_effects: mastery_effects(&mut node)?,
        ..TreeSpec::default()
    };
    let mut parts = Unmodelled::default();
    if let Some(url) = node.child("URL") {
        let text = url.own_text().trim().to_owned();
        spec.url = (!text.is_empty()).then_some(text);
        parts.add_part("URL", url.unmodelled()?);
    }
    if let Some(sockets) = node.child("Sockets") {
        parts.add_part("Sockets", read_sockets(sockets, &mut spec)?);
    }
    if let Some(overrides) = node.child("Overrides") {
        parts.add_part("Overrides", read_overrides(overrides, &mut spec)?);
    }
    if let Some(notes) = node.child("Notes") {
        parts.add_part("Notes", read_notes(notes, &mut spec)?);
    }
    for mut set in node.children_where(|n| weapon_set_number(n.tag_name().name()).is_some()) {
        if let Some(number) = weapon_set_number(set.name()) {
            spec.weapon_sets.insert(number, set.id_list("nodes")?);
            parts.add_part(set.name(), set.unmodelled()?);
        }
    }
    spec.unmodelled = Unmodelled {
        parts: parts.parts,
        ..node.unmodelled()?
    };
    Ok(spec)
}

pub(super) fn weapon_set_number(name: &str) -> Option<u32> {
    name.strip_prefix("WeaponSet")?.parse().ok()
}

/// Reads the author notes of nodes (`PoE` 2 `PassiveSpec:Load`). The text is the element body,
/// or the older `text` attribute. Notes without a node ID or text are dropped, as upstream does.
fn read_notes(mut notes: Reader<'_, '_>, spec: &mut TreeSpec) -> Result<Unmodelled, BuildXmlError> {
    let mut parts = Unmodelled::default();
    for mut note in notes.children("Note") {
        let Some(node_id) = note.parse::<u32>("nodeId").ok().flatten() else {
            continue;
        };
        let body = note.own_text();
        let text = note.text("text");
        let text = if body.is_empty() {
            text.unwrap_or_default()
        } else {
            body
        };
        if text.is_empty() {
            continue;
        }
        spec.node_notes.insert(node_id, text);
        parts.add_part(part_key("Note", node_id), note.unmodelled()?);
    }
    Ok(Unmodelled {
        parts: parts.parts,
        ..notes.unmodelled()?
    })
}

fn read_sockets(
    mut sockets: Reader<'_, '_>,
    spec: &mut TreeSpec,
) -> Result<Unmodelled, BuildXmlError> {
    let mut parts = Unmodelled::default();
    for mut socket in sockets.children("Socket") {
        let node_id: u32 = socket.required("nodeId")?;
        spec.sockets.insert(node_id, socket.required("itemId")?);
        parts.add_part(part_key("Socket", node_id), socket.unmodelled()?);
    }
    Ok(Unmodelled {
        parts: parts.parts,
        ..sockets.unmodelled()?
    })
}

/// Parses `{node,effect},{node,effect}` into pairs.
fn mastery_effects(node: &mut Reader<'_, '_>) -> Result<Vec<(u32, u32)>, BuildXmlError> {
    let Some(value) = node.attribute("masteryEffects") else {
        return Ok(Vec::new());
    };
    let fail = || node.invalid("masteryEffects", value);
    value
        .split('}')
        .map(|part| {
            part.trim()
                .trim_start_matches(',')
                .trim()
                .trim_start_matches('{')
        })
        .filter(|part| !part.trim().is_empty())
        .map(|part| {
            let (mastery, effect) = part.split_once(',').ok_or_else(fail)?;
            Ok((
                mastery.trim().parse().map_err(|_| fail())?,
                effect.trim().parse().map_err(|_| fail())?,
            ))
        })
        .collect()
}

fn read_overrides(
    mut overrides: Reader<'_, '_>,
    spec: &mut TreeSpec,
) -> Result<Unmodelled, BuildXmlError> {
    for mut node in overrides.children("Override") {
        spec.overrides.push(NodeOverride {
            node_id: node.required("nodeId")?,
            name: node.text("dn"),
            icon: node.text("icon"),
            active_effect_image: node.text("activeEffectImage"),
            lines: node
                .own_text()
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect(),
            unmodelled: node.unmodelled()?,
        });
    }
    for mut node in overrides.children("VariantOverride") {
        spec.variant_overrides.push(VariantOverride {
            node_id: node.required("nodeId")?,
            effect_id: node.required("effectId")?,
            unmodelled: node.unmodelled()?,
        });
    }
    for mut node in overrides.children("AttributeOverride") {
        let mut entry = AttributeOverride {
            str_nodes: node.id_list("strNodes")?,
            dex_nodes: node.id_list("dexNodes")?,
            int_nodes: node.id_list("intNodes")?,
            ..AttributeOverride::default()
        };
        for mut other in node.children("other") {
            entry.others.push(OtherAttribute {
                node_id: other.required("id")?,
                name: other.text("dn").unwrap_or_default(),
                unmodelled: other.unmodelled()?,
            });
        }
        entry.unmodelled = node.unmodelled()?;
        spec.attribute_overrides.push(entry);
    }
    overrides.unmodelled()
}

impl TreeSpec {
    /// Returns nodes allocated only in weapon sets other than `active_weapon_set`.
    #[must_use]
    pub fn inactive_weapon_set_nodes(&self, active_weapon_set: u32) -> BTreeSet<u32> {
        let in_active: BTreeSet<u32> = self
            .weapon_sets
            .get(&active_weapon_set)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        self.weapon_sets
            .iter()
            .filter(|&(&set, _)| set != active_weapon_set)
            .flat_map(|(_, nodes)| nodes.iter().copied())
            .filter(|id| !in_active.contains(id))
            .collect()
    }
}
