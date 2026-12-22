//! Socketed augments, their eligibility, and their effects.

mod bonded_idols;
mod bonded_lines;
pub(crate) mod charms_and_runes;
mod rune_eligibility;
mod shield_soul_cores;

use pob_data_gen::tree::PassiveTreeData;
use serde_json::json;

/// A Sorceress tree whose node 2 grants the benefits of Bonded modifiers.
fn bonded_tree() -> Result<PassiveTreeData, String> {
    serde_json::from_value(json!({
        "game": "poe2", "upstream_commit": "t", "tree_version": "0_5", "mastery_effects": {},
        "classes": [{"id": 7, "name": "Sorceress", "start_node": 1, "ascendancies": [], "base_str": 7, "base_dex": 7, "base_int": 15}],
        "groups": [],
        "nodes": [
            {"id": 1, "name": "Start", "kind": "normal", "stats": [], "in_edges": [], "out_edges": [2],
             "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "grant_passive_points": 0},
            {"id": 2, "name": "Bonded", "kind": "notable",
             "stats": ["Gain the benefits of Bonded modifiers on Runes and Idols"], "in_edges": [1], "out_edges": [],
             "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "grant_passive_points": 0}
        ]
    }))
    .map_err(|err| err.to_string())
}
