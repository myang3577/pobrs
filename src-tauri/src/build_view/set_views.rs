//! Lists of the tree specs, item sets, skill sets, and config sets of a build.

use std::collections::BTreeMap;

use pob_app::{
    GameBundle, NamedLoadout, TreeVersions, named_loadouts, older_tree_version, tree_versions,
};
use pob_core::Game;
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

/// One passive tree spec of a build, as upstream `TreeTab:GetSpecList` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TreeSpecSummary {
    /// 1-based position of the spec.
    pub id: u32,
    /// Title, or `Default` when the spec has none.
    pub title: String,
    /// Display of the tree version when the spec does not use the target tree. Upstream shows it
    /// before the title as `[version] `. `None` for the target tree or without game data.
    pub older_version: Option<String>,
}

/// The sets of a build and the active ID of each kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SetViews {
    /// Passive tree specs.
    pub tree_specs: Vec<TreeSpecSummary>,
    /// 1-based position of the active tree spec.
    pub active_spec: u32,
    /// The tree versions of the version drop-down. `None` without game data.
    pub tree_versions: Option<TreeVersions>,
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
    pub loadouts: Vec<NamedLoadout>,
}

fn summary(id: u32, title: Option<&str>, kind: &str) -> NamedSetSummary {
    NamedSetSummary {
        id,
        title: pob_app::set_display_title(title, id, kind),
    }
}

/// The active ID, or the first ID when no set has the active ID.
fn resolved(mut ids: impl Iterator<Item = u32> + Clone, active: u32) -> u32 {
    if ids.clone().any(|id| id == active) {
        active
    } else {
        ids.next().unwrap_or(active)
    }
}

fn ids(sets: &[NamedSetSummary]) -> impl Iterator<Item = u32> + Clone {
    sets.iter().map(|set| set.id)
}

/// Lists the sets of a build. Without `bundle` (game data), no spec has an older version.
pub(crate) fn set_views(
    doc: &BuildDocument,
    bundle: Option<&GameBundle>,
    flags: &BTreeMap<String, bool>,
) -> SetViews {
    let tree_specs: Vec<_> = (1..)
        .zip(&doc.specs)
        .map(|(id, spec)| TreeSpecSummary {
            id,
            title: spec.title.clone().unwrap_or_else(|| "Default".to_owned()),
            older_version: bundle.and_then(|bundle| older_tree_version(spec, bundle)),
        })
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
    let active_item_set = resolved(ids(&item_sets), doc.active_item_set);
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
        active_spec: resolved(tree_specs.iter().map(|spec| spec.id), doc.active_spec),
        tree_versions: bundle.map(|bundle| tree_versions(doc, bundle)),
        weapon_set,
        weapon_set_count,
        active_item_set,
        active_skill_set: resolved(ids(&skill_sets), doc.active_skill_set),
        active_config_set: resolved(ids(&config_sets), doc.active_config_set),
        tree_specs,
        item_sets,
        skill_sets,
        config_sets,
        loadouts: named_loadouts(doc),
    }
}
