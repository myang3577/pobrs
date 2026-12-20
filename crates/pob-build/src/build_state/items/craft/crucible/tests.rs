use pob_core::Game;
use serde_json::{Value, json};

use crate::BuildState;
use crate::build_state::items::craft::tests::{TestResult, apply, craft_build, raw};

const SHIELD_NODE: &str = "WeaponTreeLocalArmourLocalBlock1";

fn load_crucible_data(state: &mut BuildState, configure: impl FnOnce(&mut Value)) -> TestResult {
    let mut game_data = state
        .game_data(Game::Poe1)
        .cloned()
        .ok_or("missing game data")?;
    let mut data = serde_json::to_value(&game_data.data)?;
    configure(&mut data);
    game_data.data = serde_json::from_value(data)?;
    state.load_game_data(game_data);
    Ok(())
}

#[test]
fn shield_crucible_restores_requires_all_lines_and_replaces_in_one_edit() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nStone Wall\nSplintered Tower Shield\nImplicits: 1\n+10 to Strength\n\
         +10 to maximum Life\n{crucible}+20 to Armour",
    )?;
    load_crucible_data(&mut state, |data| {
        data["bases"] = json!([{
            "name": "Splintered Tower Shield", "item_type": "Shield", "tags": ["shield", "default"],
            "implicit_mod_types": [], "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
            "hidden": false, "granted_skills_have_no_reservation": false,
        }]);
        data["crucible"] = json!({
            "caster_uniques": [], "minion_uniques": [],
            "mods": [{
                "id": SHIELD_NODE, "tier": 1, "locations": [1],
                "lines": ["+20 to Armour", "+2% Chance to Block"], "tags": [],
                "weights": [["shield", 500], ["default", 0]],
            }, {
                "id": "WeaponTreeAddedPhysical1", "tier": 1, "locations": [1],
                "lines": ["Adds 2 to 6 Physical Damage"], "tags": [],
                "weights": [["one_hand_weapon", 1000], ["default", 0]],
            }],
        });
    })?;
    let original = raw(&state)?.clone();
    let offered = state.crucible_nodes(1)?.ok_or("missing Crucible nodes")?;
    assert_eq!(offered[0].options.len(), 1);
    assert_eq!(
        offered[0].options[0].label,
        "+20 to Armour/+2% Chance to Block - Tier: 1"
    );
    assert_eq!(offered[0].selected, "");

    let wrong_node = ["", SHIELD_NODE, "", "", ""].map(str::to_owned);
    assert!(apply(&mut state, |patch| patch.crucible = Some(wrong_node)).is_err());
    assert!(!state.can_undo());
    let correct_node = [SHIELD_NODE, "", "", "", ""].map(str::to_owned);
    let preview = state.crucible_preview(1, &correct_node)?;
    assert_eq!(raw(&state)?, &original);
    assert!(!state.can_undo());
    apply(&mut state, |patch| patch.crucible = Some(correct_node))?;
    let edited = &raw(&state)?.text;
    assert_eq!(&preview, edited);
    assert!(edited.contains("Implicits: 1\n+10 to Strength\n+10 to maximum Life"));
    assert!(edited.ends_with("{crucible}+20 to Armour\n{crucible}+2% Chance to Block"));
    assert_eq!(edited.matches("{crucible}").count(), 2);

    let restored = state.crucible_nodes(1)?.ok_or("missing Crucible nodes")?;
    assert_eq!(restored[0].selected, SHIELD_NODE);
    state.undo()?;
    assert_eq!(raw(&state)?, &original);
    Ok(())
}

/// A one-handed weapon base with the Crucible modifiers `mods` and the valid bases of the Dread
/// Captain's Cutlass.
fn load_weapon_crucible(state: &mut BuildState, base: &str, mods: &Value) -> TestResult {
    load_crucible_data(state, |data| {
        data["bases"] = json!([{
            "name": base, "item_type": "One Handed Sword", "tags": ["sword", "one_hand_weapon", "default"],
            "implicit_mod_types": [], "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0,
            "hidden": false, "granted_skills_have_no_reservation": false,
            "weapon": {"phys_min": 10, "phys_max": 20, "fire_min": 0, "fire_max": 0, "cold_min": 0,
                "cold_max": 0, "lightning_min": 0, "lightning_max": 0, "chaos_min": 0, "chaos_max": 0,
                "crit_chance_base": 5.0, "attack_rate_base": 1.2, "range": 11, "reload_time_base": null},
        }]);
        data["unique_valid_bases"] =
            json!({"dread captain's cutlass": [["deepwater_sword", "sword", "default"]]});
        data["crucible"] = json!({"caster_uniques": [], "minion_uniques": [], "mods": mods});
    })
}

