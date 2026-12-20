//! Encode extracted skill tables in the game bundle format.

mod gems;
mod levels;
mod modifiers;
mod skill;
mod stat_set;

use std::collections::BTreeMap;

use pob_core::Game;
use serde::Serialize;
use serde_json::Value as Json;

use super::gem_list::ExtractedGem;
use super::rules::GlobalTables;
use super::syntax::{Key, Table, Value, integer};
use crate::game_data::GemDef;

#[derive(Serialize)]
pub(super) struct EncodedSkills {
    pub(super) gems: Vec<GemDef>,
    pub(super) skills: Vec<Json>,
    pub(super) skill_icons: BTreeMap<String, String>,
}

pub(super) fn encode(
    game: Game,
    globals: &GlobalTables,
    gems: BTreeMap<String, ExtractedGem>,
    mut skills: BTreeMap<String, Table>,
) -> Result<EncodedSkills, String> {
    let gems = gems::encode(game, gems, &mut skills)?;
    let encoder = Encoder {
        game,
        type_names: globals.skill_type_names()?,
    };
    let mut skill_icons = BTreeMap::new();
    let mut granted_effects = Vec::with_capacity(skills.len());
    for (id, table) in skills {
        if game == Game::Poe2
            && let Ok(icon) = table.get("icon").text()
            && !icon.is_empty()
        {
            skill_icons.insert(id.clone(), icon.to_owned());
        }
        granted_effects.push(
            encoder
                .skill(&id, &table)
                .map_err(|err| format!("skill {id}: {err}"))?,
        );
    }
    Ok(EncodedSkills {
        gems,
        skills: granted_effects,
        skill_icons,
    })
}

struct Encoder<'a> {
    game: Game,
    type_names: BTreeMap<i64, &'a str>,
}

impl Encoder<'_> {
    fn type_name(&self, index: i64) -> Result<&str, String> {
        self.type_names
            .get(&index)
            .copied()
            .ok_or_else(|| format!("unknown SkillType {index}"))
    }

    fn type_list(&self, value: &Value) -> Result<Vec<&str>, String> {
        optional_table(value)?
            .into_iter()
            .flat_map(Table::ipairs)
            .map(|value| self.type_name(integer(value.number()?)?))
            .collect()
    }

    fn type_set(&self, value: &Value) -> Result<Vec<&str>, String> {
        let mut names = Vec::new();
        for (key, value) in optional_table(value)?.into_iter().flat_map(Table::entries) {
            if enabled(value) {
                let Key::Index(index) = key else {
                    return Err(format!("expected numeric SkillType, got {key:?}"));
                };
                names.push(self.type_name(*index)?);
            }
        }
        names.sort_unstable();
        Ok(names)
    }
}

fn optional<T>(
    value: &Value,
    read: impl FnOnce(&Value) -> Result<T, String>,
) -> Result<Option<T>, String> {
    if value.is_nil() {
        Ok(None)
    } else {
        read(value).map(Some)
    }
}

fn optional_table(value: &Value) -> Result<Option<&Table>, String> {
    if value.is_nil() {
        Ok(None)
    } else {
        value.table().map(Some)
    }
}

fn text(value: &Value) -> Result<Option<&str>, String> {
    if value.is_nil() {
        Ok(None)
    } else {
        value.text().map(Some)
    }
}

fn number(value: &Value) -> Result<Option<f64>, String> {
    optional(value, Value::number)
}

fn enabled(value: &Value) -> bool {
    matches!(value, Value::Boolean(true))
}

fn truthy(value: &Value) -> bool {
    !matches!(value, Value::Nil | Value::Boolean(false))
}

fn fallback<'a>(preferred: &'a Value, other: &'a Value) -> &'a Value {
    if truthy(preferred) { preferred } else { other }
}

fn stat_entries(
    value: &Value,
) -> Result<impl Iterator<Item = Result<(&str, f64, &Table), String>>, String> {
    Ok(optional_table(value)?
        .into_iter()
        .flat_map(Table::ipairs)
        .map(|value| {
            let row = value.table()?;
            Ok((row.at(1).text()?, row.at(2).number()?, row))
        }))
}

fn string_list(value: &Value) -> Result<Vec<&str>, String> {
    optional_table(value)?
        .into_iter()
        .flat_map(Table::ipairs)
        .map(Value::text)
        .collect()
}

fn true_keys(value: &Value) -> Result<Vec<&str>, String> {
    optional_table(value)?
        .into_iter()
        .flat_map(Table::entries)
        .filter(|(_, value)| enabled(value))
        .map(|(key, _)| name_key(key))
        .collect()
}

fn name_key(key: &Key) -> Result<&str, String> {
    match key {
        Key::Name(name) => Ok(name),
        Key::Index(index) => Err(format!("expected a string key, got {index}")),
    }
}
