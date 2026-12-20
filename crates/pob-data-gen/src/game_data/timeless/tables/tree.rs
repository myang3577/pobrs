//! The passives of the GGG passive tree export (`data.json` of `grindinggear/skilltree-export`)
//! that the conquest rules read (port of `PassiveSkill.cs` and `TreeDataFile.cs`).

use std::collections::HashMap;
use std::fmt;

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};

/// The kind of a passive that the alternate passive tables apply to (`PassiveSkillType.cs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum PassiveKind {
    /// Jewel sockets and passives that no jewel changes.
    None = 0,
    /// A small passive that only grants an attribute.
    SmallAttribute = 1,
    /// Another small passive.
    SmallNormal = 2,
    /// A notable.
    Notable = 3,
    /// A keystone.
    Keystone = 4,
    /// A notable of an ascendancy.
    AscendancyNotable = 5,
}

impl PassiveKind {
    /// The kind of a `PassiveType` value of the game tables.
    pub(super) const fn from_table(value: i32) -> Option<Self> {
        Some(match value {
            0 => Self::None,
            1 => Self::SmallAttribute,
            2 => Self::SmallNormal,
            3 => Self::Notable,
            4 => Self::Keystone,
            5 => Self::AscendancyNotable,
            _ => return None,
        })
    }
}

/// A connection of a cluster jewel socket: the parent socket marks a socket inside a cluster.
#[derive(Debug, Clone, Default, Deserialize)]
struct ExpansionJewel {
    parent: Option<String>,
}

/// One node of `data.json`. Missing flags are false.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "The fields mirror the flags of the GGG passive tree export."
)]
struct RawPassive {
    #[serde(default)]
    skill: u32,
    #[serde(default)]
    stats: Vec<String>,
    out: Option<Vec<String>>,
    #[serde(rename = "in")]
    in_: Option<Vec<String>>,
    class_start_index: Option<u32>,
    orbit: Option<u32>,
    #[serde(default)]
    is_just_icon: bool,
    #[serde(default)]
    is_blighted: bool,
    #[serde(default)]
    is_jewel_socket: bool,
    expansion_jewel: Option<ExpansionJewel>,
    #[serde(default)]
    is_notable: bool,
    #[serde(default)]
    is_keystone: bool,
    #[serde(default)]
    is_mastery: bool,
    #[serde(default)]
    is_proxy: bool,
    #[serde(default)]
    is_ascendancy_start: bool,
    #[serde(default)]
    granted_passive_points: i32,
    #[serde(default)]
    is_multiple_choice: bool,
    #[serde(default)]
    is_multiple_choice_option: bool,
    #[serde(default)]
    ascendancy_name: String,
}

/// A passive of the tree.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "The fields mirror the flags of the GGG passive tree export."
)]
pub(super) struct Passive {
    /// The passive id (`skill`).
    pub(super) id: u32,
    /// Ids of the incoming connections, in the order of the export.
    pub(super) in_edges: Vec<u32>,
    /// Ids of the outgoing connections, in the order of the export.
    pub(super) out_edges: Vec<u32>,
    /// The ascendancy, or empty.
    pub(super) ascendancy: String,
    pub(super) class_start: bool,
    /// A passive of a cluster jewel: it has no orbit in the main tree.
    pub(super) cluster: bool,
    pub(super) just_icon: bool,
    pub(super) blighted: bool,
    pub(super) jewel_socket: bool,
    /// A jewel socket inside a cluster jewel.
    pub(super) cluster_socket: bool,
    pub(super) notable: bool,
    pub(super) keystone: bool,
    pub(super) mastery: bool,
    pub(super) proxy: bool,
    pub(super) ascendancy_start: bool,
    pub(super) granted_passive_points: i32,
    pub(super) multiple_choice: bool,
    pub(super) multiple_choice_option: bool,
    /// A small passive with only one stat that grants an attribute.
    pub(super) attribute: bool,
}

