//! Lists of the tree specs, item sets, skill sets, and config sets of a build.

use pob_core::build_xml::BuildDocument;
use serde::Serialize;

/// One selectable set of a build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamedSetSummary {
    /// Set ID. For tree specs, the 1-based position.
    pub id: u32,
    /// Title, or `Default` / `<Kind> N` when the set has none.
    pub title: String,
}

/// The sets of a build and the active ID of each kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SetViews {
    /// Passive tree specs.
    pub tree_specs: Vec<NamedSetSummary>,
    /// 1-based position of the active tree spec.
    pub active_spec: u32,
    /// Item sets.
    pub item_sets: Vec<NamedSetSummary>,
    /// ID of the active item set.
    pub active_item_set: u32,
    /// Whether the active item set uses the second weapon set.
    pub use_second_weapon_set: bool,
    /// Skill sets.
    pub skill_sets: Vec<NamedSetSummary>,
    /// ID of the active skill set.
    pub active_skill_set: u32,
    /// Config sets.
    pub config_sets: Vec<NamedSetSummary>,
    /// ID of the active config set.
    pub active_config_set: u32,
}

fn summary(id: u32, title: Option<&str>, kind: &str) -> NamedSetSummary {
    let title = title.map(str::trim).filter(|title| !title.is_empty());
    NamedSetSummary {
        id,
        title: title.map_or_else(
            || {
                if id == 1 {
                    "Default".to_owned()
                } else {
                    format!("{kind} {id}")
                }
            },
            str::to_owned,
        ),
    }
}

/// The active ID, or the ID of the first set when no set has the active ID.
fn resolved(sets: &[NamedSetSummary], active: u32) -> u32 {
    if sets.iter().any(|set| set.id == active) {
        active
    } else {
        sets.first().map_or(active, |set| set.id)
    }
}

/// Lists the sets of a build.
pub(crate) fn set_views(doc: &BuildDocument) -> SetViews {
    let tree_specs: Vec<_> = (1..)
        .zip(&doc.specs)
        .map(|(id, spec)| summary(id, spec.title.as_deref(), "Tree"))
        .collect();
    let item_sets: Vec<_> = (doc.item_sets.iter())
        .map(|set| summary(set.id, set.title.as_deref(), "Set"))
        .collect();
    let skill_sets: Vec<_> = (doc.skill_sets.iter())
        .map(|set| summary(set.id, set.title.as_deref(), "Set"))
        .collect();
    let config_sets: Vec<_> = (doc.config_sets.iter())
        .map(|set| summary(set.id, set.title.as_deref(), "Set"))
        .collect();
    let active_item_set = resolved(&item_sets, doc.active_item_set);
    SetViews {
        active_spec: resolved(&tree_specs, doc.active_spec),
        use_second_weapon_set: doc
            .item_sets
            .iter()
            .find(|set| set.id == active_item_set)
            .is_some_and(|set| set.use_second_weapon_set),
        active_item_set,
        active_skill_set: resolved(&skill_sets, doc.active_skill_set),
        active_config_set: resolved(&config_sets, doc.active_config_set),
        tree_specs,
        item_sets,
        skill_sets,
        config_sets,
    }
}
