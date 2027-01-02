//! Upstream `src/TreeData/<version>/tree.json` schema and conversion to `pobrs` tree types for
//! data parity comparison.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::tree::{
    AscendancyBackground, AscendancyFlavour, AttributeOption, NodeKind, NodeOverlay, NodeVariant,
    SwitchOption, TreeAscendancy, TreeClass, TreeGroup, TreeImageNode, TreeNode,
    VariantRequirement,
};

#[derive(Deserialize)]
pub(super) struct UpstreamTree {
    pub(super) classes: Vec<UpstreamClass>,
    pub(super) groups: UpstreamGroups,
    pub(super) nodes: BTreeMap<String, UpstreamNode>,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum UpstreamGroups {
    List(Vec<Option<UpstreamGroup>>),
    Map(BTreeMap<String, UpstreamGroup>),
}

impl UpstreamGroups {
    pub(super) fn entries(&self) -> Vec<(u32, &UpstreamGroup)> {
        match self {
            Self::List(list) => list
                .iter()
                .enumerate()
                .filter_map(|(idx, group)| {
                    let id = u32::try_from(idx + 1).ok()?;
                    Some((id, group.as_ref()?))
                })
                .collect(),
            Self::Map(map) => map
                .iter()
                .filter_map(|(k, g)| Some((k.parse::<u32>().ok()?, g)))
                .collect(),
        }
    }
}

#[derive(Deserialize)]
pub(super) struct UpstreamGroup {
    pub(super) x: f64,
    pub(super) y: f64,
    #[serde(default)]
    pub(super) orbits: Vec<u32>,
    #[serde(default)]
    pub(super) nodes: Vec<u32>,
}

#[derive(Deserialize)]
pub(super) struct UpstreamClass {
    pub(super) name: String,
    #[serde(rename = "integerId")]
    integer_id: u32,
    base_str: u32,
    base_dex: u32,
    base_int: u32,
    #[serde(default)]
    ascendancies: Vec<UpstreamAscendancy>,
    background: Option<UpstreamBackground>,
}

#[derive(Deserialize)]
struct UpstreamAscendancy {
    id: String,
    name: String,
    #[serde(rename = "internalId")]
    internal_id: Option<String>,
    replace: Option<String>,
    background: Option<UpstreamBackground>,
    #[serde(rename = "flavourText")]
    flavour_text: Option<String>,
    #[serde(rename = "flavourTextColour")]
    flavour_color: Option<[u8; 3]>,
    #[serde(rename = "flavourTextRect")]
    flavour_rect: Option<UpstreamFlavourRect>,
}

#[derive(Deserialize)]
struct UpstreamFlavourRect {
    x: i32,
    y: i32,
    width: u32,
}

#[derive(Deserialize)]
struct UpstreamBackground {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    image: String,
}

#[derive(Deserialize)]
struct UpstreamConnection {
    id: u32,
    #[serde(default)]
    orbit: i32,
}

#[derive(Deserialize)]
pub(super) struct UpstreamUnlockConstraint {
    ascendancy: Option<String>,
    #[serde(default)]
    pub(super) nodes: Vec<u32>,
}

#[derive(Deserialize)]
struct UpstreamVariantRequirement {
    #[serde(rename = "nodeId")]
    node_id: u32,
    #[serde(rename = "effectId")]
    effect_id: Option<u32>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum UpstreamOptions {
    List(Vec<UpstreamOptionEntry>),
    Map(BTreeMap<String, UpstreamSwitchEntry>),
}

#[derive(Deserialize)]
struct UpstreamOptionEntry {
    #[serde(rename = "effectId")]
    effect_id: Option<u32>,
    name: String,
    #[serde(default)]
    stats: Vec<String>,
    icon: Option<String>,
    #[serde(default, rename = "unlockedBy")]
    unlocked_by: Vec<u32>,
}

#[derive(Deserialize)]
struct UpstreamSwitchEntry {
    name: Option<String>,
    #[serde(default)]
    stats: Vec<String>,
    #[serde(rename = "nodeOverlay")]
    node_overlay: Option<NodeOverlay>,
}

#[derive(Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "mirrors upstream tree.json node flags directly"
)]
pub(super) struct UpstreamNode {
    pub(super) skill: u32,
    name: String,
    #[serde(rename = "stringId")]
    string_id: Option<String>,
    #[serde(rename = "ascendancyName")]
    ascendancy_name: Option<String>,
    pub(super) group: u32,
    pub(super) orbit: u32,
    #[serde(rename = "orbitIndex")]
    pub(super) orbit_index: u32,
    #[serde(default)]
    connections: Vec<UpstreamConnection>,
    #[serde(default)]
    stats: Vec<String>,
    #[serde(default)]
    recipe: Vec<String>,
    icon: Option<String>,
    #[serde(rename = "activeEffectImage")]
    pub(super) active_effect_image: Option<String>,
    #[serde(rename = "nodeOverlay")]
    node_overlay: Option<NodeOverlay>,
    #[serde(rename = "connectionArt")]
    connection_art: Option<String>,
    #[serde(rename = "flavourText")]
    flavour_text: Option<String>,
    #[serde(rename = "unlockConstraint")]
    pub(super) unlock_constraint: Option<UpstreamUnlockConstraint>,
    #[serde(rename = "variantRequirement")]
    variant_requirement: Option<UpstreamVariantRequirement>,
    #[serde(default, rename = "classesStart")]
    pub(super) classes_start: Vec<String>,
    options: Option<UpstreamOptions>,
    #[serde(default, rename = "isKeystone")]
    is_keystone: bool,
    #[serde(default, rename = "isNotable")]
    is_notable: bool,
    #[serde(default, rename = "isJewelSocket")]
    is_jewel_socket: bool,
    #[serde(default, rename = "isAscendancyStart")]
    is_ascendancy_start: bool,
    #[serde(default, rename = "isOnlyImage")]
    pub(super) is_only_image: bool,
    #[serde(default, rename = "isAttribute")]
    is_attribute: bool,
    #[serde(default, rename = "isMultipleChoice")]
    is_multiple_choice: bool,
    #[serde(default, rename = "isMultipleChoiceOption")]
    is_multiple_choice_option: bool,
    #[serde(default, rename = "isMultipleChoiceVariant")]
    is_multiple_choice_variant: bool,
    #[serde(default, rename = "containJewelSocket")]
    contain_jewel_socket: bool,
    #[serde(default, rename = "isFreeAllocate")]
    is_free_allocate: bool,
    #[serde(default, rename = "isQuestReward")]
    is_quest_reward: bool,
    #[serde(default, rename = "isQuestFlagNode")]
    is_quest_flag_node: bool,
    #[serde(default, rename = "applyToArmour")]
    apply_to_armour: bool,
    #[serde(default, rename = "isOnlyWeaponSet")]
    is_only_weapon_set: bool,
    #[serde(default, rename = "isHideConnection")]
    is_hide_connection: bool,
}

