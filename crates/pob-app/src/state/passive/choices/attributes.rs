//! Attribute choices of `PoE` 2 `+N to any Attribute` passive nodes.

use pob_core::build_xml::{AttributeOverride, OtherAttribute, TreeSpec, Unmodelled};
use pob_data_gen::tree::{PassiveTreeData, TreeNode};
use serde::{Deserialize, Serialize};

use crate::evaluate::active_spec;
use crate::state::edit::{active_spec_mut, not_found};
use crate::{AppError, AppState};

/// Text of the stat line of a `PoE` 2 node whose attribute the user chooses.
const ANY_ATTRIBUTE: &str = "to any Attribute";

/// Attribute option that a `PoE` 2 `+N to any Attribute` node gives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassiveAttribute {
    /// Strength. New nodes give it until the user chooses another attribute, as in upstream.
    #[default]
    Strength,
    /// Dexterity.
    Dexterity,
    /// Intelligence.
    Intelligence,
    /// Increased damage, which Traveller's Wisdom unlocks.
    Damage,
    /// Increased defences, which Traveller's Wisdom unlocks.
    Defences,
    /// Increased cost efficiency, which Traveller's Wisdom unlocks.
    CostEfficiency,
}

impl PassiveAttribute {
    /// Every option, in upstream order.
    pub const ALL: [Self; 6] = [
        Self::Strength,
        Self::Dexterity,
        Self::Intelligence,
        Self::Damage,
        Self::Defences,
        Self::CostEfficiency,
    ];

    /// Display name, which is also the name of a node that gives the option (`dn`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Strength => "Strength",
            Self::Dexterity => "Dexterity",
            Self::Intelligence => "Intelligence",
            Self::Damage => "Damage",
            Self::Defences => "Defences",
            Self::CostEfficiency => "Cost Efficiency",
        }
    }

    /// The option with the display name `name`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|option| option.name() == name)
    }

    /// The attribute that the override lists of `spec` choose for `node_id`.
    #[must_use]
    pub fn chosen(spec: &TreeSpec, node_id: u32) -> Option<Self> {
        spec.attribute_overrides.iter().find_map(|entry| {
            let listed = Self::ALL.into_iter().find(|attribute| {
                attribute
                    .ids(entry)
                    .is_some_and(|ids| ids.contains(&node_id))
            });
            listed.or_else(|| {
                let other = entry.others.iter().find(|other| other.node_id == node_id)?;
                Self::from_name(&other.name)
            })
        })
    }

    /// Whether a spec with the `allocated` nodes can choose the option on a node of `tree`.
    #[must_use]
    pub fn is_unlocked(self, tree: &PassiveTreeData, allocated: &[u32]) -> bool {
        tree.attribute_option(self.name())
            .is_some_and(|option| option.is_unlocked(allocated))
    }

    /// The node list of the option, or `None` for an option that upstream saves as `<other>`.
    const fn ids(self, entry: &AttributeOverride) -> Option<&Vec<u32>> {
        match self {
            Self::Strength => Some(&entry.str_nodes),
            Self::Dexterity => Some(&entry.dex_nodes),
            Self::Intelligence => Some(&entry.int_nodes),
            Self::Damage | Self::Defences | Self::CostEfficiency => None,
        }
    }

    const fn ids_mut(self, entry: &mut AttributeOverride) -> Option<&mut Vec<u32>> {
        match self {
            Self::Strength => Some(&mut entry.str_nodes),
            Self::Dexterity => Some(&mut entry.dex_nodes),
            Self::Intelligence => Some(&mut entry.int_nodes),
            Self::Damage | Self::Defences | Self::CostEfficiency => None,
        }
    }
}

/// Whether the user chooses the attribute of `node`.
#[must_use]
pub fn is_attribute_node(node: &TreeNode) -> bool {
    node.stats.iter().any(|line| line.contains(ANY_ATTRIBUTE))
}

/// Removes the attribute choices of `ids`, and the override lists that this makes empty.
pub(in crate::state::passive) fn clear_attributes(spec: &mut TreeSpec, ids: &[u32]) {
    for entry in &mut spec.attribute_overrides {
        for nodes in [
            &mut entry.str_nodes,
            &mut entry.dex_nodes,
            &mut entry.int_nodes,
        ] {
            nodes.retain(|id| !ids.contains(id));
        }
        entry.others.retain(|other| !ids.contains(&other.node_id));
    }
    spec.attribute_overrides
        .retain(|entry| *entry != AttributeOverride::default());
}

