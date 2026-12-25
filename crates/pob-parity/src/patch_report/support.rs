//! The modifier lines and skill stats that a patch adds and that the engine does not support.
//! The parity corpus cannot find them, because its cases come from upstream's data.

use std::collections::{BTreeMap, BTreeSet};

use pob_build::GameModParser;
use pob_core::mod_scalability::Roll;
use pob_data_gen::game_data::GameDataBundle;
use serde_json::Value;

use super::Unsupported;
use super::tables::Files;

/// The tables with modifier lines, and the fields that hold the lines at any depth of a row. A
/// table without fields has only modifier lines.
const LINE_TABLES: [(&str, &str, &[&str]); 16] = [
    ("data", "affinities", &["lines"]),
    ("data", "bases", &["buff", "implicit"]),
    ("data", "charm_empowerments", &[]),
    ("data", "cluster_jewels", &["enchant", "stats"]),
    ("data", "crucible", &["lines"]),
    ("data", "enchantments", &[]),
    ("data", "foulborn", &["mutated"]),
    ("data", "item_affixes", &["lines"]),
    ("data", "legion", &["stat_lines"]),
    ("data", "pantheons", &["lines"]),
    ("data", "runes", &["bonded", "lines"]),
    ("data", "tattoos", &["stats"]),
    ("data", "vestigial_mods", &["lines"]),
    ("tree", "attribute_options", &["stats"]),
    ("tree", "mastery_effects", &[]),
    ("tree", "nodes", &["stats"]),
];

/// The lines that only `new` has, and those of them that the engine does not parse.
pub(super) fn unparsed_lines(
    old: &Files,
    new: &Files,
    parser: &GameModParser,
    data: &GameDataBundle,
) -> Unsupported {
    let old = modifier_lines(old, parser);
    let added: Vec<String> = modifier_lines(new, parser)
        .difference(&old)
        .cloned()
        .collect();
    Unsupported {
        new: added.len(),
        items: added
            .into_iter()
            .filter(|line| !is_parsed(line, parser, data))
            .collect(),
    }
}

/// Whether the engine reads the lowest roll of an item or passive line in full.
fn is_parsed(line: &str, parser: &GameModParser, data: &GameDataBundle) -> bool {
    match parser {
        GameModParser::Poe1(parser) => {
            let line = pob_poe1::item::apply_range(line, Roll::One(0.0), 1.0, None);
            parser.parse_cached(&line).is_complete()
        }
        // The engine reads these lines outside the modifier parser.
        GameModParser::Poe2(_) if line.starts_with("Grants Skill: ") => true,
        GameModParser::Poe2(parser) => {
            let line = pob_poe2::item::apply_range(line, 0.0, 1.0);
            parser.parse_item_line(&line, data).is_complete()
        }
    }
}

fn modifier_lines(files: &Files, parser: &GameModParser) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (file, table, fields) in LINE_TABLES {
        let table = files.table(file, table);
        if fields.is_empty() {
            add_texts(table, &mut out);
        } else {
            add_line_fields(table, fields, &mut out);
        }
    }
    let uniques = files.table("data", "uniques").as_array();
    for unique in uniques.into_iter().flatten() {
        add_item_lines(unique["raw"].as_str().unwrap_or_default(), parser, &mut out);
    }
    out
}

/// Adds the modifier lines of all variants of an item text.
fn add_item_lines(text: &str, parser: &GameModParser, out: &mut BTreeSet<String>) {
    match parser {
        GameModParser::Poe1(parser) => {
            let item = pob_poe1::item::ParsedItem::parse(text, parser);
            let lines = [
                item.implicit_mods,
                item.enchants,
                item.explicit_mods,
                item.scourge_mods,
                item.crucible_mods,
            ];
            out.extend(lines.into_iter().flatten().map(|line| line.text));
        }
        GameModParser::Poe2(parser) => {
            let item = pob_poe2::item::parse_item(text, parser);
            let lines = [
                item.enchant_lines,
                item.rune_lines,
                item.implicit_lines,
                item.explicit_lines,
            ];
            out.extend(lines.into_iter().flatten().map(|line| line.line));
        }
    }
}

/// Adds the lines of the `fields` in `value`.
fn add_line_fields(value: &Value, fields: &[&str], out: &mut BTreeSet<String>) {
    match value {
        Value::Array(items) => {
            for item in items {
                add_line_fields(item, fields, out);
            }
        }
        Value::Object(map) => {
            for (key, value) in map {
                if fields.contains(&key.as_str()) {
                    add_texts(value, out);
                } else {
                    add_line_fields(value, fields, out);
                }
            }
        }
        _ => {}
    }
}

/// Adds each line of each text in `value`.
fn add_texts(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::String(text) => out.extend(text.lines().map(str::to_owned)),
        Value::Array(items) => items.iter().for_each(|item| add_texts(item, out)),
        Value::Object(map) => map.values().for_each(|item| add_texts(item, out)),
        _ => {}
    }
}

/// The stats that a skill of `new` has and did not have in `old`, and those of them that have no
/// mapping, with the skills.
pub(super) fn unmapped_stats(old: &Files, new: &Files) -> Unsupported {
    let old = skill_stats(old);
    let mut added: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for ((stat, skill), mapped) in skill_stats(new) {
        if !old.contains_key(&(stat, skill)) {
            let unmapped_in = added.entry(stat).or_default();
            unmapped_in.extend((!mapped).then_some(skill));
        }
    }
    Unsupported {
        new: added.len(),
        items: added
            .into_iter()
            .filter(|(_, unmapped_in)| !unmapped_in.is_empty())
            .map(|(stat, unmapped_in)| format!("`{stat}`: {}", unmapped_in.join(", ")))
            .collect(),
    }
}

