//! The granted effect fields of the game data bundle.

use std::collections::BTreeMap;

use serde_json::{Value as Json, json};

use super::super::syntax::{Key, Table, Value, integer};
use super::levels::{number_list, rows, skill_level};
use super::{
    Encoder, enabled, fallback, number, optional, optional_table, stat_entries, string_list, text,
    true_keys, truthy,
};

impl Encoder<'_> {
    pub(super) fn skill(&self, id: &str, skill: &Table) -> Result<Json, String> {
        let first_level = rows(skill.get("levels"))?.next().transpose()?;
        let levels = rows(skill.get("levels"))?
            .map(|entry| {
                let (level, row) = entry?;
                skill_level(level, row)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let first_set =
            optional_table(skill.get("statSets"))?.and_then(|table| table.at(1).table().ok());
        let first_set_value = |key| {
            fallback(
                skill.get(key),
                first_set.map_or(&Value::Nil, |set| set.get(key)),
            )
        };
        let origin = if truthy(skill.get("fromItem")) {
            "item"
        } else if truthy(skill.get("fromTree")) {
            "passive"
        } else {
            "gem"
        };
        let first_damage =
            first_level.map_or(&Value::Nil, |(_, level)| level.get("damageEffectiveness"));
        let mut result = json!({
            "id": id,
            "name": skill.get("name").text()?,
            "description": text(skill.get("description"))?,
            "flavour_text": string_list(skill.get("flavourText"))?,
            "legacy": enabled(skill.get("legacy")),
            "hidden": enabled(skill.get("hidden")),
            "is_support": enabled(skill.get("support")),
            "color": optional(skill.get("color"), color)?,
            "cast_time": number(skill.get("castTime"))?,
            "base_effectiveness": number(first_set_value("baseEffectiveness"))?,
            "incremental_effectiveness": number(first_set_value("incrementalEffectiveness"))?,
            "damage_effectiveness": number(fallback(skill.get("damageEffectiveness"), first_damage))?,
            "skill_types": self.type_set(skill.get("skillTypes"))?,
            "require_skill_types": self.type_list(skill.get("requireSkillTypes"))?,
            "add_skill_types": self.type_list(skill.get("addSkillTypes"))?,
            "exclude_skill_types": self.type_list(skill.get("excludeSkillTypes"))?,
            "levels": levels,
            "quality_stats": quality(skill.get("qualityStats"))?,
            "alt_quality_stats": quality(skill.get("altQualityStats"))?,
            "stat_sets": self.stat_sets(skill)?,
            "add_flags": true_keys(skill.get("addFlags"))?,
            "weapon_types": true_keys(skill.get("weaponTypes"))?,
            "minion_skill_types": self.type_set(skill.get("minionSkillTypes"))?,
            "ignore_minion_types": enabled(skill.get("ignoreMinionTypes")),
            "supported_skills": if truthy(skill.get("supportGemsOnly")) { "gems" } else { "any" },
            "cannot_be_supported": enabled(skill.get("cannotBeSupported")),
            "parts": parts(skill.get("parts"))?,
            "side_bar": if truthy(skill.get("hideFromSideBar")) { "hide" } else { "show" },
            "gem_families": string_list(skill.get("gemFamily"))?,
            "minion_uses": true_keys(skill.get("minionUses"))?,
            "minion_item_source": if truthy(skill.get("minionHasItemSet")) { "item_set" } else { "player" },
            "add_minion_list": string_list(skill.get("addMinionList"))?,
            "supported_actor": if truthy(skill.get("isTrigger")) { "player" } else { "any" },
            "origin": origin,
        });
        if let Some(plus) = text(skill.get("plusVersionOf"))? {
            result["plus_version_of"] = json!(plus);
        }
        if let Some(totem_id) = optional(skill.get("skillTotemId"), |v| integer(v.number()?))? {
            result["skill_totem_id"] = json!(totem_id);
        }
        if truthy(skill.get("minionList")) {
            result["minion_list"] = json!(string_list(skill.get("minionList"))?);
        }
        self.add_base_mods(&mut result, skill)?;
        Ok(result)
    }
}

fn color(value: &Value) -> Result<&'static str, String> {
    match integer(value.number()?)? {
        1 => Ok("red"),
        2 => Ok("green"),
        3 => Ok("blue"),
        4 => Ok("white"),
        _ => Err(format!("unknown gem color {value:?}")),
    }
}

fn quality(value: &Value) -> Result<Vec<Json>, String> {
    stat_entries(value)?
        .map(|entry| {
            let (stat, per_quality, row) = entry?;
            Ok(json!({
                "stat": stat,
                "per_quality": per_quality,
                "stat_set_indexes": number_list(row.at(3))?,
            }))
        })
        .collect()
}

fn parts(value: &Value) -> Result<Vec<Json>, String> {
    optional_table(value)?
        .into_iter()
        .flat_map(Table::ipairs)
        .map(|value| {
            let part = value.table()?;
            let flags = part
                .entries()
                .filter_map(|(key, value)| match (key, value) {
                    (Key::Name(key), Value::Boolean(flag)) => Some((key, flag)),
                    _ => None,
                })
                .collect::<BTreeMap<_, _>>();
            Ok(json!({"name": part.get("name").text()?, "flags": flags}))
        })
        .collect()
}
