//! `PoE` 1 sockets of the socket color controls: the base fill, the limit, and abyssal sockets.

use pob_core::Game;
use serde_json::json;

use super::affix::load_affix_data;
use super::{TestResult, craft_build, raw};
use crate::{ItemCraftState, SocketLimits, item_craft_state_with_data};

fn gloves_state(text: &str) -> Result<ItemCraftState, Box<dyn std::error::Error>> {
    let mut state = craft_build(Game::Poe1, text)?;
    load_affix_data(
        &mut state,
        Game::Poe1,
        json!([
            {"implicit_mod_types": [], "name": "Fingerless Silk Gloves", "base_id": null,
             "item_type": "Gloves", "sub_type": "Evasion/Energy Shield", "socket_limit": 4,
             "tags": ["dex_int_armour", "gloves", "armour", "default"], "implicit": null,
             "req_level": 70, "req_str": 0, "req_dex": 56, "req_int": 56, "hidden": false,
             "granted_skills_have_no_reservation": false, "weapon": null, "armour": null,
             "flask": null, "charm": null, "tincture": null}
        ]),
        json!([]),
    )?;
    let data = state.game_data(Game::Poe1).map(|game_data| &game_data.data);
    Ok(item_craft_state_with_data(Game::Poe1, raw(&state)?, data))
}

fn limits(selectable: u32, abyssal: u32) -> SocketLimits {
    SocketLimits {
        selectable,
        abyssal,
        new_color: "G".to_owned(),
    }
}

#[test]
fn an_item_without_a_sockets_line_has_the_linked_sockets_of_its_base() -> TestResult {
    let craft = gloves_state("Rarity: RARE\nDoom Grip\nFingerless Silk Gloves")?;
    assert_eq!(craft.sockets, "G-G-G-G");
    assert_eq!(craft.socket_limits, Some(limits(4, 0)));
    Ok(())
}

#[test]
fn the_socket_limit_of_the_base_bounds_the_added_sockets() -> TestResult {
    let craft = gloves_state("Rarity: RARE\nDoom Grip\nFingerless Silk Gloves\nSockets: R-B")?;
    assert_eq!(craft.sockets, "R-B");
    assert_eq!(craft.socket_limits, Some(limits(4, 0)));
    Ok(())
}

#[test]
fn abyssal_sockets_take_the_place_of_the_last_sockets() -> TestResult {
    let craft = gloves_state(
        "Rarity: RARE\nDoom Grip\nFingerless Silk Gloves\nSockets: R-R-B-B\nImplicits: 0\nHas 1 Abyssal Socket",
    )?;
    assert_eq!(craft.sockets, "R-R-B A");
    assert_eq!(craft.socket_limits, Some(limits(3, 1)));
    Ok(())
}

#[test]
fn an_item_with_no_sockets_has_no_socket_controls() -> TestResult {
    let craft = gloves_state(
        "Rarity: UNIQUE\nHollow Grip\nFingerless Silk Gloves\nImplicits: 0\nHas no Sockets",
    )?;
    assert_eq!(craft.sockets, "");
    assert_eq!(craft.socket_limits, Some(limits(0, 0)));
    Ok(())
}