pub(super) fn attribute_options(tree: &UpstreamTree) -> Vec<AttributeOption> {
    let Some(attr_node) = tree.nodes.values().find(|node| node.is_attribute) else {
        return Vec::new();
    };
    let Some(UpstreamOptions::List(list)) = &attr_node.options else {
        return Vec::new();
    };
    list.iter()
        .map(|entry| AttributeOption {
            name: entry.name.clone(),
            stats: entry.stats.clone(),
            unlocked_by: entry.unlocked_by.clone(),
            icon: entry.icon.clone().filter(|text| !text.is_empty()),
        })
        .collect()
}

pub(super) fn convert_class(class: &UpstreamClass, start_node: Option<u32>) -> TreeClass {
    let to_bg = |bg: &UpstreamBackground| AscendancyBackground {
        x: bg.x,
        y: bg.y,
        width: bg.width,
        height: bg.height,
        image: bg.image.clone(),
    };
    TreeClass {
        id: class.integer_id,
        name: class.name.clone(),
        base_str: class.base_str,
        base_dex: class.base_dex,
        base_int: class.base_int,
        start_node,
        ascendancies: class
            .ascendancies
            .iter()
            .map(|asc| TreeAscendancy {
                id: asc.id.clone(),
                name: asc.name.clone(),
                internal_id: asc.internal_id.clone(),
                node_ascendancy: asc.replace.clone(),
                background: asc.background.as_ref().map(to_bg),
                flavour: convert_flavour(asc),
            })
            .collect(),
        background: class.background.as_ref().map(to_bg),
    }
}

fn convert_flavour(asc: &UpstreamAscendancy) -> Option<AscendancyFlavour> {
    let rect = asc.flavour_rect.as_ref()?;
    Some(AscendancyFlavour {
        text: asc.flavour_text.clone()?,
        color: asc.flavour_color?,
        x: rect.x,
        y: rect.y,
        width: rect.width,
    })
}

pub(super) fn convert_group(
    id: u32,
    group: &UpstreamGroup,
    graph_ids: &BTreeSet<u32>,
) -> TreeGroup {
    let mut orbits = group.orbits.clone();
    orbits.sort_unstable();
    orbits.dedup();
    TreeGroup {
        id,
        x: group.x,
        y: group.y,
        orbits,
        nodes: group
            .nodes
            .iter()
            .copied()
            .filter(|nid| graph_ids.contains(nid))
            .collect(),
        background: None,
    }
}

pub(super) fn convert_image(node: &UpstreamNode) -> Option<TreeImageNode> {
    let image = node.active_effect_image.as_ref()?;
    Some(TreeImageNode {
        id: node.skill,
        group_id: node.group,
        orbit: node.orbit,
        orbit_index: node.orbit_index,
        image: image.clone(),
        unlock_nodes: node
            .unlock_constraint
            .as_ref()
            .map_or_else(Vec::new, |c| c.nodes.clone()),
    })
}

