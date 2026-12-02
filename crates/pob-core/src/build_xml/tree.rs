//! Reader for `<Spec>` passive tree elements.

use roxmltree::Node;

use super::BuildXmlError;
use super::attrs::{child, elements, id_list, invalid, own_text, parse, required, text};
use super::{AttributeOverride, NodeOverride, TreeSpec};

/// Reads all `<Spec>` children of a `<Tree>` element.
pub(super) fn read_specs(tree: Node<'_, '_>) -> Result<Vec<TreeSpec>, BuildXmlError> {
    elements(tree)
        .filter(|n| n.has_tag_name("Spec"))
        .map(read_spec)
        .collect()
}

fn read_spec(node: Node<'_, '_>) -> Result<TreeSpec, BuildXmlError> {
    let mut spec = TreeSpec {
        title: text(node, "title"),
        tree_version: text(node, "treeVersion"),
        class_id: parse(node, "classId")?,
        ascend_class_id: parse(node, "ascendClassId")?,
        secondary_ascend_class_id: parse(node, "secondaryAscendClassId")?.unwrap_or(0),
        class_internal_id: parse(node, "classInternalId")?,
        ascendancy_internal_id: text(node, "ascendancyInternalId"),
        nodes: id_list(node, "nodes")?,
        mastery_effects: mastery_effects(node)?,
        ..TreeSpec::default()
    };
    if let Some(url) = child(node, "URL") {
        let url = own_text(url).trim().to_owned();
        spec.url = (!url.is_empty()).then_some(url);
    }
    if let Some(sockets) = child(node, "Sockets") {
        for socket in elements(sockets).filter(|n| n.has_tag_name("Socket")) {
            let node_id: u32 = required(socket, "nodeId")?;
            spec.sockets.insert(node_id, required(socket, "itemId")?);
        }
    }
    if let Some(overrides) = child(node, "Overrides") {
        read_overrides(overrides, &mut spec)?;
    }
    for set in elements(node) {
        let number = set.tag_name().name().strip_prefix("WeaponSet");
        if let Some(number) = number.and_then(|n| n.parse::<u32>().ok()) {
            spec.weapon_sets.insert(number, id_list(set, "nodes")?);
        }
    }
    Ok(spec)
}

/// Parses `{node,effect},{node,effect}` into pairs.
fn mastery_effects(node: Node<'_, '_>) -> Result<Vec<(u32, u32)>, BuildXmlError> {
    let Some(value) = node.attribute("masteryEffects") else {
        return Ok(Vec::new());
    };
    let fail = || invalid(node, "masteryEffects", value);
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

fn read_overrides(overrides: Node<'_, '_>, spec: &mut TreeSpec) -> Result<(), BuildXmlError> {
    for node in elements(overrides) {
        match node.tag_name().name() {
            "Override" => spec.overrides.push(NodeOverride {
                node_id: required(node, "nodeId")?,
                name: text(node, "dn"),
                icon: text(node, "icon"),
                active_effect_image: text(node, "activeEffectImage"),
                lines: own_text(node)
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned)
                    .collect(),
            }),
            "AttributeOverride" => spec.attribute_overrides.push(AttributeOverride {
                str_nodes: id_list(node, "strNodes")?,
                dex_nodes: id_list(node, "dexNodes")?,
                int_nodes: id_list(node, "intNodes")?,
            }),
            _ => {}
        }
    }
    Ok(())
}
