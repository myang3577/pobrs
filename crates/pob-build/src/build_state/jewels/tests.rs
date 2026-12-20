//! Tests for jewels in passive tree sockets, including undo and recalculation.

use pob_core::Game;
use serde_json::json;

use crate::tests::edit::{doc, state_with};
use crate::{BuildError, BuildState, evaluate_build, is_jewel_text, tests};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const BUILD: &str = r#"<PathOfBuilding>
  <Build level="30" className="Marauder"/>
  <Tree activeSpec="1"><Spec classId="1" treeVersion="3_30" nodes="1,2,3,4"/></Tree>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Brood Eye
Cobalt Jewel
+25 to Strength</Item>
    <Item id="2">Rarity: RARE
Doom Glint
Crimson Jewel
+10 to Dexterity</Item>
    <Item id="3">Rarity: UNIQUE
Darkness Enthroned
Stygian Vise
75% increased Effect of Socketed Abyss Jewels</Item>
    <Item id="4">Rarity: RARE
Doom Bite
Steel Ring
+1 Jewel</Item>
    <Item id="5">Rarity: MAGIC
Vivid Cobalt Jewel
+10 to Strength</Item>
    <Item id="6">Rarity: MAGIC
Cobalt Jewel of the Lynx
+10 to Dexterity</Item>
    <Item id="7">Rarity: MAGIC
Vivid Cobalt Jewel of the Lynx
+10 to Dexterity</Item>
    <Item id="8">Rarity: MAGIC
Fiery Ruby of the Fox
+10 to Dexterity</Item>
    <Item id="9">Rarity: MAGIC
Fiery Ruby Ring of the Fox
+10 to Dexterity
+1 Jewel</Item>
    <ItemSet id="1"/>
  </Items>
</PathOfBuilding>"#;

fn socket_node(id: u32) -> serde_json::Value {
    json!({"mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id, "name": "Small Jewel Socket", "kind": "jewel_socket",
           "ascendancy_name": null, "class_start_index": null, "group_id": null,
           "orbit": null, "orbit_index": null, "out_edges": [], "in_edges": [],
           "stats": [], "grant_passive_points": 0})
}

/// A tree with notable node 2 and jewel sockets 3 and 4. Node 5 is a socket that is not allocated.
fn socket_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut tree = tests::tree_fixture(Game::Poe1, "3_30", "Marauder", "+10 to Strength");
    if let Some(nodes) = tree["nodes"].as_array_mut() {
        nodes.extend([socket_node(3), socket_node(4), socket_node(5)]);
    }
    let mut state = state_with(BUILD)?;
    state.load_game_data(tests::data_with_tree(Game::Poe1, tree)?);
    Ok(state)
}

fn sockets(state: &BuildState) -> Result<Vec<(u32, u32)>, BuildError> {
    Ok(doc(state)?.specs[0]
        .sockets
        .iter()
        .map(|(&node, &item)| (node, item))
        .collect())
}

fn strength(state: &BuildState) -> Result<f64, Box<dyn std::error::Error>> {
    let build = doc(state)?;
    let game_data = state.game_data(Game::Poe1).ok_or("missing game data")?;
    Ok(evaluate_build(build, game_data)?
        .stat("Str")
        .ok_or("missing Str")?)
}

#[test]
fn sockets_moves_and_unsockets_a_jewel() -> TestResult {
    let mut state = socket_state()?;
    state.set_tree_jewel(3, Some(1))?;
    state.set_tree_jewel(4, Some(2))?;
    assert_eq!(sockets(&state)?, vec![(3, 1), (4, 2)]);

    // Item 1 moves to socket 4, so it is not socketed twice and item 2 leaves.
    state.set_tree_jewel(4, Some(1))?;
    assert_eq!(sockets(&state)?, vec![(4, 1)]);

    state.set_tree_jewel(4, None)?;
    assert_eq!(sockets(&state)?, vec![]);
    // Clearing an empty socket changes nothing, so it adds no undo entry.
    state.set_tree_jewel(4, None)?;
    state.undo()?;
    assert_eq!(sockets(&state)?, vec![(4, 1)]);
    Ok(())
}

#[test]
fn rejects_bad_sockets_without_changing_the_build() -> TestResult {
    let mut state = socket_state()?;
    state.set_tree_jewel(3, Some(1))?;
    let before = doc(&state)?.clone();
    // Node 5 is a socket but not allocated; node 2 is allocated but not a socket.
    assert!(matches!(
        state.set_tree_jewel(5, Some(1)),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.set_tree_jewel(2, Some(1)),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.set_tree_jewel(4, Some(99)),
        Err(BuildError::NotFound(_))
    ));
    assert_eq!(doc(&state)?, &before);
    Ok(())
}

