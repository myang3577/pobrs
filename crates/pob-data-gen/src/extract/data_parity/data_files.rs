//! Compares the tables that replace upstream `Data/*.lua` files with upstream's files, one row per
//! value that the exports read.

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde_json::{Map, Value};

use super::mods::compare_rows;
use super::{DataParityReport, check_table_parity};
use crate::extract::pins::ExtractedTable;

type Rows = BTreeMap<String, Value>;

pub(in crate::extract) fn check_data_file_parity(
    game: Game,
    table: ExtractedTable,
    [extracted, upstream]: [Value; 2],
    ledger_root: &Path,
    repository: &Path,
) -> Result<DataParityReport, String> {
    let extracted = table_rows(game, table, extracted)?;
    let upstream = table_rows(game, table, upstream)?;
    check_table_parity(
        game,
        table,
        [extracted.len(), upstream.len()],
        compare_rows(&extracted, &upstream),
        ledger_root,
        Some(repository),
    )
}

/// Splits a table into rows with stable IDs `<game>/<table>/<key>...`.
fn table_rows(game: Game, table: ExtractedTable, value: Value) -> Result<Rows, String> {
    let mut rows = TableRows {
        prefix: format!("{game}/{}", table.as_str()),
        what: table.as_str(),
        rows: Rows::new(),
    };
    match table {
        ExtractedTable::Misc => rows.misc(value)?,
        ExtractedTable::CurrencyNames
        | ExtractedTable::CharmEmpowerments
        | ExtractedTable::Affinities => {
            for (key, value) in rows.object(value)? {
                rows.add(&[&key], value);
            }
        }
        ExtractedTable::CharacterMeleeSkills
        | ExtractedTable::CharacterSkillDisplayMods
        | ExtractedTable::StatLookups => {
            for (outer, inner) in rows.object(value)? {
                for (key, value) in rows.object(inner)? {
                    rows.add(&[&outer, &key], value);
                }
            }
        }
        ExtractedTable::MasterMods => {
            for (index, value) in rows.array(value)?.into_iter().enumerate() {
                rows.add(&[&(index + 1).to_string()], value);
            }
        }
        ExtractedTable::Runes => rows.runes(value)?,
        ExtractedTable::Pantheons => rows.pantheons(value)?,
        ExtractedTable::Viscera => {
            let mut names = Names::default();
            for item in rows.array(value)? {
                let text = item.as_str().ok_or("Viscera item is not text")?;
                let title = names.unique(text.lines().next().unwrap_or(""));
                rows.add(&[&title], item);
            }
        }
        _ => {
            return Err(format!("{} is not a data file table", rows.what));
        }
    }
    Ok(rows.rows)
}

struct TableRows {
    prefix: String,
    what: &'static str,
    rows: Rows,
}

impl TableRows {
    fn add(&mut self, keys: &[&str], value: Value) {
        let mut id = self.prefix.clone();
        for key in keys {
            id.push('/');
            id.extend(key.chars().flat_map(char::escape_debug));
        }
        // The row comparison compares objects field by field.
        let value = match normalize_numbers(value) {
            Value::Object(map) => Value::Object(map),
            other => Value::Object(Map::from_iter([("value".to_owned(), other)])),
        };
        self.rows.insert(id, value);
    }

    /// One row per element of a per-level table, per constant, and per other value.
    fn misc(&mut self, value: Value) -> Result<(), String> {
        for (key, value) in self.object(value)? {
            match value {
                Value::Array(items) => {
                    for (index, item) in items.into_iter().enumerate() {
                        self.add(&[&key, &(index + 1).to_string()], item);
                    }
                }
                Value::Object(map) => {
                    for (name, item) in map {
                        self.add(&[&key, &name], item);
                    }
                }
                other => self.add(&[&key], other),
            }
        }
        Ok(())
    }

    /// One row per rune slot and one for its bonded lines, and one per rune with the order of
    /// its slots, which is the order of their lines on an item. The lines and their `statOrder`
    /// are in the fields of upstream modifiers, so the stat order rule of modifiers applies.
    fn runes(&mut self, value: Value) -> Result<(), String> {
        let mut names = Names::default();
        for rune in self.array(value)? {
            let mut rune = self.object(rune)?;
            let name = names.unique(rune.get("name").and_then(Value::as_str).unwrap_or(""));
            let mut order = Vec::new();
            for slot in self.array(rune.remove("slots").unwrap_or_default())? {
                let mut slot = self.object(slot)?;
                let slot_type = slot.remove("slot").unwrap_or_default();
                let slot_type = slot_type.as_str().unwrap_or("").to_owned();
                order.push(Value::from(slot_type.clone()));
                let bonded = Map::from_iter([
                    (
                        "lines".to_owned(),
                        slot.remove("bonded").unwrap_or_default(),
                    ),
                    (
                        "statOrder".to_owned(),
                        slot.remove("bonded_stat_order").unwrap_or_default(),
                    ),
                ]);
                if let Some(stat_order) = slot.remove("stat_order") {
                    slot.insert("statOrder".to_owned(), stat_order);
                }
                self.add(&[&name, &slot_type], Value::Object(slot));
                self.add(&[&name, &slot_type, "bonded"], Value::Object(bonded));
            }
            let order = Map::from_iter([("slots".to_owned(), order.into())]);
            self.add(&[&name], Value::Object(order));
        }
        Ok(())
    }

