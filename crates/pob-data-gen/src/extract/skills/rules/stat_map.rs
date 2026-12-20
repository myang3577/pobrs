//! `skill_stat_map.json`: the global stat map of upstream `Data/SkillStatMap.lua`, in the shape
//! of the `skill_stat_map` key of `constants-<game>.json`.

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::Game;
use serde::Deserialize;
use serde_json::value::RawValue;
use serde_json::{Value, json};

use super::stat_entries::{validate_entry, validate_shape};
use super::unique_json::UniqueObject;
use super::{GlobalTables, read_rule_file, read_text};
use crate::assets::export::replace_file_atomic;
use crate::constants::SkillStatMapping;

/// The key of the stat map in a constants file.
const KEY: &str = "skill_stat_map";

/// A stat map of `data-src`, as compact JSON text.
pub(in crate::extract) struct StatMap {
    json: Box<RawValue>,
    stat_count: usize,
}

impl StatMap {
    /// Reads `data-src/<game>/skill_stat_map.json`. Its entries must read as stat mappings.
    pub(in crate::extract) fn read(data_src: &Path, game: Game) -> Result<Self, String> {
        let globals = GlobalTables::read(data_src, game)?;
        read_rule_file(data_src, game, "skill_stat_map.json", |text| {
            Self::parse(text, &globals)
        })
    }

    fn parse(text: &str, globals: &GlobalTables) -> Result<Self, String> {
        let UniqueObject(map) = serde_json::from_str(text).map_err(|err| err.to_string())?;
        for (id, entry) in &map {
            let validate = || {
                UniqueObject::check_nested(entry, 0)?;
                let value: Value =
                    serde_json::from_str(entry.get()).map_err(|err| err.to_string())?;
                validate_shape(&value)?;
                let entry = SkillStatMapping::deserialize(value).map_err(|err| err.to_string())?;
                validate_entry(id, &entry, globals)
            };
            validate().map_err(|err| format!("stat {id:?}: {err}"))?;
        }
        // The text keeps the numbers of the file. A parse to `f64` and back can change the last
        // digit of a number.
        let json = RawValue::from_string(compact(text)).map_err(|err| err.to_string())?;
        Ok(Self {
            json,
            stat_count: map.len(),
        })
    }

    /// The stat map as a JSON value.
    pub(in crate::extract::skills) fn value(&self) -> Result<BTreeMap<String, Value>, String> {
        serde_json::from_str(self.json.get()).map_err(|err| err.to_string())
    }

    /// The stat map as typed [`SkillStatMapping`] entries.
    pub(in crate::extract) fn mappings(
        &self,
    ) -> Result<BTreeMap<String, SkillStatMapping>, String> {
        serde_json::from_str(self.json.get()).map_err(|err| err.to_string())
    }
}

/// `text` without the whitespace between the JSON tokens.
fn compact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut in_string, mut escaped) = (false, false);
    for ch in text.chars() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
        } else if ch == '"' {
            in_string = true;
            out.push(ch);
        } else if !ch.is_ascii_whitespace() {
            out.push(ch);
        }
    }
    out
}

/// Writes the stat map of `data-src` into the constants file `constants_path` of `game`.
pub(in crate::extract::skills) fn merge(
    game: Game,
    data_src: &Path,
    constants_path: &Path,
) -> Result<Value, String> {
    let map = StatMap::read(data_src, game)?;
    let stat_count = map.stat_count;
    let text = merge_into(game, &read_text(constants_path)?, map)
        .map_err(|err| format!("{}: {err}", constants_path.display()))?;
    replace_file_atomic(constants_path, &text)?;
    Ok(json!({ "game": game, "skill_stat_count": stat_count }))
}

/// The constants file `constants` with the stat map `map`. The other values keep their text.
fn merge_into(game: Game, constants: &str, map: StatMap) -> Result<String, String> {
    let mut constants: BTreeMap<String, Box<RawValue>> =
        serde_json::from_str(constants).map_err(|err| format!("invalid constants: {err}"))?;
    let actual = constants
        .get("game")
        .and_then(|value| serde_json::from_str::<Game>(value.get()).ok());
    if actual != Some(game) {
        return Err(format!("has {actual:?} constants, not {game} constants"));
    }
    constants.insert(KEY.to_owned(), map.json);
    let mut text = serde_json::to_string(&constants).map_err(|err| err.to_string())?;
    text.push('\n');
    Ok(text)
}

#[cfg(test)]
mod tests {
    use pob_core::Game;
    use serde_json::json;

    use super::{GlobalTables, StatMap, compact, merge_into};

