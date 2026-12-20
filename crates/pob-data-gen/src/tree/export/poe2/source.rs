//! Fields of the GGG export used by the `PoE` 2 tree builder.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, de::Error as _};

use super::super::{graph::Flag, source::Group};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SourceTree {
    pub classes: Vec<Class>,
    pub groups: BTreeMap<u32, Group>,
    pub nodes: BTreeMap<String, Node>,
    pub skill_overrides: BTreeMap<u32, Overrides>,
}

impl SourceTree {
    pub(super) fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.get(id).filter(|node| node.id.is_some())
    }

    pub(super) fn passive(&self, id: u32) -> Option<&Node> {
        self.node(&id.to_string())
            .filter(|node| !node.flags.mastery.enabled())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Class {
    pub name: String,
    #[serde(rename = "base_str")]
    pub base_str: u32,
    #[serde(rename = "base_dex")]
    pub base_dex: u32,
    #[serde(rename = "base_int")]
    pub base_int: u32,
    pub ascendancies: Vec<Ascendancy>,
    #[serde(default, deserialize_with = "override_pairs")]
    pub override_pairs: BTreeMap<u32, u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Ascendancy {
    pub id: String,
    pub name: Option<String>,
    #[serde(deserialize_with = "super::super::coordinate")]
    pub offset_x: f64,
    #[serde(deserialize_with = "super::super::coordinate")]
    pub offset_y: f64,
    #[serde(default, deserialize_with = "override_pairs")]
    pub override_pairs: BTreeMap<u32, u32>,
}

fn override_pairs<'de, D: Deserializer<'de>>(input: D) -> Result<BTreeMap<u32, u32>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Pairs {
        ByNode(BTreeMap<String, u32>),
        Empty([(); 0]),
    }

    match Pairs::deserialize(input)? {
        Pairs::ByNode(pairs) => pairs
            .into_iter()
            .map(|(key, value)| key.parse().map(|id| (id, value)).map_err(D::Error::custom))
            .collect(),
        Pairs::Empty([]) => Ok(BTreeMap::new()),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Node {
    pub id: Option<String>,
    pub name: Option<String>,
    pub group: u32,
    pub orbit: u32,
    pub orbit_index: u32,
    #[serde(default)]
    #[serde(deserialize_with = "super::super::coordinate")]
    pub x: f64,
    #[serde(default)]
    #[serde(deserialize_with = "super::super::coordinate")]
    pub y: f64,
    pub out: Vec<String>,
    pub r#in: Vec<String>,
    pub ascendancy_id: Option<String>,
    #[serde(default)]
    pub class_start_index: Vec<usize>,
    pub unlock_constraint: Option<Constraint>,
    pub icon: Option<String>,
    pub active_effect_image: Option<String>,
    #[serde(default)]
    pub stats: Vec<String>,
    #[serde(default)]
    pub flavour_text: Vec<String>,
    #[serde(default)]
    pub connections: Vec<Edge>,
    pub variant_effects: Option<Vec<VariantEffect>>,
    #[serde(flatten)]
    pub flags: NodeFlags,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct NodeFlags {
    #[serde(rename = "isAscendancyStart")]
    pub ascendancy_start: Flag,
    #[serde(rename = "isMastery")]
    pub mastery: Flag,
    #[serde(rename = "isJewelSocket")]
    pub jewel_socket: Flag,
    #[serde(rename = "isKeystone")]
    pub keystone: Flag,
    #[serde(rename = "isNotable")]
    pub notable: Flag,
    #[serde(rename = "isBlighted")]
    pub blighted: Flag,
    #[serde(rename = "isMultipleChoiceOption")]
    pub multiple_choice_option: Flag,
    #[serde(rename = "isGenericAttribute")]
    pub generic_attribute: Flag,
    #[serde(rename = "isFree")]
    pub free: Flag,
    #[serde(rename = "isMultipleChoiceVariant")]
    pub multiple_choice_variant: Flag,
}

#[derive(Deserialize)]
pub(super) struct Constraint {
    pub nodes: Vec<u32>,
    pub ascendancy: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Edge {
    pub to: String,
    pub orbit: Option<i32>,
    pub orbit_x: Option<f64>,
    pub orbit_y: Option<f64>,
}

#[derive(Deserialize)]
pub(super) struct VariantEffect {
    pub effect: u32,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Overrides {
    One(Override),
    Many(Vec<Override>),
}

impl Overrides {
    pub(super) fn first(&self) -> Option<&Override> {
        match self {
            Self::One(value) => Some(value),
            Self::Many(values) => values.first(),
        }
    }
}

#[derive(Deserialize)]
pub(super) struct Override {
    pub name: String,
    pub icon: Option<String>,
    pub stats: Vec<String>,
}
