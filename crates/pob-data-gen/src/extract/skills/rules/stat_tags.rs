//! Checks the fields of the tags used by the hand-written global stat map.

use serde_json::Value;

use super::GlobalTables;
use crate::constants::StatTag;

type Fields<'a> = &'a [&'a str];

pub(super) fn validate_tag(tag: &StatTag, globals: &GlobalTables) -> Result<(), String> {
    let (required, optional): (Fields<'_>, Fields<'_>) = match tag.tag_type.as_str() {
        "ActorCondition" => (&["actor", "var"], &["neg"]),
        "Condition" => (&[], &["var", "varList", "neg"]),
        "DistanceRamp" => (&["ramp"], &[]),
        "GemTag" => (&[], &["gemTag", "gemTagList"]),
        "GlobalEffect" => (
            &["effectType"],
            &["effectName", "effectCond", "remnant", "unscalable"],
        ),
        "Limit" => (&["limit"], &["neg"]),
        "ModFlagOr" => (&["modFlags"], &[]),
        "Multiplier" => (&["var"], &["limit", "limitVar", "limitTotal"]),
        "MultiplierThreshold" => (&["var", "threshold"], &[]),
        "PercentStat" => (&["stat"], &["percent", "percentVar"]),
        "PerStat" => (&[], &["stat", "statList", "div", "limit", "limitTotal"]),
        "SkillName" => (&["skillName"], &[]),
        "SkillType" => (&[], &["skillType", "skillTypeList", "neg"]),
        "StatThreshold" => (&["stat", "threshold"], &[]),
        name => return Err(format!("unknown tag type {name:?}")),
    };
    for field in required {
        if !tag.fields.contains_key(*field) {
            return Err(format!("missing field {field:?}"));
        }
    }
    for (field, value) in &tag.fields {
        if !required.contains(&field.as_str()) && !optional.contains(&field.as_str()) {
            return Err(format!("unknown field {field:?}"));
        }
        check_field(field, value, globals)?;
    }
    match tag.tag_type.as_str() {
        "Condition" => one_of(tag, "var", "varList"),
        "GemTag" => one_of(tag, "gemTag", "gemTagList"),
        "PercentStat" => one_of(tag, "percent", "percentVar"),
        "PerStat" => one_of(tag, "stat", "statList"),
        "SkillType" => one_of(tag, "skillType", "skillTypeList"),
        _ => Ok(()),
    }
}

fn one_of(tag: &StatTag, a: &str, b: &str) -> Result<(), String> {
    if tag.fields.contains_key(a) == tag.fields.contains_key(b) {
        return Err(format!("expected exactly one of {a:?} and {b:?}"));
    }
    Ok(())
}

fn check_field(field: &str, value: &Value, globals: &GlobalTables) -> Result<(), String> {
    let valid = match field {
        "modFlags" => {
            let bits = value
                .as_u64()
                .ok_or_else(|| format!("invalid modFlags: {value}"))?;
            return globals.check_flags("ModFlag", bits);
        }
        "div" => value.as_f64().is_some_and(|number| number != 0.0),
        "limit" | "percent" | "threshold" => value.is_number(),
        "limitTotal" | "neg" | "remnant" | "unscalable" => value.is_boolean(),
        "ramp" => value.as_array().is_some_and(|points| {
            !points.is_empty()
                && points.iter().all(|point| {
                    point
                        .as_array()
                        .is_some_and(|pair| pair.len() == 2 && pair.iter().all(Value::is_number))
                })
        }),
        "skillType" => return check_skill_type(value, globals),
        "skillTypeList" | "gemTagList" | "statList" | "varList" => {
            let list = value
                .as_array()
                .ok_or_else(|| format!("invalid {field}: {value}"))?;
            if field == "skillTypeList" {
                for name in list {
                    check_skill_type(name, globals)?;
                }
            }
            !list.is_empty()
                && list
                    .iter()
                    .enumerate()
                    .all(|(index, item)| nonempty_text(item) && !list[..index].contains(item))
        }
        _ => nonempty_text(value),
    };
    if valid {
        Ok(())
    } else {
        Err(format!("invalid {field}: {value}"))
    }
}

fn check_skill_type(value: &Value, globals: &GlobalTables) -> Result<(), String> {
    if value
        .as_str()
        .is_some_and(|name| globals.contains("SkillType", name))
    {
        Ok(())
    } else {
        Err(format!("unknown SkillType {value}"))
    }
}

fn nonempty_text(value: &Value) -> bool {
    value.as_str().is_some_and(|text| !text.is_empty())
}
