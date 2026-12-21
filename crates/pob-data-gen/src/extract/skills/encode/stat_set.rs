//! Common stat set fields and the `PoE` 1 single-set convention.

use pob_core::Game;
use serde_json::{Value as Json, json};

use super::super::syntax::{Table, Value};
use super::levels::{rows, stat_level};
use super::{
    Encoder, fallback, number, optional_table, stat_entries, string_list, text, true_keys,
};

impl Encoder<'_> {
    pub(super) fn stat_sets(&self, skill: &Table) -> Result<Vec<Json>, String> {
        match optional_table(skill.get("statSets"))? {
            Some(sets) => sets
                .ipairs()
                .map(|set| self.stat_set(set.table()?, skill, true))
                .collect(),
            None if self.game == Game::Poe1 => Ok(vec![self.stat_set(skill, skill, false)?]),
            None => Ok(Vec::new()),
        }
    }

    fn stat_set(&self, set: &Table, skill: &Table, nested: bool) -> Result<Json, String> {
        let flags = fallback(set.get("baseFlags"), skill.get("baseFlags"));
        let inherited = |key| number(fallback(set.get(key), skill.get(key)));
        let stats = set.get("stats");
        let stat_keys = string_list(stats)?;
        // A stat key list is dense. Its length bounds reads from sparse level rows.
        let stat_count = i64::try_from(stat_keys.len()).map_err(|err| err.to_string())?;
        if optional_table(stats)?.is_some_and(|stats| stats.last_index() != stat_count) {
            return Err("sparse stat key list".to_owned());
        }
        let levels = rows(set.get("levels"))?
            .map(|entry| {
                let (level, row) = entry?;
                stat_level(level, row, stat_count)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut scope = text(set.get("statDescriptionScope"))?;
        if self.game == Game::Poe2 {
            scope = scope.map(|name| {
                name.strip_prefix("specific_skill_stat_descriptions/")
                    .unwrap_or(name)
            });
        }
        let mut result = json!({
            "label": text(set.get("label"))?,
            "stat_description_scope": scope,
            "base_effectiveness": inherited("baseEffectiveness")?,
            "incremental_effectiveness": inherited("incrementalEffectiveness")?,
            "damage_incremental_effectiveness": inherited("damageIncrementalEffectiveness")?,
            "base_flags": true_keys(flags)?,
            "stat_keys": stat_keys,
            "constant_stats": constant_stats(set.get("constantStats"))?,
            "levels": levels,
            "stat_map": self.stat_map(set.get("statMap"))?,
        });
        if matches!(
            optional_table(flags)?.map(|table| table.get("hit")),
            Some(Value::Boolean(false))
        ) {
            result["cannot_hit"] = json!(true);
        }
        if nested {
            if let Some(message) = text(set.get("infoMessage"))? {
                result["info_message"] = json!(message);
            }
            self.add_base_mods(&mut result, set)?;
        }
        Ok(result)
    }
}

fn constant_stats(value: &Value) -> Result<Vec<Json>, String> {
    stat_entries(value)?
        .map(|entry| {
            let (key, value, _) = entry?;
            Ok(json!({"key": key, "value": value}))
        })
        .collect()
}