impl Passive {
    pub(super) const fn is_ascendancy(&self) -> bool {
        !self.ascendancy.is_empty()
    }

    /// The passives that Legion jewels change (`IsModifiable`).
    pub(super) const fn is_legion_modifiable(&self) -> bool {
        !(self.cluster
            || self.is_ascendancy()
            || self.proxy
            || self.mastery
            || self.keystone
            || self.jewel_socket
            || self.blighted)
    }

    /// The passives that Abyss jewels change (`IsAbyssTransformable`).
    pub(super) const fn is_abyss_transformable(&self) -> bool {
        !(self.cluster
            || self.is_ascendancy()
            || self.proxy
            || self.mastery
            || self.jewel_socket
            || self.blighted
            || self.class_start
            || self.just_icon)
    }

    /// The kind that selects the alternate passives (`GetPassiveSkillTypeSlow`).
    pub(super) const fn kind(&self) -> PassiveKind {
        if self.is_ascendancy() && self.notable {
            PassiveKind::AscendancyNotable
        } else if self.jewel_socket {
            PassiveKind::None
        } else if self.keystone {
            PassiveKind::Keystone
        } else if self.notable {
            PassiveKind::Notable
        } else if self.attribute {
            PassiveKind::SmallAttribute
        } else {
            PassiveKind::SmallNormal
        }
    }
}

/// True for the one stat `+<n> to Strength`, `Dexterity`, or `Intelligence`.
fn grants_attribute(stats: &[String]) -> bool {
    let [stat] = stats else {
        return false;
    };
    let Some((amount, attribute)) = stat
        .strip_prefix('+')
        .and_then(|rest| rest.split_once(" to "))
    else {
        return false;
    };
    !amount.is_empty()
        && amount.bytes().all(|b| b.is_ascii_digit())
        && matches!(attribute, "Strength" | "Dexterity" | "Intelligence")
}

/// Connection ids. The client skips a connection that is not a number.
fn edge_ids(edges: Option<Vec<String>>) -> Vec<u32> {
    edges
        .unwrap_or_default()
        .iter()
        .filter_map(|edge| edge.parse().ok())
        .collect()
}

impl From<RawPassive> for Passive {
    fn from(raw: RawPassive) -> Self {
        Self {
            id: raw.skill,
            attribute: grants_attribute(&raw.stats),
            in_edges: edge_ids(raw.in_),
            out_edges: edge_ids(raw.out),
            ascendancy: raw.ascendancy_name,
            class_start: raw.class_start_index.is_some(),
            cluster: raw.orbit.is_none(),
            just_icon: raw.is_just_icon,
            blighted: raw.is_blighted,
            jewel_socket: raw.is_jewel_socket,
            cluster_socket: raw
                .expansion_jewel
                .is_some_and(|jewel| jewel.parent.is_some()),
            notable: raw.is_notable,
            keystone: raw.is_keystone,
            mastery: raw.is_mastery,
            proxy: raw.is_proxy,
            ascendancy_start: raw.is_ascendancy_start,
            granted_passive_points: raw.granted_passive_points,
            multiple_choice: raw.is_multiple_choice,
            multiple_choice_option: raw.is_multiple_choice_option,
        }
    }
}

/// The nodes of `data.json` in file order. The order decides which ascendancy start the Zorath
/// walk takes, so a map type that sorts the keys does not do.
struct NodesInOrder(Vec<RawPassive>);

impl<'de> Deserialize<'de> for NodesInOrder {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct NodesVisitor;
        impl<'de> Visitor<'de> for NodesVisitor {
            type Value = NodesInOrder;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a map of passive nodes")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut nodes = Vec::new();
                while let Some((_, node)) = map.next_entry::<String, RawPassive>()? {
                    nodes.push(node);
                }
                Ok(NodesInOrder(nodes))
            }
        }
        deserializer.deserialize_map(NodesVisitor)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTree {
    nodes: NodesInOrder,
    #[serde(default)]
    jewel_slots: Vec<u32>,
}

