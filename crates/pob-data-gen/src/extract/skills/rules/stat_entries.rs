//! Validates the rule values that the bundle schema represents as strings or JSON.

use pob_core::mod_db::ModType;
use serde::Deserialize;
use serde_json::Value;

use super::GlobalTables;
use super::stat_tags::validate_tag;
use crate::constants::{SkillStatMapping, StatModTemplate};

const SCALARS: &[&str] = &["div", "mult", "value", "base"];

/// A nullable field must be present in the source, even when its value is null.
pub(super) fn validate_shape(entry: &Value) -> Result<(), String> {
    check_fields(
        entry,
        &[
            "mods",
            "groups",
            "div",
            "mult",
            "value",
            "base",
            "skill_flag",
            "fake_hit_ailment",
        ],
    )?;
    validate_scalars(entry)?;
    if entry.get("skill_flag").is_none() {
        return Err("missing field \"skill_flag\"".to_owned());
    }
    let groups = entry
        .get("groups")
        .and_then(Value::as_array)
        .ok_or("groups must be an array")?;
    for (index, group) in groups.iter().enumerate() {
        let validate = || {
            check_fields(group, &["mods", "div", "mult", "value", "base"])?;
            validate_scalars(group)
        };
        validate().map_err(|err| format!("group {index}: {err}"))?;
    }
    Ok(())
}

fn validate_scalars(owner: &Value) -> Result<(), String> {
    for &field in SCALARS {
        if owner.get(field).is_none() {
            return Err(format!("missing field {field:?}"));
        }
    }
    let mods = owner
        .get("mods")
        .and_then(Value::as_array)
        .ok_or("mods must be an array")?;
    for (index, modifier) in mods.iter().enumerate() {
        validate_mod_shape(modifier).map_err(|err| format!("modifier {index}: {err}"))?;
    }
    Ok(())
}

fn validate_mod_shape(modifier: &Value) -> Result<(), String> {
    check_fields(
        modifier,
        &[
            "name",
            "mod_type",
            "value",
            "flags",
            "keyword_flags",
            "tags",
        ],
    )
}

fn check_fields(value: &Value, allowed: &[&str]) -> Result<(), String> {
    let fields = value.as_object().ok_or("expected a JSON object")?;
    if let Some(field) = fields
        .keys()
        .find(|field| !allowed.contains(&field.as_str()))
    {
        return Err(format!("unknown field {field:?}"));
    }
    Ok(())
}

pub(super) fn validate_entry(
    id: &str,
    entry: &SkillStatMapping,
    globals: &GlobalTables,
) -> Result<(), String> {
    if id.is_empty() || id.chars().any(char::is_whitespace) {
        return Err("invalid stat id".to_owned());
    }
    if entry.div == Some(0.0) || entry.groups.iter().any(|group| group.div == Some(0.0)) {
        return Err("div must be nonzero".to_owned());
    }
    if entry.skill_flag.as_deref() == Some("") {
        return Err("skill_flag must be nonempty or null".to_owned());
    }
    if entry.fake_hit_ailment.as_deref() == Some("") {
        return Err("fake_hit_ailment must be nonempty or absent".to_owned());
    }
    for modifier in entry
        .mods
        .iter()
        .chain(entry.groups.iter().flat_map(|group| &group.mods))
    {
        validate_mod(modifier, globals).map_err(|err| format!("mod {:?}: {err}", modifier.name))?;
    }
    Ok(())
}

fn validate_mod(modifier: &StatModTemplate, globals: &GlobalTables) -> Result<(), String> {
    if modifier.name.trim().is_empty() {
        return Err("empty modifier name".to_owned());
    }
    globals.check_flags("ModFlag", u64::from(modifier.flags))?;
    globals.check_flags("KeywordFlag", u64::from(modifier.keyword_flags))?;
    for tag in &modifier.tags {
        validate_tag(tag, globals).map_err(|err| format!("{} tag: {err}", tag.tag_type))?;
    }

    let value = &modifier.value;
    let valid = match ModType::from_pob_name(&modifier.mod_type) {
        Some(ModType::List) => return validate_list(modifier, globals),
        Some(ModType::Flag) => value.is_null() || value.is_boolean(),
        Some(_) => value.is_null() || value.is_number(),
        None if modifier.mod_type == "CHANCE" => value.is_null() || value.is_number(),
        None => return Err(format!("unknown modifier type {:?}", modifier.mod_type)),
    };
    if valid {
        Ok(())
    } else {
        Err(format!(
            "invalid {} modifier value {value}",
            modifier.mod_type
        ))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NestedMod {
    #[serde(rename = "mod")]
    modifier: StatModTemplate,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillData {
    key: String,
    value: Option<Value>,
    merge: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SupportedGemProperty {
    key: String,
    keyword: String,
}

fn validate_list(modifier: &StatModTemplate, globals: &GlobalTables) -> Result<(), String> {
    let decode_error = |err| format!("invalid LIST value: {err}");
    match modifier.name.as_str() {
        "MinionModifier" | "TriggeredSkillMod" => {
            let NestedMod { modifier: nested } =
                NestedMod::deserialize(&modifier.value).map_err(decode_error)?;
            validate_mod_shape(&modifier.value["mod"])?;
            validate_mod(&nested, globals)
        }
        "SkillData" => {
            let entry = SkillData::deserialize(&modifier.value).map_err(decode_error)?;
            if entry.key.is_empty()
                || entry.merge.as_deref().is_some_and(|merge| merge != "MAX")
                || entry
                    .value
                    .is_some_and(|value| value.is_object() || value.is_array())
            {
                return Err(format!("invalid SkillData value {}", modifier.value));
            }
            Ok(())
        }
        "SupportedGemProperty" => {
            let entry = SupportedGemProperty::deserialize(&modifier.value).map_err(decode_error)?;
            if !matches!(entry.key.as_str(), "level" | "quality") || entry.keyword.is_empty() {
                return Err(format!(
                    "invalid SupportedGemProperty value {}",
                    modifier.value
                ));
            }
            Ok(())
        }
        name => Err(format!("unknown LIST modifier {name:?}")),
    }
}
