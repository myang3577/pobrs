use pob_core::Game;
use serde_json::json;

use crate::state::items::craft::tests::{TestResult, apply, craft_build, raw};

const SHIELD_NODE: &str = "WeaponTreeLocalArmourLocalBlock1";

#[test]
fn shield_crucible_restores_requires_all_lines_and_replaces_in_one_edit() -> TestResult {
    let mut state = craft_build(
        Game::Poe1,
        "Rarity: RARE\nStone Wall\nSplintered Tower Shield\nImplicits: 1\n+10 to Strength\n\
         +10 to maximum Life\n{crucible}+20 to Armour",
    )?;
    let mut bundle = state.bundle(Game::Poe1).cloned().ok_or("missing bundle")?;
    let mut data = serde_json::to_value(&bundle.data)?;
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
    bundle.data = serde_json::from_value(data)?;
    state.load_bundle(bundle);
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
