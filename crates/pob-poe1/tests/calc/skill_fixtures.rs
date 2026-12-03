//! Skill definitions that the calculation tests add to the game data bundle.

use pob_data_gen::game_data::GameDataBundle;
use serde_json::{Value, json};

use crate::data;

pub(in crate::calc) fn test_attack_skill(
    id: &str,
    types: &[&str],
    stat_keys: &[&str],
    vals: &[f64],
) -> Value {
    json!({
        "id": id,
        "name": id,
        "is_support": false,
        "cast_time": null,
        "base_effectiveness": null,
        "incremental_effectiveness": null,
        "damage_effectiveness": null,
        "skill_types": types,
        "require_skill_types": [],
        "add_skill_types": [],
        "exclude_skill_types": [],
        "levels": [{
            "level": 1, "level_requirement": 1, "crit_chance": null,
            "damage_effectiveness": 1.0, "base_multiplier": null,
            "attack_speed_multiplier": 0.0, "cooldown": null,
            "stored_uses": null, "cost": {}, "reservation": {}
        }],
        "stat_sets": [{
            "label": null,
            "base_effectiveness": null,
            "incremental_effectiveness": null,
            "stat_keys": stat_keys,
            "constant_stats": [],
            "levels": [{
                "level": 1,
                "actor_level": null,
                "stat_interpolation": vec![1; vals.len()],
                "values": vals
            }],
            "stat_map": {}
        }]
    })
}

pub(in crate::calc) fn make_gem_def(id: &str, is_support: bool) -> Value {
    json!({
        "id": format!("Gem{id}"),
        "name": id,
        "granted_effect_id": id,
        "secondary_granted_effect_id": null,
        "tags": [],
        "req_str": 0,
        "req_dex": 0,
        "req_int": 0,
        "natural_max_level": 20,
        "is_support": is_support
    })
}

/// Bundle where the test attack skill has the given extra skill types.
pub(in crate::calc) fn bundle_with_types(
    types: &[&str],
) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for skill in bundle.skills.iter_mut().filter(|s| s.id == "TestStrike") {
        skill
            .skill_types
            .extend(types.iter().map(|t| (*t).to_owned()));
    }
    Ok(bundle)
}
