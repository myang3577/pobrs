//! Lists of the tree specs, item sets, skill sets, and config sets of a build.

use std::collections::BTreeMap;

use pob_app::{GameBundle, loadout_spec_info, named_loadouts};
use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use serde::Serialize;

/// One selectable loadout in the Loadouts dropdown and Manage Loadouts popup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamedLoadoutView {
    /// Name, for example `Bossing {2}`.
    pub name: String,
    /// 1-based position of the tree spec.
    pub tree_spec: u32,
    /// Item set ID.
    pub item_set: u32,
    /// Skill set ID.
    pub skill_set: u32,
    /// Config set ID.
    pub config_set: u32,
    /// True when a `{tag}` linked the sets; false for exact-title loadouts in Manage Loadouts.
    pub tagged: bool,
    /// Ascendancy or class name of the tree spec.
    pub class_label: String,
    /// Allocated passive points of the tree spec.
    pub points_used: usize,
}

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
    /// Active weapon set of the active item set (`1`, `2`, or `3`).
    pub weapon_set: u32,
    /// Number of weapon sets available (`2`, or `3` in `PoE` 2 with `AdditionalWeaponSet` or set 3
    /// active).
    pub weapon_set_count: u32,
    /// Skill sets.
    pub skill_sets: Vec<NamedSetSummary>,
    /// ID of the active skill set.
    pub active_skill_set: u32,
    /// Config sets.
    pub config_sets: Vec<NamedSetSummary>,
    /// ID of the active config set.
    pub active_config_set: u32,
    /// Loadouts that the titles of the sets define.
    pub loadouts: Vec<NamedLoadoutView>,
}

fn summary(id: u32, title: Option<&str>, kind: &str) -> NamedSetSummary {
    NamedSetSummary {
        id,
        title: pob_app::set_display_title(title, id, kind),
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
pub(crate) fn set_views(
    doc: &BuildDocument,
    bundle: Option<&GameBundle>,
    flags: &BTreeMap<String, bool>,
) -> SetViews {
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
    let weapon_set = doc
        .item_sets
        .iter()
        .find(|set| set.id == active_item_set)
        .map_or(1, |set| set.weapon_set);
    let weapon_set_count = if doc.game == Game::Poe2
        && (weapon_set == 3 || flags.get("AdditionalWeaponSet") == Some(&true))
    {
        3
    } else {
        2
    };
    SetViews {
        active_spec: resolved(&tree_specs, doc.active_spec),
        weapon_set,
        weapon_set_count,
        active_item_set,
        active_skill_set: resolved(&skill_sets, doc.active_skill_set),
        active_config_set: resolved(&config_sets, doc.active_config_set),
        tree_specs,
        item_sets,
        skill_sets,
        config_sets,
        loadouts: named_loadouts(doc)
            .into_iter()
            .map(|loadout| {
                let (class_label, points_used) = loadout_spec_info(doc, bundle, loadout.tree_spec);
                NamedLoadoutView {
                    name: loadout.name,
                    tree_spec: loadout.tree_spec,
                    item_set: loadout.item_set,
                    skill_set: loadout.skill_set,
                    config_set: loadout.config_set,
                    tagged: loadout.tagged,
                    class_label,
                    points_used,
                }
            })
            .collect(),
    }
}
