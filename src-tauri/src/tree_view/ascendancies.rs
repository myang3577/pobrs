//! Ascendancies and bloodlines of a passive tree, as the UI selects them.

use pob_tree_model::layout::{Ascendancy, AscendancyOwner};
use serde::Serialize;

/// An ascendancy or bloodline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AscendancyView {
    /// The `ascendancy_name` of its nodes.
    pub node_name: String,
    /// Display name.
    pub name: String,
    /// What selects it.
    #[serde(flatten)]
    pub owner: AscendancyOwnerView,
}

/// What selects an ascendancy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AscendancyOwnerView {
    /// The class with this name has it.
    Class {
        /// Display name.
        class_name: String,
    },
    /// A secondary ascendancy that every class can select.
    Bloodline {
        /// Secondary ascendancy ID.
        id: u32,
        /// Whether players cannot get it any more.
        legacy: bool,
    },
}

impl From<&Ascendancy> for AscendancyView {
    fn from(ascendancy: &Ascendancy) -> Self {
        let owner = match &ascendancy.owner {
            AscendancyOwner::Class(class_name) => AscendancyOwnerView::Class {
                class_name: class_name.clone(),
            },
            &AscendancyOwner::Bloodline { id, legacy } => {
                AscendancyOwnerView::Bloodline { id, legacy }
            }
        };
        Self {
            node_name: ascendancy.node_name.clone(),
            name: ascendancy.name.clone(),
            owner,
        }
    }
}