    fn parse(text: &str) -> Result<StatMap, String> {
        let globals = GlobalTables::parse(
            "[mod_flags]\nAttack = 1\n[keyword_flags]\nHit = 2\n[skill_types]\nArea = 1",
        )?;
        StatMap::parse(text, &globals)
    }

    const MAP: &str = r#"{"accuracy_rating": {"mods": [{"name": "Accuracy", "mod_type": "BASE",
        "value": null, "flags": 0, "keyword_flags": 0, "tags": []}], "groups": [],
        "div": 33.333333333333336, "mult": null, "value": null, "base": null,
        "skill_flag": "a \"b\" c"}}"#;

    #[test]
    fn the_stat_map_replaces_the_key_and_keeps_the_number_text() -> Result<(), String> {
        let text = merge_into(
            Game::Poe1,
            "{\"game\":\"poe1\",\"skill_stat_map\":{\"old\":{}},\n\"misc_constants\":{\"A\":\
             1.8181818181818181}}\n",
            parse(MAP)?,
        )?;
        assert!(text.contains(r#""misc_constants":{"A":1.8181818181818181}"#));
        assert!(text.contains(r#""div":33.333333333333336,"#));
        assert!(text.contains(r#""skill_flag":"a \"b\" c""#));
        let constants: serde_json::Value =
            serde_json::from_str(&text).map_err(|err| err.to_string())?;
        assert!(constants["skill_stat_map"].get("old").is_none());
        assert_eq!(
            constants["skill_stat_map"]["accuracy_rating"]["mods"][0]["name"],
            json!("Accuracy")
        );
        Ok(())
    }

    #[test]
    fn the_stat_map_merges_only_into_constants_of_its_game() -> Result<(), String> {
        assert!(merge_into(Game::Poe2, r#"{"game":"poe1"}"#, parse(MAP)?).is_err());
        Ok(())
    }

    #[test]
    fn a_stat_map_entry_must_read_as_a_stat_mapping() {
        assert!(parse(r#"{"accuracy_rating": {"mods": []}}"#).is_err());
        assert!(parse(r#"{"accuracy_rating": {"mods": [{"name": "A"}]}}"#).is_err());
    }

    #[test]
    fn invalid_stat_map_values_report_the_stat_id() -> Result<(), String> {
        let duplicate = r#"{"accuracy_rating":{},"accuracy_rating":{}}"#.to_owned();
        for (text, problem) in [
            (MAP.replace(r#""div":"#, r#""divv":"#), "divv"),
            (MAP.replace(r#""mult": null, "#, ""), "mult"),
            (MAP.replace(r#""flags": 0"#, r#""mod_flags": 0"#), "mod_flags"),
            (
                MAP.replace(
                    r#""groups": []"#,
                    r#""groups": [{"mods": [], "div": null, "mult": null, "value": null, "bias": 0}]"#,
                ),
                "group 0: unknown field",
            ),
            (
                MAP.replace(r#""div":"#, r#""div": null, "div":"#),
                "duplicate key",
            ),
            (
                MAP.replace(
                    r#""tags": []"#,
                    r#""tags": [{"type": "SkillType", "skillType": "Arera"}]"#,
                ),
                "unknown SkillType",
            ),
            (
                MAP.replace(
                    r#""tags": []"#,
                    r#""tags": [{"type": "SkillType", "skillTypeList": ["Area", "Arera"]}]"#,
                ),
                "unknown SkillType",
            ),
            (
                MAP.replace(
                    r#""tags": []"#,
                    r#""tags": [{"type": "SkillType", "skillType": "Area", "negg": true}]"#,
                ),
                "negg",
            ),
            (
                MAP.replace(
                    r#""tags": []"#,
                    r#""tags": [{"type": "Condition", "var": "First", "var": "Second"}]"#,
                ),
                "duplicate key",
            ),
            (
                MAP.replace(r#""flags": 0"#, r#""flags": 8"#),
                "unknown ModFlag bits",
            ),
            (
                MAP.replace(r#""keyword_flags": 0"#, r#""keyword_flags": 8"#),
                "unknown KeywordFlag bits",
            ),
            (
                MAP.replace("33.333333333333336", "0"),
                "div must be nonzero",
            ),
            (duplicate, "duplicate key"),
        ] {
            let error = parse(&text)
                .err()
                .ok_or_else(|| format!("accepted stat map {text}"))?;
            assert!(
                error.contains("accuracy_rating") && error.contains(problem),
                "{error}"
            );
        }
        Ok(())
    }

    #[test]
    fn compact_text_keeps_the_whitespace_of_strings() {
        assert_eq!(
            compact("{\n  \"a b\": [1, \"c \\\" d\"]\n}\n"),
            "{\"a b\":[1,\"c \\\" d\"]}"
        );
    }
}
