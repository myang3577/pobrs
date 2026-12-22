//! Compares every field of parsed modifiers with the result of upstream `parseMod`.
//!
//! `fixtures/upstream_mods.jsonl` has upstream's result for one line of each family: the tables,
//! forms, flags, tags, and wrappers of the parser.

use crate::support::{parse_complete, parse_mod};
use pob_core::Game;
use pob_core::mod_db::{Mod, ModTag, ModValue};
use pob_poe1::calc::skill_type_id;
use serde_json::{Map, Value, json};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const UPSTREAM: &str = include_str!("../fixtures/upstream_mods.jsonl");

#[test]
fn parsed_lines_equal_the_upstream_result() -> TestResult {
    let skill_types = &pob_fixtures::shipped_bundle(Game::Poe1)?.skill_types;
    for case in UPSTREAM.lines() {
        let case: Value = serde_json::from_str(case)?;
        let line = case["line"].as_str().ok_or("a case needs a line")?;
        let expected = case["mods"].as_array().ok_or("a case needs modifiers")?;
        let expected: Vec<Value> = expected
            .iter()
            .map(|m| upstream_mod(m, skill_types))
            .collect();
        let parsed = parse_complete(line).mods;
        let parsed: Result<Vec<Value>, _> = parsed.iter().map(parsed_mod).collect();
        assert_eq!(parsed?, expected, "line: {line}");
    }
    Ok(())
}

#[test]
fn a_character_of_several_bytes_at_any_position_does_not_panic() -> TestResult {
    let marked = "•Enemies within 6 metres are Blinded";
    assert!(!parse_mod(marked).is_complete());
    for case in UPSTREAM.lines() {
        let case: Value = serde_json::from_str(case)?;
        let line = case["line"].as_str().ok_or("a case needs a line")?;
        for (at, next) in line.char_indices() {
            let (head, tail) = line.split_at(at);
            let _ = parse_mod(&format!("{head}•{tail}"));
            let _ = parse_mod(&format!("{head}é{}", &tail[next.len_utf8()..]));
        }
        let _ = parse_mod(&format!("{line}•"));
    }
    Ok(())
}

/// Numbers as `f64`, so that `1` equals `1.0`. Upstream has some of them as text.
fn number(value: &Value) -> Value {
    if let Value::Array(items) = value {
        return items.iter().map(number).collect();
    }
    value
        .as_f64()
        .or_else(|| value.as_str()?.parse().ok())
        .map_or_else(|| value.clone(), |number| json!(number))
}

/// An upstream modifier with one form for fields that upstream writes in several ways.
fn upstream_mod(m: &Value, skill_types: &[String]) -> Value {
    let value = match &m["value"] {
        Value::Object(fields) => {
            let field = |(key, value): (&String, &Value)| {
                let value = match key.as_str() {
                    "mod" => upstream_mod(value, skill_types),
                    _ => number(value),
                };
                (key.clone(), value)
            };
            Value::Object(fields.iter().map(field).collect())
        }
        value => number(value),
    };
    let bits = |key: &str| m[key].as_u64().unwrap_or_default();
    let tags = m["tags"].as_array().into_iter().flatten();
    json!({
        "name": m["name"],
        "type": m["type"],
        "value": value,
        "flags": bits("flags"),
        "keywordFlags": bits("keywordFlags"),
        "tags": tags.flat_map(|tag| upstream_tags(tag, skill_types)).collect::<Vec<_>>(),
    })
}

fn upstream_tags(tag: &Value, skill_types: &[String]) -> Vec<Value> {
    let mut fields = tag.as_object().cloned().unwrap_or_default();
    for (single, list) in [
        ("var", "varList"),
        ("stat", "statList"),
        ("skillName", "skillNameList"),
        ("skillType", "skillTypeList"),
        ("skillPart", "skillPartList"),
        ("slotName", "slotNameList"),
    ] {
        if let Some(value) = fields.remove(single) {
            fields.insert(list.to_owned(), json!([value]));
        }
    }
    fields.retain(|_, value| *value != json!(false) && *value != json!(["{SlotName}"]));
    if let Some(Value::Array(types)) = fields.get_mut("skillTypeList") {
        for entry in types.iter_mut() {
            if let Some(idx) = entry.as_u64().and_then(|v| usize::try_from(v).ok())
                && let Some(name) = idx.checked_sub(1).and_then(|i| skill_types.get(i))
            {
                *entry = json!(skill_type_id(name));
            }
        }
    }
    for value in fields.values_mut() {
        *value = number(value);
    }
    let mut more = Vec::new();
    if let Some(limit) = fields.remove("globalLimit") {
        let key = fields.remove("globalLimitKey");
        more.push(json!({"type": "GlobalLimit", "limit": limit, "key": key}));
    }
    if fields.remove("unscalable").is_some() {
        more.push(json!({"type": "Unscalable"}));
    }
    match fields["type"].as_str() {
        Some("Global") => fields = global_effect(),
        Some("InSlot") => {
            fields.insert("type".to_owned(), json!("SlotNumber"));
        }
        Some("MeleeProximity") => {
            let factor = fields.remove("ramp").map(|ramp| number(&ramp[0]));
            fields.insert("maxFactor".to_owned(), json!(factor));
        }
        _ => {}
    }
    let mut tags = split_negated_types(fields);
    tags.append(&mut more);
    tags
}

