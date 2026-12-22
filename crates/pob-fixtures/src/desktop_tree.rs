use pob_core::Game;
use pob_data_gen::{default_tree_version, tree::PassiveTreeData};
use serde_json::json;

/// Returns a small passive tree for desktop session tests.
///
/// # Errors
///
/// Returns an error if the tree fixture fails to deserialize.
pub fn desktop_tree(game: Game) -> Result<PassiveTreeData, serde_json::Error> {
    let classes = match game {
        Game::Poe1 => json!([
            {
                "id": 1, "name": "Marauder", "base_str": 20, "base_dex": 10,
                "base_int": 10, "start_node": 1, "ascendancies": [
                    {"id": "Juggernaut", "name": "Juggernaut"},
                    {"id": "Berserker", "name": "Berserker"}
                ]
            }
        ]),
        Game::Poe2 => json!([
            {
                "id": 0, "name": "Marauder", "base_str": 15, "base_dex": 7,
                "base_int": 7, "start_node": 1, "ascendancies": []
            },
            {
                "id": 1, "name": "Witch", "base_str": 7, "base_dex": 7,
                "base_int": 15, "start_node": 1, "ascendancies": [
                    {"id": "Bloodmage", "name": "Blood Mage"},
                    {"id": "Infernalist", "name": "Infernalist"}
                ]
            },
            {
                "id": 6, "name": "Warrior", "base_str": 15, "base_dex": 7,
                "base_int": 7, "start_node": 1, "ascendancies": [
                    {"id": "Titan", "name": "Titan"},
                    {"id": "Warbringer", "name": "Warbringer"}
                ]
            },
            {
                "id": 7, "name": "Sorceress", "base_str": 7, "base_dex": 7,
                "base_int": 15, "start_node": 1, "ascendancies": [
                    {"id": "Stormweaver", "name": "Stormweaver"},
                    {"id": "Chronomancer", "name": "Chronomancer"}
                ]
            }
        ]),
    };
    serde_json::from_value(json!({
        "mastery_effects": {},
        "game": game, "tree_version": default_tree_version(game),
        "upstream_commit": "test",
        "classes": classes,
        "groups": [{"id": 7, "x": 100.0, "y": 200.0, "orbits": [0, 1], "nodes": [1, 2]}],
        "nodes": [
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 1, "name": "Start", "kind": "class_start", "ascendancy_name": null,
             "class_start_index": null, "group_id": 7, "orbit": 0, "orbit_index": 0,
             "out_edges": [2], "in_edges": [], "stats": [], "grant_passive_points": 0},
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 2, "name": "Brute", "kind": "notable", "ascendancy_name": null,
             "class_start_index": null, "group_id": 7, "orbit": 1, "orbit_index": 0,
             "out_edges": [3], "in_edges": [1], "stats": ["+10 to Strength"],
             "grant_passive_points": 0},
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 5, "name": "Small Jewel Socket", "kind": "jewel_socket",
             "ascendancy_name": null, "class_start_index": null, "group_id": null,
             "orbit": null, "orbit_index": null, "out_edges": [], "in_edges": [],
             "stats": [], "grant_passive_points": 0},
            {"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": 3, "name": "Proxy", "kind": "normal", "ascendancy_name": null,
             "class_start_index": null, "group_id": null, "orbit": null,
             "orbit_index": null, "out_edges": [], "in_edges": [2], "stats": [],
             "grant_passive_points": 0}
        ]
    }))
}

/// Returns the desktop test tree with a mastery node that offers Life and Strength effects.
///
/// # Errors
///
/// Returns an error if the tree fixture fails to deserialize.
pub fn desktop_mastery_tree() -> Result<PassiveTreeData, Box<dyn std::error::Error>> {
    let mut raw_tree = serde_json::to_value(desktop_tree(Game::Poe1)?)?;
    raw_tree["mastery_effects"] = json!({
        "101": ["+50 to maximum Life"],
        "102": ["+30 to Strength"]
    });
    raw_tree["nodes"]
        .as_array_mut()
        .ok_or("missing nodes")?
        .push(json!({
            "id": 4, "name": "Life Mastery", "kind": "mastery", "ascendancy_name": null,
            "class_start_index": null, "group_id": 7, "orbit": 1, "orbit_index": 1,
            "out_edges": [], "in_edges": [2], "stats": [], "grant_passive_points": 0,
            "mastery_effect_ids": [101, 102], "unlock_nodes": [], "free_allocate": false
        }));
    serde_json::from_value(raw_tree).map_err(Into::into)
}
