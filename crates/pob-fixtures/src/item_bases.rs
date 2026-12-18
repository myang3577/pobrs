//! Item base rows of the game data JSON.

use serde_json::{Value, json};

/// Returns the game data JSON of a base with no implicit, requirements, or granted skills.
#[must_use]
pub fn item_base(name: &str, item_type: &str, tags: &[&str]) -> Value {
    json!({"name": name, "item_type": item_type, "tags": tags, "implicit_mod_types": [],
        "req_level": 1, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
        "granted_skills_have_no_reservation": false})
}
