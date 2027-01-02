//! Compares the parser with the results of upstream for a sample of the lines of current game data.
//!
//! `upstream_sample.json` holds the result of `modLib.parseMod` for each line. Fields with the
//! value 0 are left out, and skill types are names.

use pob_core::mod_db::{Mod, ModTag, ModValue};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::shipped_parser;
use crate::calc::skill_type_id;

#[derive(Deserialize)]
struct Sample {
    line: String,
    mods: Vec<Value>,
}

/// Variants whose upstream tag has another name.
const TAG_NAMES: [(&str, &str); 5] = [
    ("ActorConditionList", "ActorCondition"),
    ("ConditionList", "Condition"),
    ("SkillTypeList", "SkillType"),
    ("SlotNameList", "SlotName"),
    ("StatSumThreshold", "StatThreshold"),
];

/// Tag fields whose upstream name is not the camel case of the name here.
const FIELD_NAMES: [(&str, &str); 4] = [
    ("skill_names", "skillNameList"),
    ("skill_types", "skillTypeList"),
    ("skill_parts", "skillPartList"),
    ("slot_names", "slotNameList"),
];

fn camel_case(name: &str) -> String {
    let mut words = name.split('_');
    let first = words.next().unwrap_or_default().to_owned();
    words.fold(first, |text, word| {
        text + &super::modifiers::capitalize(word)
    })
}

fn is_default(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => true,
        Value::Number(number) => number.as_f64() == Some(0.0),
        Value::String(text) => text.is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

/// The tag in the form of upstream.
fn tag_value(tag: &ModTag) -> Result<Value, serde_json::Error> {
    let (kind, fields) = match serde_json::to_value(tag)? {
        Value::String(kind) => (kind, Map::new()),
        Value::Object(variant) => match variant.into_iter().next() {
            Some((kind, Value::Object(fields))) => (kind, fields),
            other => return Ok(json!({ "unexpected": format!("{other:?}") })),
        },
        other => return Ok(other),
    };
    let name = TAG_NAMES
        .iter()
        .find(|(variant, _)| *variant == kind)
        .map_or(kind.as_str(), |(_, name)| name);
    let mut result = Map::from_iter([("type".to_owned(), json!(name))]);
    let fixed_threshold = fields.get("threshold_stat").is_none_or(Value::is_null);
    for (field, value) in fields {
        let threshold = field == "threshold" && fixed_threshold && !value.is_null();
        let one_slot = field == "scope" && value == "Slot";
        if one_slot || is_default(&value) && !threshold {
            continue;
        }
        let renamed = FIELD_NAMES.iter().find(|(old, _)| *old == field);
        let key = renamed.map_or_else(|| camel_case(&field), |(_, new)| (*new).to_owned());
        result.insert(key, value);
    }
    Ok(Value::Object(result))
}

fn value_value(value: &ModValue) -> Result<Value, serde_json::Error> {
    Ok(match value {
        ModValue::Number(number) => json!(number),
        ModValue::Bool(flag) => json!(flag),
        ModValue::Text(text) => match serde_json::from_str::<Mod>(text) {
            Ok(inner) => mod_value(&inner)?,
            Err(_) => json!(text),
        },
        ModValue::ListEntry(fields) => fields
            .iter()
            .map(|(key, field)| Ok((key.clone(), value_value(field)?)))
            .collect::<Result<Map<_, _>, serde_json::Error>>()?
            .into(),
    })
}

/// The modifier in the form of upstream.
fn mod_value(modifier: &Mod) -> Result<Value, serde_json::Error> {
    let tags = modifier.tags.iter().map(tag_value);
    let fields = [
        ("name", json!(modifier.name)),
        ("type", json!(modifier.mod_type)),
        ("value", value_value(&modifier.value)?),
        ("flags", json!(modifier.flags.bits())),
        ("keywordFlags", json!(modifier.keyword_flags.bits())),
        ("tags", tags.collect::<Result<Vec<_>, _>>()?.into()),
    ];
    let fields = fields
        .into_iter()
        .filter(|(key, value)| matches!(*key, "name" | "type" | "value") || !is_default(value));
    Ok(fields
        .map(|(key, value)| (key.to_owned(), value))
        .collect::<Map<_, _>>()
        .into())
}

/// Replaces the text of `value`, or of each text in a list.
fn replace_text(value: &mut Value, replace: impl Fn(&str) -> Value) {
    match value {
        Value::String(text) => *value = replace(text),
        Value::Array(items) => {
            for item in items {
                if let Some(text) = item.as_str() {
                    *item = replace(text);
                }
            }
        }
        _ => {}
    }
}

fn normalize_field(key: &str, value: &mut Value) {
    match key {
        "skillType" | "skillTypeList" => replace_text(value, |name| json!(skill_type_id(name))),
        "skillNameList" => replace_text(value, |name| json!(name.to_lowercase())),
        _ => {}
    }
    normalize(value);
}

/// Puts numbers, skill types, and the order of tags and modifiers in one form.
fn normalize(value: &mut Value) {
    match value {
        Value::Number(number) => *value = json!(number.as_f64()),
        Value::Object(fields) => {
            for (key, field) in fields.iter_mut() {
                normalize_field(key, field);
            }
            // The order of the keys decides the text that sorts the tags and modifiers.
            fields.sort_keys();
        }
        Value::Array(items) => {
            items.iter_mut().for_each(normalize);
            if items.iter().all(Value::is_object) {
                items.sort_by_key(Value::to_string);
            }
        }
        _ => {}
    }
}

#[test]
fn sample_lines_parse_as_upstream() -> Result<(), Box<dyn std::error::Error>> {
    let parser = shipped_parser()?;
    let samples: Vec<Sample> = serde_json::from_str(include_str!("upstream_sample.json"))?;
    let mut failures = Vec::new();
    for sample in samples {
        let parsed = parser.parse_mod(&sample.line);
        let mods = parsed.mods.iter().map(mod_value);
        let mut found = Value::Array(mods.collect::<Result<_, _>>()?);
        let mut expected = Value::Array(sample.mods);
        normalize(&mut found);
        normalize(&mut expected);
        if found != expected || parsed.unparsed_remainder.is_some() {
            let rest = parsed.unparsed_remainder;
            failures.push(format!(
                "{}\n  upstream {expected}\n  found    {found} {rest:?}",
                sample.line
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

#[test]
fn a_character_of_several_bytes_at_any_position_does_not_panic()
-> Result<(), Box<dyn std::error::Error>> {
    let parser = shipped_parser()?;
    let samples: Vec<Sample> = serde_json::from_str(include_str!("upstream_sample.json"))?;
    for Sample { line, .. } in samples {
        for (at, next) in line.char_indices() {
            let (head, tail) = line.split_at(at);
            let _ = parser.parse_uncached(&format!("{head}•{tail}"));
            let _ = parser.parse_uncached(&format!("{head}é{}", &tail[next.len_utf8()..]));
        }
        let _ = parser.parse_uncached(&format!("{line}•"));
    }
    Ok(())
}