#[test]
fn needs_a_build_and_checks_nodes_without_game_data() -> TestResult {
    assert!(matches!(
        BuildState::new().set_tree_jewel(3, None),
        Err(BuildError::NoActiveBuild)
    ));
    // Without game data only the allocation of the node is known.
    let mut state = state_with(BUILD)?;
    state.set_tree_jewel(2, Some(1))?;
    assert!(matches!(
        state.set_tree_jewel(9, Some(1)),
        Err(BuildError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn undo_and_redo_restore_the_socket_and_stats() -> TestResult {
    let mut state = socket_state()?;
    let empty = strength(&state)?;
    state.set_tree_jewel(3, Some(1))?;
    let socketed = strength(&state)?;
    assert!((socketed - empty - 25.0).abs() < 1e-6, "{empty} {socketed}");

    state.undo()?;
    assert_eq!(sockets(&state)?, vec![]);
    assert!((strength(&state)? - empty).abs() < 1e-6);
    state.redo()?;
    assert_eq!(sockets(&state)?, vec![(3, 1)]);
    assert!((strength(&state)? - socketed).abs() < 1e-6);
    Ok(())
}

#[test]
fn detects_jewels_from_header_lines_only() {
    assert!(is_jewel_text(
        "Rarity: RARE\nBrood Eye\nCobalt Jewel\n--------\n+1"
    ));
    assert!(is_jewel_text(
        "Item Class: Jewels\nRarity: RARE\nMind Gem\nRuby"
    ));
    assert!(is_jewel_text("Rarity: UNIQUE\nX\nTime-Lost Diamond"));
    assert!(is_jewel_text("Rarity: RARE\nX\nLupine Charm"));
    // Mod lines can name jewels, and PoB item text has no separator lines.
    assert!(!is_jewel_text(
        "Rarity: UNIQUE\nDarkness Enthroned\nStygian Vise\n75% increased Effect of Socketed Abyss Jewels"
    ));
    assert!(!is_jewel_text(
        "Rarity: RARE\nDoom Bite\nSteel Ring\n+1 Jewel"
    ));
}

#[test]
fn detects_magic_jewels_by_the_single_name_line() {
    for name in [
        "Vivid Cobalt Jewel",
        "Cobalt Jewel of the Lynx",
        "Vivid Cobalt Jewel of the Lynx",
        "Fiery Ruby of the Fox",
        "Time-Lost Ruby of the Fox",
        "Hale Ursine Charm of the Fox",
    ] {
        assert!(
            is_jewel_text(&format!("Rarity: MAGIC\n{name}\n+1")),
            "{name}"
        );
    }
    assert!(!is_jewel_text(
        "Rarity: MAGIC\nFiery Ruby Ring of the Fox\n+1 Jewel"
    ));
    assert!(!is_jewel_text(
        "Rarity: MAGIC\nSteel Ring of the Fox\n+1 to all Jewels"
    ));
}

#[test]
fn rejects_magic_flasks_and_charms_with_jewel_base_words() {
    assert!(!is_jewel_text(
        "Rarity: MAGIC\nExperimenter's Ruby Flask of Heat"
    ));
    assert!(!is_jewel_text("Rarity: MAGIC\nSapphire Charm of the Lynx"));
    assert!(!is_jewel_text("Rarity: MAGIC\nEmerald Amulet of the Fox"));
    assert!(!is_jewel_text(
        "Item Class: Utility Flasks\nRarity: MAGIC\nRuby Flask of Heat\n+1 Jewel"
    ));
    assert!(!is_jewel_text(
        "Item Class: Utility Flasks\nRarity: RARE\nDoom Flask\nRuby"
    ));
}

#[test]
fn sockets_magic_jewels() -> TestResult {
    let mut state = socket_state()?;
    for id in [5, 6, 7, 8] {
        state.set_tree_jewel(3, Some(id))?;
        assert_eq!(sockets(&state)?, vec![(3, id)]);
    }
    assert!(matches!(
        state.set_tree_jewel(4, Some(9)),
        Err(BuildError::InvalidInput(_))
    ));
    Ok(())
}

#[test]
fn rejects_items_that_are_not_jewels() -> TestResult {
    let mut state = socket_state()?;
    for id in [3, 4] {
        assert!(matches!(
            state.set_tree_jewel(3, Some(id)),
            Err(BuildError::InvalidInput(_))
        ));
    }
    assert_eq!(sockets(&state)?, vec![]);
    Ok(())
}

#[test]
fn clears_a_jewel_from_a_node_that_is_no_longer_allocated() -> TestResult {
    let mut state = socket_state()?;
    state.set_tree_jewel(3, Some(1))?;
    // Deallocating node 3 leaves the jewel in the spec.
    state.active_build_mut()?.specs[0]
        .nodes
        .retain(|&node| node != 3);
    assert_eq!(sockets(&state)?, vec![(3, 1)]);
    state.set_tree_jewel(3, None)?;
    assert_eq!(sockets(&state)?, vec![]);
    Ok(())
}

#[test]
fn a_charm_socket_holds_only_charms_and_a_charm_fits_only_there() -> TestResult {
    let mut tree = tests::tree_fixture(Game::Poe1, "3_30", "Marauder", "+10 to Strength");
    let mut charm_socket = socket_node(4);
    charm_socket["name"] = json!("Charm Socket");
    if let Some(nodes) = tree["nodes"].as_array_mut() {
        nodes.extend([socket_node(3), charm_socket]);
    }
    let mut game_data = tests::data_with_tree(Game::Poe1, tree)?;
    let base = |name: &str, sub_type: Option<&str>| {
        json!({"name": name, "item_type": "Jewel", "sub_type": sub_type, "tags": ["default"],
               "implicit_mod_types": [], "req_level": 0, "req_str": 0, "req_dex": 0,
               "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false})
    };
    game_data.data.bases = serde_json::from_value(json!([
        base("Cobalt Jewel", None),
        base("Ursine Charm", Some("Charm")),
    ]))?;
    // The base index is built when the data is read.
    game_data.data = serde_json::from_str(&serde_json::to_string(&game_data.data)?)?;
    let charm_build = BUILD.replace(
        "<ItemSet id=\"1\"/>",
        "<Item id=\"10\">Rarity: MAGIC\nUrsine Charm\n+10 to Strength</Item><ItemSet id=\"1\"/>",
    );
    let mut state = state_with(&charm_build)?;
    state.load_game_data(game_data);

    assert!(state.set_tree_jewel(4, Some(1)).is_err());
    assert!(state.set_tree_jewel(3, Some(10)).is_err());
    state.set_tree_jewel(4, Some(10))?;
    state.set_tree_jewel(3, Some(1))?;
    assert_eq!(sockets(&state)?, vec![(3, 1), (4, 10)]);
    Ok(())
}
