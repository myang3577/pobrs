//! Converts GGG's tagged `PoE 1` `atlastree-export` JSON into [`AtlasTreeData`].

mod source;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use pob_core::Game;
use pob_core::item::escape_ggg_string;

use super::super::atlas::{
    AtlasConnection, AtlasGatewayPair, AtlasTreeData, AtlasVariant, GroupBackgroundOffset,
};
use super::super::{
    GroupBackground, NodeKind, NodeVariant, Orbits, PassiveTreeData, RawPassiveTreeData, TreeGroup,
    TreeNode,
};
use super::graph::{self, Graph, nonempty, parse_id, parse_ids, set_placement};
use super::read_json;
use source::{SourceAtlasGroup, SourceAtlasNode, SourceAtlasTree, SourceConnection};

pub(super) fn build(
    version: &str,
    variant: AtlasVariant,
    tag: &str,
    input: &Path,
) -> Result<AtlasTreeData, String> {
    let source: SourceAtlasTree = read_json(input)?;
    convert(version, variant, tag, source)
}

fn convert(
    version: &str,
    variant: AtlasVariant,
    tag: &str,
    source: SourceAtlasTree,
) -> Result<AtlasTreeData, String> {
    validate_variant(version, variant, source.ruthless.enabled())?;
    let orbits = Orbits::of(Game::Poe1, version);
    if source.constants.orbit_radii != orbits.radii()
        || source.constants.skills_per_orbit != orbits.slots()
    {
        return Err(format!(
            "atlas tree {version} uses a different orbit layout"
        ));
    }

    let start_node = extract_start_node(&source)?;
    let (nodes, members, wormholes, connections) =
        convert_nodes(&source.groups, source.nodes, start_node)?;
    let (groups, group_background_offsets) = convert_groups(source.groups, &members)?;
    let tree: PassiveTreeData = RawPassiveTreeData {
        game: Game::Poe1,
        tree_version: version.to_owned(),
        upstream_commit: tag.to_owned(),
        classes: Vec::new(),
        alternate_ascendancies: Vec::new(),
        groups,
        nodes,
        image_nodes: Vec::new(),
        attribute_options: Vec::new(),
        mastery_effects: BTreeMap::new(),
    }
    .try_into()?;

    let gateways = extract_gateways(&tree, &wormholes)?;
    validate_converted_connections(&tree, &connections)?;

    let raw = serde_json::json!({
        "variant": variant,
        "tree": tree,
        "start_node": start_node,
        "points": source.points.total_points,
        "gateways": gateways,
        "connections": connections,
        "group_background_offsets": group_background_offsets,
    });
    serde_json::from_value(raw).map_err(|err| err.to_string())
}

fn validate_variant(version: &str, variant: AtlasVariant, is_ruthless: bool) -> Result<(), String> {
    let expect_ruthless = variant == AtlasVariant::Ruthless;
    if is_ruthless != expect_ruthless {
        return Err(format!(
            "atlas tree {version} ({variant}) input ruthless flag is {is_ruthless}"
        ));
    }
    Ok(())
}

fn extract_start_node(source: &SourceAtlasTree) -> Result<u32, String> {
    let root = source
        .nodes
        .get("root")
        .ok_or_else(|| "atlas tree has no synthetic root node".to_owned())?;
    let [start] = root.out.as_slice() else {
        return Err(format!(
            "atlas root must point to exactly one start node, got {:?}",
            root.out
        ));
    };
    parse_id(start)
}

type ConvertedNodes = (
    Vec<TreeNode>,
    BTreeSet<u32>,
    BTreeSet<u32>,
    Vec<AtlasConnection>,
);

fn convert_nodes(
    groups: &BTreeMap<u32, SourceAtlasGroup>,
    source_nodes: BTreeMap<String, SourceAtlasNode>,
    start_node: u32,
) -> Result<ConvertedNodes, String> {
    let mut graph = Graph::default();
    let mut members = BTreeSet::new();
    let mut wormholes = BTreeSet::new();
    let mut seen_effects = BTreeSet::new();
    let mut connections = Vec::new();

    for (raw_id, node) in source_nodes {
        if raw_id == "root" {
            continue;
        }
        let id = parse_id(&raw_id)?;
        if node.is_wormhole.enabled() {
            wormholes.insert(id);
        }
        for conn in &node.connections {
            connections.push(convert_connection(id, conn)?);
        }
        let proxy = node.is_proxy.enabled()
            || node
                .group
                .and_then(|gid| groups.get(&gid))
                .is_some_and(|group| group.is_proxy.enabled());
        let converted = convert_node(id, node, id == start_node, &mut seen_effects)?;
        graph.insert(converted, proxy);
        members.insert(id);
    }

    connections.sort_by_key(|conn| (conn.from, conn.to));
    Ok((graph.finish(), members, wormholes, connections))
}

fn convert_node(
    id: u32,
    source: SourceAtlasNode,
    is_start: bool,
    seen_effects: &mut BTreeSet<u32>,
) -> Result<TreeNode, String> {
    let kind = node_kind(&source, is_start);
    let mut node = graph::node(id, escape_ggg_string(&source.name), kind);
    set_placement(
        &mut node,
        source.group,
        source.orbit,
        source.orbit_index,
        &source.out,
        &source.r#in,
    )?;
    let raw_stats = source
        .stats
        .as_ref()
        .ok_or_else(|| format!("atlas node {id} has no stats field"))?;
    node.stats = raw_stats.iter().map(|line| clean_text(line)).collect();
    node.variants = convert_variants(id, &source, seen_effects)?;
    node.icon = nonempty(source.icon);
    node.reminder_text = clean_lines(&source.reminder_text);
    node.flavor_text = clean_lines(&source.flavour_text);
    Ok(node)
}