    /// One row per god with its kind, and one per soul with its name and lines, by god ID and
    /// soul position. The order of the gods does not matter: upstream keeps them in a Lua table.
    fn pantheons(&mut self, value: Value) -> Result<(), String> {
        for god in self.array(value)? {
            let mut god = self.object(god)?;
            let id = god.remove("id").unwrap_or_default();
            let id = id.as_str().ok_or("a pantheon god has no id")?.to_owned();
            for (index, soul) in self
                .array(god.remove("souls").unwrap_or_default())?
                .into_iter()
                .enumerate()
            {
                self.add(&[&id, &(index + 1).to_string()], soul);
            }
            self.add(&[&id], Value::Object(god));
        }
        Ok(())
    }

    fn object(&self, value: Value) -> Result<Map<String, Value>, String> {
        match value {
            Value::Object(map) => Ok(map),
            // Upstream's JSON encoder writes an empty Lua table as an array.
            Value::Array(items) if items.is_empty() => Ok(Map::new()),
            other => Err(format!("{}: expected an object, found {other}", self.what)),
        }
    }

    fn array(&self, value: Value) -> Result<Vec<Value>, String> {
        match value {
            Value::Array(items) => Ok(items),
            Value::Object(map) if map.is_empty() => Ok(Vec::new()),
            other => Err(format!("{}: expected an array, found {other}", self.what)),
        }
    }
}

/// Gives a repeated name the suffix ` [<n>]`, from 2.
#[derive(Default)]
struct Names(BTreeMap<String, usize>);

impl Names {
    fn unique(&mut self, name: &str) -> String {
        let count = self.0.entry(name.to_owned()).or_default();
        *count += 1;
        if *count == 1 {
            name.to_owned()
        } else {
            format!("{name} [{count}]")
        }
    }
}

/// Makes every number a float, so that `5` and `5.0` compare equal.
fn normalize_numbers(value: Value) -> Value {
    match value {
        Value::Number(number) => number.as_f64().map_or(Value::Number(number), Value::from),
        Value::Array(items) => Value::Array(items.into_iter().map(normalize_numbers).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, value)| (key, normalize_numbers(value)))
                .collect(),
        ),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn keys_rows_by_table_entry() -> Result<(), String> {
        let misc = table_rows(
            Game::Poe1,
            ExtractedTable::Misc,
            json!({"monsterLifeTable": [15, 17], "gameConstants": {"A": 1.5}, "bonus": 3}),
        )?;
        assert_eq!(
            misc.keys().collect::<Vec<_>>(),
            [
                "poe1/misc/bonus",
                "poe1/misc/gameConstants/A",
                "poe1/misc/monsterLifeTable/1",
                "poe1/misc/monsterLifeTable/2",
            ]
        );
        assert_eq!(misc["poe1/misc/bonus"], json!({"value": 3.0}));

        let runes = table_rows(
            Game::Poe2,
            ExtractedTable::Runes,
            json!([
                {
                    "name": "Desert Rune",
                    "base_id": "",
                    "slots": [{"slot": "weapon", "lines": ["a"], "stat_order": [7], "bonded": []}],
                },
                {"name": "Desert Rune", "base_id": "", "slots": []},
            ]),
        )?;
        let rows = [
            ("Desert Rune", json!({"slots": ["weapon"]})),
            (
                "Desert Rune/weapon",
                json!({"lines": ["a"], "statOrder": [7.0]}),
            ),
            (
                "Desert Rune/weapon/bonded",
                json!({"lines": [], "statOrder": null}),
            ),
            ("Desert Rune [2]", json!({"slots": []})),
        ];
        assert_eq!(
            runes,
            rows.into_iter()
                .map(|(id, row)| (format!("poe2/runes/{id}"), row))
                .collect::<Rows>()
        );

        let lookups = table_rows(
            Game::Poe2,
            ExtractedTable::StatLookups,
            json!({"mages_legacy_index": {"1": "Amethyst", "2": "Ruby"}}),
        )?;
        assert_eq!(
            lookups["poe2/stat_lookups/mages_legacy_index/2"],
            json!({"value": "Ruby"})
        );
        assert_eq!(lookups.len(), 2);
        Ok(())
    }

    #[test]
    fn keys_pantheon_rows_by_god_and_soul() -> Result<(), String> {
        let god = |souls| json!({"id": "Yugul", "major": false, "souls": souls});
        let rows = table_rows(
            Game::Poe1,
            ExtractedTable::Pantheons,
            json!([god(json!([{"name": "Soul of Yugul", "lines": ["a", "b"]}]))]),
        )?;
        assert_eq!(
            rows,
            Rows::from([
                ("poe1/pantheons/Yugul".to_owned(), json!({"major": false})),
                (
                    "poe1/pantheons/Yugul/1".to_owned(),
                    json!({"name": "Soul of Yugul", "lines": ["a", "b"]}),
                ),
            ])
        );
        Ok(())
    }

    #[test]
    fn empty_lua_tables_match_empty_objects() -> Result<(), String> {
        let extracted = table_rows(Game::Poe2, ExtractedTable::CurrencyNames, json!({}))?;
        let upstream = table_rows(Game::Poe2, ExtractedTable::CurrencyNames, json!([]))?;
        assert_eq!(extracted, upstream);
        Ok(())
    }
}