fn crucible_mod(id: &str, tags: &[&str], weights: &Value) -> Value {
    json!({"id": id, "tier": 1, "locations": [1], "lines": [id], "tags": tags, "weights": weights})
}

fn offered_ids(state: &BuildState) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let nodes = state.crucible_nodes(1)?.ok_or("missing Crucible nodes")?;
    Ok(nodes[0]
        .options
        .iter()
        .map(|option| option.id.clone())
        .collect())
}

#[test]
fn a_rare_like_unique_takes_the_crucible_modifiers_of_its_valid_bases() -> TestResult {
    let mods = json!([
        crucible_mod(
            "Deepwater",
            &[],
            &json!([["deepwater_sword", 100], ["default", 0]])
        ),
        crucible_mod(
            "OneHand",
            &[],
            &json!([["one_hand_weapon", 100], ["default", 0]])
        ),
    ]);
    let cutlass = "Rarity: UNIQUE\nDread Captain's Cutlass\nGhostflame Blade\nImplicits: 0";
    let mut state = craft_build(Game::Poe1, cutlass)?;
    load_weapon_crucible(&mut state, "Ghostflame Blade", &mods)?;
    assert_eq!(offered_ids(&state)?, ["Deepwater"]);
    let other = "Rarity: UNIQUE\nOther Blade\nGhostflame Blade\nImplicits: 0";
    let mut state = craft_build(Game::Poe1, other)?;
    load_weapon_crucible(&mut state, "Ghostflame Blade", &mods)?;
    assert_eq!(offered_ids(&state)?, ["OneHand"]);
    Ok(())
}

#[test]
fn a_cannot_roll_line_excludes_the_crucible_modifiers_with_its_tag() -> TestResult {
    let weights = json!([["one_hand_weapon", 100], ["default", 0]]);
    let mods = json!([
        crucible_mod("Caster", &["caster", "damage"], &weights),
        crucible_mod("Attack", &["attack"], &weights),
        crucible_mod("Fire", &["elemental", "fire"], &weights),
    ]);
    let text = "Rarity: UNIQUE\nCold Edge\nGhostflame Blade\nImplicits: 0\n\
                Cannot roll Caster Modifiers\nCannot roll Modifiers of Non-Cold Damage Types";
    let mut state = craft_build(Game::Poe1, text)?;
    load_weapon_crucible(&mut state, "Ghostflame Blade", &mods)?;
    assert_eq!(offered_ids(&state)?, ["Attack"]);
    Ok(())
}

#[test]
fn a_crucible_option_preview_adds_its_lines_to_the_item() -> TestResult {
    let weights = json!([["one_hand_weapon", 100], ["default", 0]]);
    let mods = json!([
        crucible_mod("Kept", &["attack"], &weights),
        crucible_mod("Added", &["attack"], &weights),
        crucible_mod("Staff", &[], &json!([["staff", 100], ["default", 0]])),
    ]);
    let text =
        "Rarity: RARE\nDoom Edge\nGhostflame Blade\nImplicits: 0\n+10 to Strength\n{crucible}Kept";
    let mut state = craft_build(Game::Poe1, text)?;
    load_weapon_crucible(&mut state, "Ghostflame Blade", &mods)?;
    let ids = ["Added", "Staff"].map(str::to_owned);
    let previews = state.crucible_mod_previews(1, &ids)?;
    // Upstream adds the modifier to the item and keeps its Crucible lines.
    assert_eq!(
        previews.texts,
        [
            Some(format!("{text}\n{{crucible}}{{tags:attack}}Added")),
            None
        ]
    );
    assert_eq!(previews.slot.as_deref(), Some("Amulet"));
    assert_eq!(
        previews.base, text,
        "the stat changes compare against the item"
    );
    assert_eq!(raw(&state)?.text, text);
    Ok(())
}
