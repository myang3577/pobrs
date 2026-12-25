//! The modifier lines and skill stats that a patch adds and that the engine does not support.
//! The parity corpus cannot find them, because its cases come from upstream's data.

use std::collections::{BTreeMap, BTreeSet};

use pob_build::GameModParser;
use serde_json::Value;

use super::Unsupported;
use super::tables::Files;
use crate::matrix::{is_parsed, item_line};

/// Tables whose texts are all modifier lines.
const TEXT_TABLES: [(&str, &str); 3] = [
    ("data", "charm_empowerments"),
    ("data", "enchantments"),
    ("tree", "mastery_effects"),
];
/// Tables with modifier lines in one of [`LINE_FIELDS`].
const ROW_TABLES: [(&str, &str); 7] = [
    ("data", "affinities"),
    ("data", "bases"),
    ("data", "foulborn"),
    ("data", "item_affixes"),
    ("data", "runes"),
    ("data", "tattoos"),
    ("tree", "nodes"),
];
/// The fields that hold modifier lines, at any depth of a row.
const LINE_FIELDS: [&str; 5] = ["bonded", "implicit", "lines", "mutated", "stats"];

/// The lines that only `new` has, and those of them that the engine does not parse.
pub(super) fn unparsed_lines(old: &Files, new: &Files, parser: &GameModParser) -> Unsupported {
    let old = modifier_lines(old);
    let added: Vec<String> = modifier_lines(new).difference(&old).cloned().collect();
    Unsupported {
        new: added.len(),
        items: added
            .into_iter()
            .filter(|line| !is_parsed(parser, &lowest_roll(line)))
            .collect(),
    }
}

fn modifier_lines(files: &Files) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (file, table) in TEXT_TABLES {
        add_texts(files.table(file, table), &mut out);
    }
    for (file, table) in ROW_TABLES {
        add_line_fields(files.table(file, table), &mut out);
    }
    let uniques = files.table("data", "uniques").as_array();
    for unique in uniques.into_iter().flatten() {
        let text = unique["raw"].as_str().unwrap_or_default();
        // The lines before `Implicits: <count>` are the name, the base, and the requirements.
        let lines = text
            .lines()
            .skip_while(|line| !line.starts_with("Implicits: "));
        for line in lines.skip(1).filter_map(|line| item_line(line, None)) {
            out.insert(line.to_owned());
        }
    }
    out
}

/// Adds the lines of the [`LINE_FIELDS`] in `value`.
fn add_line_fields(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| add_line_fields(item, out)),
        Value::Object(map) => {
            for (key, value) in map {
                if LINE_FIELDS.contains(&key.as_str()) {
                    add_texts(value, out);
                } else {
                    add_line_fields(value, out);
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

/// Replaces each range such as `(10-20)` with its first value. The parser reads rolled lines.
fn lowest_roll(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some((before, after)) = rest.split_once('(') {
        out.push_str(before);
        let range = after.split_once(')').and_then(|(range, after)| {
            // The first character can be the sign of the first value.
            let dash = range.char_indices().skip(1).find(|(_, c)| *c == '-')?.0;
            let (low, high) = (&range[..dash], &range[dash + 1..]);
            (low.parse::<f64>().is_ok() && high.parse::<f64>().is_ok()).then_some((low, after))
        });
        if let Some((low, after)) = range {
            out.push_str(low);
            rest = after;
        } else {
            out.push('(');
            rest = after;
        }
    }
    out + rest
}

/// The skill stats that only `new` has, and those of them that have no mapping, with the skills
/// that use them.
pub(super) fn unmapped_stats(old: &Files, new: &Files) -> Unsupported {
    let old = skill_stats(old);
    let mut added = skill_stats(new);
    added.retain(|stat, _| !old.contains_key(stat));
    Unsupported {
        new: added.len(),
        items: added
            .into_iter()
            .filter(|(_, unmapped_in)| !unmapped_in.is_empty())
            .map(|(stat, unmapped_in)| {
                let skills: Vec<&str> = unmapped_in.into_iter().collect();
                format!("`{stat}`: {}", skills.join(", "))
            })
            .collect(),
    }
}

/// The stats of all skills. Each has the skills with a stat set that does not map it.
fn skill_stats(files: &Files) -> BTreeMap<&str, BTreeSet<&str>> {
    let shared = files.table("constants", "skill_stat_map");
    let mut out: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let skills = files.table("data", "skills").as_array();
    for skill in skills.into_iter().flatten() {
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
                let entry = out.entry(stat).or_default();
                if set["stat_map"].get(stat).is_none() && shared.get(stat).is_none() {
                    entry.extend(skill["id"].as_str());
                }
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

    use super::{Files, GameModParser, lowest_roll, unmapped_stats, unparsed_lines};

    #[test]
    fn ranges_become_their_first_value() {
        for (line, expected) in [
            ("(10-20)% increased Damage", "10% increased Damage"),
            ("Adds (1.5-2) to (3-4) Damage", "Adds 1.5 to 3 Damage"),
            ("(-30--10)% to Fire Resistance", "-30% to Fire Resistance"),
            (
                "Socketed (Red-Blue) Gems (rare)",
                "Socketed (Red-Blue) Gems (rare)",
            ),
        ] {
            assert_eq!(lowest_roll(line), expected);
        }
    }

    #[test]
    fn only_new_lines_are_checked() {
        let files = |affixes: &[&str], unique: &str| {
            Files::from_values(BTreeMap::from([(
                "data",
                json!({
                    "item_affixes": [{"id": "A", "lines": affixes}],
                    "uniques": [{"name": "U", "raw": unique}],
                }),
            )]))
        };
        let old = files(&["Old text that nothing parses"], "U\nRing\nImplicits: 0\n");
        let new = files(
            &[
                "Old text that nothing parses",
                "(10-20)% increased Attack Speed",
            ],
            "U\nRing\nRequires Level 5\nImplicits: 0\n{variant:2}{tags:life}New text\n",
        );
        let report = unparsed_lines(&old, &new, &GameModParser::empty(Game::Poe2));
        assert_eq!(report.new, 2);
        assert_eq!(report.items, ["New text"]);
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
}