/// The stats of all skills by stat and skill, and whether each stat set of the skill maps the stat.
fn skill_stats(files: &Files) -> BTreeMap<(&str, &str), bool> {
    let shared = files.table("constants", "skill_stat_map");
    let mut out = BTreeMap::new();
    let skills = files.table("data", "skills").as_array();
    for skill in skills.into_iter().flatten() {
        let id = skill["id"].as_str().unwrap_or_default();
        let quality = list(&skill["quality_stats"])
            .iter()
            .chain(list(&skill["alt_quality_stats"]));
        let quality: Vec<&str> = quality.filter_map(|row| row["stat"].as_str()).collect();
        for set in list(&skill["stat_sets"]) {
            let constant = list(&set["constant_stats"]).iter();
            let stats = list(&set["stat_keys"])
                .iter()
                .filter_map(Value::as_str)
                .chain(constant.filter_map(|row| row["key"].as_str()))
                .chain(quality.iter().copied());
            for stat in stats {
                let mapped = set["stat_map"].get(stat).is_some() || shared.get(stat).is_some();
                *out.entry((stat, id)).or_insert(true) &= mapped;
            }
        }
    }
    out
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or_default(Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pob_core::Game;
    use serde_json::json;

    use super::{
        Files, GameDataBundle, GameModParser, Unsupported, unmapped_stats, unparsed_lines,
    };

    fn bundle(game: &str) -> Result<GameDataBundle, serde_json::Error> {
        serde_json::from_value(pob_fixtures::complete_game_data(
            json!({"game": game, "upstream_commit": "t", "bases": []}),
        ))
    }

    fn uniques(raws: &[&str]) -> Files {
        let uniques: Vec<_> = raws.iter().map(|raw| json!({"raw": raw})).collect();
        Files::from_values(BTreeMap::from([("data", json!({"uniques": uniques}))]))
    }

    /// The unsupported lines of a new unique with the text `raw`.
    fn new_unique(game: Game, raw: &str) -> Result<Unsupported, serde_json::Error> {
        Ok(unparsed_lines(
            &uniques(&[]),
            &uniques(&[raw]),
            &GameModParser::empty(game),
            &bundle(&game.to_string())?,
        ))
    }

    #[test]
    fn unique_without_an_implicit_count_has_its_lines() -> Result<(), serde_json::Error> {
        let raw = "Rarity: UNIQUE\nNew\nRuby Ring\nSource: Drops from a boss\nVariant: Old\n\
                   Variant: Current\nRequires Level 5\n{variant:1}First text\n\
                   {variant:2}{tags:life}Second text\n";
        for game in [Game::Poe1, Game::Poe2] {
            let report = new_unique(game, raw)?;
            assert_eq!(report.items, ["First text", "Second text"], "{game}");
        }
        Ok(())
    }

    #[test]
    fn a_range_with_a_negative_low_value_parses() -> Result<(), serde_json::Error> {
        let raw = "Rarity: UNIQUE\nNew\nRuby Ring\nImplicits: 0\n+(-30-30)% to Fire Resistance\n\
                   (-25-25)% reduced Attack Speed\n";
        for game in [Game::Poe1, Game::Poe2] {
            let report = new_unique(game, raw)?;
            assert_eq!(report.new, 2);
            assert!(report.items.is_empty(), "{:?}", report.items);
        }
        Ok(())
    }

    #[test]
    fn only_new_lines_are_checked() -> Result<(), serde_json::Error> {
        let files = |affixes: &[&str], unique: &str| {
            Files::from_values(BTreeMap::from([(
                "data",
                json!({
                    "item_affixes": [{"id": "A", "lines": affixes}],
                    "uniques": [{"name": "U", "raw": unique}],
                }),
            )]))
        };
        let old = files(
            &["Old text that nothing parses"],
            "Rarity: UNIQUE\nU\nRuby Ring\nImplicits: 0\n",
        );
        let new = files(
            &[
                "Old text that nothing parses",
                "(10-20)% increased Attack Speed",
            ],
            "Rarity: UNIQUE\nU\nRuby Ring\nRequires Level 5\nImplicits: 0\n{variant:2}{tags:life}New text\n",
        );
        let report = unparsed_lines(
            &old,
            &new,
            &GameModParser::empty(Game::Poe2),
            &bundle("poe2")?,
        );
        assert_eq!(report.new, 2);
        assert_eq!(report.items, ["New text"]);
        Ok(())
    }

    #[test]
    fn a_stat_is_mapped_by_its_set_or_by_the_shared_map() {
        let files = |stats: &[&str]| {
            Files::from_values(BTreeMap::from([
                ("constants", json!({"skill_stat_map": {"shared": {}}})),
                (
                    "data",
                    json!({"skills": [{
                        "id": "Arc",
                        "quality_stats": [{"stat": stats[0]}],
                        "stat_sets": [{"stat_keys": stats, "constant_stats": [{"key": stats[0]}],
                            "stat_map": {"own": {}}}],
                    }]}),
                ),
            ]))
        };
        let report = unmapped_stats(
            &files(&["known"]),
            &files(&["known", "own", "shared", "new"]),
        );
        assert_eq!(report.new, 3);
        assert_eq!(report.items, ["`new`: Arc"]);
    }

    #[test]
    fn a_new_skill_with_an_old_stat_is_listed() {
        let files = |ids: &[&str]| {
            let skills: Vec<_> = ids
                .iter()
                .map(|id| json!({"id": id, "stat_sets": [{"stat_keys": ["old"]}]}))
                .collect();
            Files::from_values(BTreeMap::from([("data", json!({"skills": skills}))]))
        };
        let report = unmapped_stats(&files(&["Arc"]), &files(&["Arc", "Spark"]));
        assert_eq!(report.items, ["`old`: Spark"]);
    }
}
