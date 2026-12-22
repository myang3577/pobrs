//! Item base rows and item type tables of the game data JSON.

use serde_json::{Value, json};

/// Returns the game data JSON of a base with no implicit, requirements, or granted skills.
#[must_use]
pub fn item_base(name: &str, item_type: &str, tags: &[&str]) -> Value {
    json!({"name": name, "item_type": item_type, "tags": tags, "implicit_mod_types": [],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
        "granted_skills_have_no_reservation": false})
}

/// Returns the weapon types of `game` (`poe1` or `poe2`) as the exported game data has them.
#[must_use]
pub fn weapon_types(game: &str) -> Value {
    let text = match game {
        "poe1" => include_str!("weapon-types-poe1.json"),
        "poe2" => include_str!("weapon-types-poe2.json"),
        _ => "{}",
    };
    serde_json::from_str(text).unwrap_or_default()
}

/// Returns the item class facts of each item type of `game` (`poe1` or `poe2`) as the exported
/// game data has them.
#[must_use]
pub fn item_types(game: &str) -> Value {
    let text = match game {
        "poe1" => include_str!("item-types-poe1.json"),
        "poe2" => include_str!("item-types-poe2.json"),
        _ => "{}",
    };
    serde_json::from_str(text).unwrap_or_default()
}

/// Returns the catalysts of `game` (`poe1` or `poe2`) as the exported game data has them.
#[must_use]
pub fn catalysts(game: &str) -> Value {
    let text = match game {
        "poe1" => include_str!("catalysts-poe1.json"),
        "poe2" => include_str!("catalysts-poe2.json"),
        _ => "[]",
    };
    serde_json::from_str(text).unwrap_or_default()
}