/// Makes the attribute nodes among `ids` give `attribute`. As in upstream, a node gets no
/// attribute when the spec cannot choose it (`PassiveSpec:SwitchAttributeNode`).
pub(in crate::state::passive) fn choose_attribute(
    spec: &mut TreeSpec,
    tree: Option<&PassiveTreeData>,
    ids: &[u32],
    attribute: PassiveAttribute,
) {
    let Some(tree) = tree else {
        return;
    };
    if !attribute.is_unlocked(tree, &spec.nodes) {
        return;
    }
    let chosen: Vec<u32> = ids
        .iter()
        .copied()
        .filter(|&id| tree.node(id).is_some_and(is_attribute_node))
        .collect();
    assign_attribute(spec, &chosen, attribute);
}

/// Removes the attribute choices that the allocated nodes no longer unlock, as upstream does when
/// it rebuilds the paths (`PassiveSpec:BuildAllDependsAndPaths`).
pub(in crate::state::passive) fn clear_locked_attributes(
    spec: &mut TreeSpec,
    tree: &PassiveTreeData,
) {
    let chosen = spec.attribute_overrides.iter().flat_map(|entry| {
        let listed = [&entry.str_nodes, &entry.dex_nodes, &entry.int_nodes];
        let others = entry.others.iter().map(|other| other.node_id);
        listed.into_iter().flatten().copied().chain(others)
    });
    let locked: Vec<u32> = chosen
        .filter(|&id| {
            PassiveAttribute::chosen(spec, id)
                .is_none_or(|attribute| !attribute.is_unlocked(tree, &spec.nodes))
        })
        .collect();
    clear_attributes(spec, &locked);
}

/// Like upstream, a spec has one `<AttributeOverride>` with sorted node lists.
fn assign_attribute(spec: &mut TreeSpec, attribute_nodes: &[u32], attribute: PassiveAttribute) {
    if attribute_nodes.is_empty() {
        return;
    }
    clear_attributes(spec, attribute_nodes);
    if spec.attribute_overrides.is_empty() {
        spec.attribute_overrides.push(AttributeOverride::default());
    }
    let Some(entry) = spec.attribute_overrides.first_mut() else {
        return;
    };
    if let Some(nodes) = attribute.ids_mut(entry) {
        nodes.extend(attribute_nodes);
        nodes.sort_unstable();
        nodes.dedup();
        return;
    }
    entry
        .others
        .extend(attribute_nodes.iter().map(|&node_id| OtherAttribute {
            node_id,
            name: attribute.name().to_owned(),
            unmodelled: Unmodelled::default(),
        }));
    entry.others.sort_by_key(|other| other.node_id);
}

impl AppState {
    /// The attribute that newly allocated `PoE` 2 attribute nodes give: the last attribute that
    /// the user chose in this build.
    #[must_use]
    pub const fn path_attribute(&self) -> PassiveAttribute {
        self.path_attribute
    }

    /// Sets the attribute that newly allocated `PoE` 2 attribute nodes give. The build does not
    /// change.
    pub const fn set_path_attribute(&mut self, attribute: PassiveAttribute) {
        self.path_attribute = attribute;
    }

    /// Makes an allocated `PoE` 2 attribute node give `attribute`, and newly allocated ones too.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the game data of the build is not loaded, the
    /// build has no passive spec, the node is not an allocated attribute node, or the spec cannot
    /// choose `attribute`.
    pub fn set_node_attribute(
        &mut self,
        node_id: u32,
        attribute: PassiveAttribute,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let game = state.active_build_ref()?.game;
            let tree = state
                .active_tree()?
                .ok_or(AppError::BundleNotLoaded(game))?;
            if !tree.node(node_id).is_some_and(is_attribute_node) {
                return Err(AppError::InvalidInput(format!(
                    "node {node_id} is not an attribute node"
                )));
            }
            let unlocked = active_spec(state.active_build_ref()?)
                .is_some_and(|spec| attribute.is_unlocked(tree, &spec.nodes));
            let spec = active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))?;
            if !spec.nodes.contains(&node_id) {
                return Err(AppError::InvalidInput(format!(
                    "attribute node {node_id} is not allocated"
                )));
            }
            if !unlocked {
                return Err(AppError::InvalidInput(format!(
                    "the spec cannot choose {} for node {node_id}",
                    attribute.name()
                )));
            }
            assign_attribute(spec, &[node_id], attribute);
            Ok(())
        })?;
        self.path_attribute = attribute;
        Ok(())
    }
}
