//! Skill definitions that the calculation tests add to the game data bundle.

use pob_data_gen::game_data::{GameDataBundle, SkillDef};
use serde_json::{Value, json};

use pob_poe1::calc::Poe1CalcOutput;

use crate::calc::fixtures::{START_NODE, eval_bundle, gem};
use crate::{Gear, Spec, data, item};

pub(in crate::calc) fn test_attack_skill(
    id: &str,
    types: &[&str],
    stat_keys: &[&str],
    vals: &[f64],
) -> Value {
    pob_fixtures::complete_skill(json!({
        "quality_stats": [], "alt_quality_stats": [],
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
            "stat_interpolation": [],
            "level": 1, "level_requirement": 1, "crit_chance": null,
            "damage_effectiveness": 1.0, "base_multiplier": null,
            "attack_speed_multiplier": 0.0, "cooldown": null,
            "stored_uses": null, "cost": {}, "reservation": {}
        }],
        "stat_sets": [{
            "base_flags": crate::skill_flags(types),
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
    }))
}

pub(in crate::calc) fn make_gem_def(id: &str, is_support: bool) -> Value {
    json!({
        "additional_granted_effect_ids": [], "granted_effect_display_order": [], "listing": "listed",
        "id": format!("Gem{id}"),
        "game_id": format!("Gem{id}"),
        "name": id,
        "granted_effect_id": id,
        "secondary_granted_effect_id": null,
        "tags": [],
        "req_str": 0,
        "req_dex": 0,
        "req_int": 0,
        "natural_max_level": 20, "tag_string": "", "is_lineage": false,
        "is_support": is_support
    })
}

/// Adds skill types, and the skill flags that skills of these types have, to a skill.
pub(in crate::calc) fn add_skill_types(skill: &mut SkillDef, types: &[&str]) {
    skill
        .skill_types
        .extend(types.iter().map(|name| (*name).to_owned()));
    if let Some(set) = skill.stat_sets.first_mut() {
        let flags = crate::skill_flags(types);
        set.base_flags.extend(flags.into_iter().map(str::to_owned));
    }
}

/// Bundle where the test attack skill has the given extra skill types.
pub(in crate::calc) fn bundle_with_types(
    types: &[&str],
) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut bundle = data()?;
    for skill in bundle.skills.iter_mut().filter(|s| s.id == "TestStrike") {
        add_skill_types(skill, types);
    }
    Ok(bundle)
}

/// Adds a `Divine Life Flask` base item (2400 base life) to `bundle`.
pub(in crate::calc) fn add_divine_life_flask(
    bundle: &mut GameDataBundle,
) -> Result<(), serde_json::Error> {
    let mut flask_base = crate::base_json("Divine Life Flask", "Flask", &Value::Null, &Value::Null);
    flask_base["flask"] = json!({
        "life": 2400.0,
        "mana": 0.0,
        "duration": 3.5,
        "charges_used": 15.0,
        "charges_max": 45.0,
        "buff": []
    });
    bundle.bases.push(serde_json::from_value(flask_base)?);
    Ok(())
}

/// Minimal single-level skill or support with empty stat sets.
pub(in crate::calc) fn empty_skill(
    id: &str,
    is_support: bool,
    skill_types: &[&str],
    require_skill_types: &[&str],
) -> Value {
    let mut skill = test_attack_skill(id, skill_types, &[], &[]);
    skill["is_support"] = json!(is_support);
    skill["require_skill_types"] = json!(require_skill_types);
    skill
}

/// Calculates a build with the gem in a Plate Vest that has the line.
pub(in crate::calc) fn eval_in_plate_vest(
    bundle: &GameDataBundle,
    gem_name: &str,
    line: &str,
) -> Result<Poe1CalcOutput, Box<dyn std::error::Error>> {
    let gear = [Gear {
        slot: "Body Armour",
        text: item("Plate Vest", &[line]),
    }];
    let gem = gem(gem_name);
    let spec = Spec {
        gear: &gear,
        groups: &format!(r#"<Skill enabled="true" slot="Body Armour">{gem}</Skill>"#),
        ..Spec::default()
    };
    eval_bundle(&spec, &[START_NODE], bundle)
}
