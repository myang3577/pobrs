//! Ascendancies and bloodlines of a passive tree.

use pob_data_gen::tree::PassiveTreeData;

/// Bloodlines that players cannot get any more. Upstream lists one only while it is selected.
const LEGACY_BLOODLINES: [&str; 3] = ["Warden", "Warlock", "Primalist"];

/// An ascendancy or bloodline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ascendancy {
    /// The `ascendancy_name` of its nodes.
    pub node_name: String,
    /// Display name.
    pub name: String,
    /// What selects it.
    pub owner: AscendancyOwner,
}

/// What selects an ascendancy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AscendancyOwner {
    /// The class with this display name has it.
    Class(String),
    /// A secondary ascendancy that every class can select.
    Bloodline {
        /// Secondary ascendancy ID.
        id: u32,
        /// Whether players cannot get it any more.
        legacy: bool,
    },
}

/// The ascendancies of the classes, then the bloodlines by name.
pub(super) fn ascendancies(tree: &PassiveTreeData) -> Vec<Ascendancy> {
    let mut bloodlines: Vec<_> = tree
        .alternate_ascendancies
        .iter()
        .map(|asc| Ascendancy {
            node_name: asc.upstream_id.clone(),
            name: asc.name.clone(),
            owner: AscendancyOwner::Bloodline {
                id: asc.id,
                legacy: LEGACY_BLOODLINES.contains(&asc.upstream_id.as_str()),
            },
        })
        .collect();
    bloodlines.sort_by(|a, b| a.name.cmp(&b.name));
    tree.classes
        .iter()
        .flat_map(|class| {
            class.ascendancies.iter().map(|asc| Ascendancy {
                node_name: asc
                    .node_ascendancy
                    .clone()
                    .unwrap_or_else(|| asc.id.clone()),
                name: asc.name.clone(),
                owner: AscendancyOwner::Class(class.name.clone()),
            })
        })
        .chain(bloodlines)
        .collect()
}