/// The passives of a tree and its jewel sockets (`DataManager.Initialize`).
pub(super) struct PassiveTree {
    /// The passives in file order, without the root node (id 0).
    passives: Vec<Passive>,
    /// Position of the first passive of each id.
    by_id: HashMap<u32, usize>,
    /// The jewel sockets of the main tree, in `jewelSlots` order.
    base_sockets: Vec<u32>,
}

impl PassiveTree {
    /// Parses `data.json`.
    pub(super) fn parse(json: &[u8]) -> Result<Self, String> {
        let raw: RawTree = serde_json::from_slice(json)
            .map_err(|err| format!("invalid passive tree export: {err}"))?;
        let passives: Vec<Passive> = raw
            .nodes
            .0
            .into_iter()
            .filter(|node| node.skill != 0)
            .map(Passive::from)
            .collect();
        let mut by_id = HashMap::with_capacity(passives.len());
        for (position, passive) in passives.iter().enumerate() {
            by_id.entry(passive.id).or_insert(position);
        }
        let mut tree = Self {
            passives,
            by_id,
            base_sockets: Vec::new(),
        };
        tree.base_sockets = raw
            .jewel_slots
            .into_iter()
            .filter(|id| {
                tree.get(*id).is_some_and(|passive| {
                    passive.jewel_socket && !passive.cluster_socket && !passive.is_ascendancy()
                })
            })
            .collect();
        if tree.passives.is_empty() {
            return Err("the passive tree export has no passives".to_owned());
        }
        Ok(tree)
    }

    /// The passives in file order.
    pub(super) fn passives(&self) -> &[Passive] {
        &self.passives
    }

    /// The passive of an id.
    pub(super) fn get(&self, id: u32) -> Option<&Passive> {
        self.by_id
            .get(&id)
            .map(|position| &self.passives[*position])
    }

    /// The jewel sockets of the main tree, in `jewelSlots` order.
    pub(super) fn base_sockets(&self) -> &[u32] {
        &self.base_sockets
    }
}

#[cfg(test)]
mod tests {
    use super::{PassiveKind, PassiveTree, grants_attribute};

    #[test]
    fn only_one_attribute_stat_is_a_small_attribute() {
        let stats = |lines: &[&str]| {
            lines
                .iter()
                .map(|line| (*line).to_owned())
                .collect::<Vec<_>>()
        };
        assert!(grants_attribute(&stats(&["+10 to Strength"])));
        assert!(!grants_attribute(&stats(&[
            "+10 to Strength and Dexterity"
        ])));
        assert!(!grants_attribute(&stats(&[
            "+10 to Strength",
            "+5 to Dexterity"
        ])));
        assert!(!grants_attribute(&stats(&["10 to Intelligence"])));
    }

    #[test]
    fn parses_nodes_in_file_order() -> Result<(), String> {
        let json = br#"{"nodes":{
            "root":{"out":["9"],"in":[]},
            "9":{"skill":9,"name":"B","stats":["+10 to Dexterity"],"orbit":0,"in":["3"],"out":[]},
            "3":{"skill":3,"name":"A","isNotable":true,"orbit":1,"in":[],"out":["9"]},
            "4":{"skill":4,"name":"S","isJewelSocket":true,"orbit":1,"expansionJewel":{"parent":"3"}}
        },"jewelSlots":[4,3]}"#;
        let tree = PassiveTree::parse(json)?;
        let ids: Vec<u32> = tree.passives().iter().map(|passive| passive.id).collect();
        assert_eq!(ids, [9, 3, 4]);
        assert_eq!(
            tree.get(9).map(super::Passive::kind),
            Some(PassiveKind::SmallAttribute)
        );
        assert_eq!(
            tree.get(3).map(super::Passive::kind),
            Some(PassiveKind::Notable)
        );
        assert!(
            tree.base_sockets().is_empty(),
            "a cluster socket is no base socket"
        );
        Ok(())
    }
}