fn global_effect() -> Map<String, Value> {
    let fields = [("type", "GlobalEffect"), ("effectType", "Global")];
    fields
        .map(|(k, v)| (k.to_owned(), json!(v)))
        .into_iter()
        .collect()
}

/// None of several skill types is one tag upstream and one tag for each type here.
fn split_negated_types(fields: Map<String, Value>) -> Vec<Value> {
    let types = fields.get("skillTypeList").and_then(Value::as_array);
    match types {
        Some(types) if fields.contains_key("neg") => {
            let one = |t: &Value| json!({"type": "SkillType", "skillTypeList": [t], "neg": true});
            types.iter().map(one).collect()
        }
        _ => vec![Value::Object(fields)],
    }
}

fn parsed_mod(m: &Mod) -> serde_json::Result<Value> {
    let value = match &m.value {
        ModValue::Number(number) => json!(number),
        ModValue::Bool(flag) => json!(flag),
        ModValue::Text(text) => json!(text),
        ModValue::ListEntry(entry) => {
            let wraps = entry.contains_key("mod");
            let mut fields = Map::new();
            for (key, value) in entry {
                let value = match value {
                    ModValue::Text(inner) if key == "mod" => {
                        parsed_mod(&serde_json::from_str(inner)?)?
                    }
                    // A copy of the value of the inner modifier.
                    _ if wraps && key == "value" => continue,
                    ModValue::Number(number) => json!(number),
                    ModValue::Bool(flag) => json!(flag),
                    ModValue::Text(text) => json!(text),
                    ModValue::ListEntry(_) => json!(null),
                };
                fields.insert(camel(key), value);
            }
            Value::Object(fields)
        }
    };
    let tags: serde_json::Result<Vec<Value>> = m.tags.iter().map(parsed_tag).collect();
    Ok(json!({
        "name": m.name,
        "type": m.mod_type,
        "value": value,
        "flags": m.flags.bits(),
        "keywordFlags": m.keyword_flags.bits(),
        "tags": tags?,
    }))
}

/// Writes a tag as upstream does.
fn parsed_tag(tag: &ModTag) -> serde_json::Result<Value> {
    let (kind, fields) = match serde_json::to_value(tag)? {
        Value::Object(outer) => outer.into_iter().next().unwrap_or_default(),
        unit => (unit.as_str().unwrap_or_default().to_owned(), Value::Null),
    };
    let kind = kind.strip_suffix("List").unwrap_or(&kind);
    let mut out = Map::from_iter([("type".to_owned(), json!(kind))]);
    for (key, value) in fields.as_object().into_iter().flatten() {
        let unset = [json!(null), json!(false), json!(""), json!([])].contains(value)
            || (key == "base" && value.as_f64() == Some(0.0))
            || (key == "threshold" && fields["threshold_stat"].is_string());
        if unset {
            continue;
        }
        let (key, value) = match key.as_str() {
            "var" => ("varList".to_owned(), json!([value])),
            "stat" => ("statList".to_owned(), json!([value])),
            "skill_names" => ("skillNameList".to_owned(), value.clone()),
            "skill_type" => ("skillTypeList".to_owned(), json!([value])),
            "skill_types" => ("skillTypeList".to_owned(), value.clone()),
            "skill_parts" => ("skillPartList".to_owned(), value.clone()),
            "slot_name" => ("slotNameList".to_owned(), json!([value])),
            "slot_names" => ("slotNameList".to_owned(), value.clone()),
            "scope" if *value == "Slot" => continue,
            "scope" if *value == "BothSlots" => ("bothSlots".to_owned(), json!(true)),
            "scope" => ("allSlots".to_owned(), json!(true)),
            "sockets" if *value == "All" => ("sockets".to_owned(), json!("all")),
            key => (camel(key), value.clone()),
        };
        out.insert(key, number(&value));
    }
    Ok(Value::Object(out))
}

/// `snake_case` as `camelCase`.
fn camel(key: &str) -> String {
    let mut words = key.split('_');
    let first = words.next().unwrap_or_default().to_owned();
    words.fold(first, |text, word| {
        let (head, tail) = word.split_at(1);
        text + &head.to_uppercase() + tail
    })
}