fn node_kind(node: &SourceAtlasNode, is_start: bool) -> NodeKind {
    if is_start {
        NodeKind::ClassStart
    } else if node.is_mastery.enabled() {
        NodeKind::Mastery
    } else if node.is_keystone.enabled() {
        NodeKind::Keystone
    } else if node.is_notable.enabled() {
        NodeKind::Notable
    } else {
        NodeKind::Normal
    }
}

fn convert_variants(
    node_id: u32,
    source: &SourceAtlasNode,
    seen_effects: &mut BTreeSet<u32>,
) -> Result<Vec<NodeVariant>, String> {
    let is_choice = source.is_multiple_choice_variant.enabled();
    if !is_choice && source.variant_effects.is_empty() {
        return Ok(Vec::new());
    }
    if is_choice && source.variant_effects.is_empty() {
        return Err(format!(
            "atlas choice node {node_id} has no variantEffects entries"
        ));
    }
    if !is_choice {
        return Err(format!(
            "atlas node {node_id} has variantEffects without isMultipleChoiceVariant"
        ));
    }
    let mut variants = Vec::with_capacity(source.variant_effects.len());
    for effect in &source.variant_effects {
        if !seen_effects.insert(effect.effect) {
            return Err(format!(
                "duplicate atlas choice effect id {} on node {node_id}",
                effect.effect
            ));
        }
        variants.push(NodeVariant {
            effect_id: effect.effect,
            name: String::new(),
            stats: effect.stats.iter().map(|line| clean_text(line)).collect(),
            icon: None,
            reminder_text: clean_lines(&effect.reminder_text),
        });
    }
    Ok(variants)
}

fn convert_connection(from: u32, conn: &SourceConnection) -> Result<AtlasConnection, String> {
    let to = parse_id(&conn.to)?;
    let center = match (conn.orbit, conn.orbit_x, conn.orbit_y) {
        (0, None, None) => None,
        (0, _, _) => {
            return Err(format!(
                "atlas straight connection {from} -> {to} has unexpected orbitX/orbitY"
            ));
        }
        (_, Some(x), Some(y)) => Some([x, y]),
        (orbit, _, _) => {
            return Err(format!(
                "atlas arc connection {from} -> {to} (orbit {orbit}) is missing orbitX/orbitY"
            ));
        }
    };
    Ok(AtlasConnection {
        from,
        to,
        orbit: conn.orbit,
        center,
    })
}

fn validate_converted_connections(
    tree: &PassiveTreeData,
    connections: &[AtlasConnection],
) -> Result<(), String> {
    for conn in connections {
        let linked = tree.neighbors(conn.from).contains(&conn.to);
        if !linked {
            return Err(format!(
                "atlas connection {} -> {} has no matching graph edge",
                conn.from, conn.to
            ));
        }
    }
    Ok(())
}

fn extract_gateways(
    tree: &PassiveTreeData,
    wormholes: &BTreeSet<u32>,
) -> Result<Vec<AtlasGatewayPair>, String> {
    let mut pairs = BTreeSet::new();
    for &id in wormholes {
        let partners: Vec<u32> = tree
            .neighbors(id)
            .into_iter()
            .filter(|neighbor| wormholes.contains(neighbor))
            .collect();
        let [partner] = partners.as_slice() else {
            return Err(format!(
                "atlas gateway node {id} must connect to exactly one partner gateway, found {partners:?}"
            ));
        };
        pairs.insert(AtlasGatewayPair {
            from: id.min(*partner),
            to: id.max(*partner),
        });
    }
    Ok(pairs.into_iter().collect())
}

type ConvertedGroups = (Vec<TreeGroup>, BTreeMap<u32, GroupBackgroundOffset>);

fn convert_groups(
    source_groups: BTreeMap<u32, SourceAtlasGroup>,
    members: &BTreeSet<u32>,
) -> Result<ConvertedGroups, String> {
    let mut groups = Vec::with_capacity(source_groups.len());
    let mut offsets = BTreeMap::new();
    for (id, mut group) in source_groups {
        group.orbits.sort_unstable();
        group.orbits.dedup();
        let mut nodes = parse_ids(&group.nodes)?;
        nodes.retain(|node| members.contains(node));
        let background = group
            .background
            .filter(|bg| !bg.image.is_empty())
            .map(|bg| {
                let offset_x = bg.offset_x.unwrap_or(0.0);
                let offset_y = bg.offset_y.unwrap_or(0.0);
                if offset_x != 0.0 || offset_y != 0.0 {
                    offsets.insert(
                        id,
                        GroupBackgroundOffset {
                            x: offset_x,
                            y: offset_y,
                        },
                    );
                }
                GroupBackground {
                    image: bg.image,
                    is_half_image: bg.is_half_image.enabled(),
                }
            });
        groups.push(TreeGroup {
            id,
            x: group.x,
            y: group.y,
            orbits: group.orbits,
            nodes,
            background,
        });
    }
    Ok((groups, offsets))
}

fn clean_text(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n");
    let trimmed = normalized.strip_suffix('\n').unwrap_or(&normalized);
    escape_ggg_string(trimmed)
}

fn clean_lines(lines: &[String]) -> Vec<String> {
    let cleaned: Vec<String> = lines.iter().map(|line| clean_text(line)).collect();
    if cleaned.iter().any(|line| !line.is_empty()) {
        cleaned
    } else {
        Vec::new()
    }
}
