//! Rules of single skills, skill flags, and support effects.

mod base_damage;
mod config_options;
mod corpse;
mod damage_over_time;
mod explosions;
mod explosive_arrow;
mod flags;
mod gem_variants;
mod hit_time;
mod support_effects;
mod weapon_supports;

use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::calc::Poe1CalcOutput;
use serde_json::{Value, json};

use crate::calc::fixtures::{START_NODE, eval_bundle, make_spell_skill};
use crate::{Node, Spec, aura_gem, data};

pub(super) type CalcResult = Result<Poe1CalcOutput, Box<dyn std::error::Error>>;

/// A skill that deals 10 fire damage each second, changed by the JSON fields that `edit` sets.
pub(super) fn bundle_with(
    id: &str,
    edit: impl FnOnce(&mut Value),
) -> Result<GameDataBundle, Box<dyn std::error::Error>> {
    let mut skill = make_spell_skill(id, "Fire");
    edit(&mut skill);
    let mut bundle = data()?;
    bundle
        .gems
        .push(serde_json::from_value(aura_gem(id, false))?);
    bundle.skills.push(serde_json::from_value(skill)?);
    // The round trip adds the skill to the lookup indexes.
    Ok(serde_json::from_value(serde_json::to_value(&bundle)?)?)
}

/// `baseMods` that set skill data.
pub(super) fn skill_data(entries: &[(&str, Value)]) -> Vec<Value> {
    entries
        .iter()
        .map(|(key, value)| {
            json!({"name": "SkillData", "mod_type": "LIST", "value": {"key": key, "value": value},
                "flags": 0, "keyword_flags": 0, "tags": []})
        })
        .collect()
}

/// A `baseMods` entry.
pub(super) fn base_mod(name: &str, mod_type: &str, value: &Value) -> Value {
    json!({"name": name, "mod_type": mod_type, "value": value, "flags": 0, "keyword_flags": 0,
        "tags": []})
}

/// Group with the skill as the main skill and its selected part.
pub(super) fn part_group(id: &str, part: u32) -> String {
    format!(
        r#"<Skill enabled="true" mainActiveSkill="1" slot="" includeInFullDPS="true"><Gem nameSpec="{id}" skillId="{id}" level="1" quality="0" enabled="true" count="1" skillPart="{part}"/></Skill>"#
    )
}

/// Calculates a part of the skill against an enemy that only resists cold damage, by 50%.
pub(super) fn calculate(bundle: &GameDataBundle, id: &str, part: u32) -> CalcResult {
    evaluate(bundle, id, part, &[], "")
}

/// Like [`calculate`], with the modifiers of an allocated passive.
pub(super) fn calculate_with(
    bundle: &GameDataBundle,
    id: &str,
    part: u32,
    lines: &'static [&'static str],
) -> CalcResult {
    evaluate(bundle, id, part, lines, "")
}

/// Like [`calculate`], with config inputs.
pub(super) fn calculate_configured(
    bundle: &GameDataBundle,
    id: &str,
    part: u32,
    inputs: &str,
) -> CalcResult {
    evaluate(bundle, id, part, &[], inputs)
}

fn evaluate(
    bundle: &GameDataBundle,
    id: &str,
    part: u32,
    lines: &'static [&'static str],
    inputs: &str,
) -> CalcResult {
    let spec = Spec {
        nodes: &[2],
        groups: &part_group(id, part),
        config: &[
            r#"<Input name="enemyFireResist" number="0"/>"#,
            r#"<Input name="enemyChaosResist" number="0"/>"#,
            r#"<Input name="enemyColdResist" number="50"/>"#,
            inputs,
        ],
        ..Spec::default()
    };
    let node = Node(2, "Test", "notable", lines);
    eval_bundle(&spec, &[START_NODE, node], bundle)
}