fn node_kind(node: &UpstreamNode) -> NodeKind {
    if !node.classes_start.is_empty() {
        NodeKind::ClassStart
    } else if node.is_ascendancy_start {
        NodeKind::AscendancyStart
    } else if node.is_jewel_socket && node.ascendancy_name.is_none() {
        NodeKind::JewelSocket
    } else if node.is_keystone {
        NodeKind::Keystone
    } else if node.is_notable {
        NodeKind::Notable
    } else {
        NodeKind::Normal
    }
}

fn node_edges(node: &UpstreamNode, graph_ids: &BTreeSet<u32>) -> (Vec<u32>, BTreeMap<u32, i32>) {
    let mut out_edges: Vec<u32> = node
        .connections
        .iter()
        .map(|conn| conn.id)
        .filter(|&to| to != node.skill && graph_ids.contains(&to))
        .collect();
    out_edges.sort_unstable();
    out_edges.dedup();
    let orbits = node
        .connections
        .iter()
        .filter(|conn| conn.orbit != 0 && conn.id != node.skill && graph_ids.contains(&conn.id))
        .map(|conn| (conn.id, conn.orbit))
        .collect();
    (out_edges, orbits)
}

fn node_choices(node: &UpstreamNode) -> (Vec<NodeVariant>, BTreeMap<String, SwitchOption>) {
    let mut variants = Vec::new();
    let mut options = BTreeMap::new();
    match &node.options {
        Some(UpstreamOptions::List(list)) if node.is_multiple_choice_variant => {
            variants.extend(list.iter().map(|entry| NodeVariant {
                effect_id: entry.effect_id.unwrap_or(0),
                name: entry.name.clone(),
                stats: entry.stats.clone(),
                icon: entry.icon.clone().filter(|text| !text.is_empty()),
                reminder_text: Vec::new(),
            }));
        }
        Some(UpstreamOptions::Map(map)) => {
            for (key, entry) in map {
                if let Some(name) = &entry.name {
                    options.insert(
                        key.clone(),
                        SwitchOption {
                            name: name.clone(),
                            stats: entry.stats.clone(),
                        },
                    );
                }
            }
        }
        _ => {}
    }
    (variants, options)
}

/// The frames of a jewel socket for the ascendancies that replace its ascendancy. pobrs swaps
/// the ascendancy name in the frame names of the other replaced nodes, so it compares only these.
fn replacement_overlays(node: &UpstreamNode) -> BTreeMap<String, NodeOverlay> {
    let Some(UpstreamOptions::Map(map)) =
        node.options.as_ref().filter(|_| node.contain_jewel_socket)
    else {
        return BTreeMap::new();
    };
    map.iter()
        .filter_map(|(key, entry)| Some((key.clone(), entry.node_overlay.clone()?)))
        .collect()
}

pub(super) fn convert_node(node: &UpstreamNode, graph_ids: &BTreeSet<u32>) -> TreeNode {
    let (out_edges, connection_orbits) = node_edges(node, graph_ids);
    let (variants, options) = node_choices(node);
    let flavor_text = node
        .flavour_text
        .as_deref()
        .filter(|text| !text.is_empty())
        .map_or_else(Vec::new, |text| {
            text.split("\\n").map(str::to_owned).collect()
        });
    TreeNode {
        id: node.skill,
        name: node.name.clone(),
        kind: node_kind(node),
        ascendancy_name: node.ascendancy_name.clone(),
        class_start_index: None,
        group_id: Some(node.group),
        orbit: Some(node.orbit),
        orbit_index: Some(node.orbit_index),
        out_edges,
        in_edges: Vec::new(),
        connection_orbits,
        stats: node.stats.clone(),
        grant_passive_points: 0,
        mastery_effect_ids: Vec::new(),
        multiple_choice: node.is_multiple_choice,
        multiple_choice_option: node.is_multiple_choice_option,
        contain_jewel_socket: node.contain_jewel_socket,
        options,
        variants,
        variant_requirement: node
            .variant_requirement
            .as_ref()
            .map(|req| VariantRequirement {
                node_id: req.node_id,
                effect_id: req.effect_id,
            }),
        recipe: node.recipe.clone(),
        icon: node.icon.clone().filter(|text| !text.is_empty()),
        inactive_icon: None,
        active_icon: None,
        active_effect_image: node
            .active_effect_image
            .clone()
            .filter(|text| !text.is_empty()),
        node_overlay: node.node_overlay.clone(),
        replacement_overlays: replacement_overlays(node),
        connection_art: node.connection_art.clone(),
        reminder_text: Vec::new(),
        flavor_text,
        unlock_nodes: node
            .unlock_constraint
            .as_ref()
            .map_or_else(Vec::new, |c| c.nodes.clone()),
        unlock_ascendancy: node
            .unlock_constraint
            .as_ref()
            .and_then(|c| c.ascendancy.clone()),
        string_id: node.string_id.clone().filter(|text| !text.is_empty()),
        free_allocate: node.is_free_allocate,
        quest_reward: node.is_quest_reward,
        quest_flag: node.is_quest_flag_node,
        apply_to_armour: node.apply_to_armour,
        only_weapon_set: node.is_only_weapon_set,
        hide_connection: node.is_hide_connection,
    }
}
