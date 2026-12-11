//! Tests of the rules of active skills and of the supports that change how they are used.

mod always_hit;
mod skill_functions;
mod skill_type_outputs;
mod support_cooldowns;
mod use_time;

use crate::common::{eval_build, gem_slot, skill_def};
use pob_poe2::calc::CalcOutput;
use serde_json::{Value, json};

/// A fire spell with a cast time of one second, the extra skill `types`, and `base_mods`.
fn spell(id: &str, types: &[&str], base_mods: &[Value]) -> Value {
    let all_types: Vec<&str> = ["Spell", "Damage", "Fire"]
        .iter()
        .chain(types)
        .copied()
        .collect();
    let stats = json!([{ "key": "min_fire", "value": 10.0 }, { "key": "max_fire", "value": 10.0 }]);
    let mut skill = skill_def(id, Some(1.0), &all_types, &["spell", "hit"], &stats);
    skill["stat_sets"][0]["base_mods"] = json!(base_mods);
    skill
}

/// A `SkillData` base modifier.
fn skill_data(key: &str, value: &Value) -> Value {
    json!({ "name": "SkillData", "mod_type": "LIST", "value": { "key": key, "value": value },
            "flags": 0, "keyword_flags": 0, "tags": [] })
}

/// Calculates a build that only has `skill`.
fn eval_skill(skill: &Value) -> Result<CalcOutput, String> {
    let id = skill["id"].as_str().ok_or("the skill has no id")?;
    eval_build(&json!([skill]), &json!([]), "", &gem_slot(id, false), "")
}
