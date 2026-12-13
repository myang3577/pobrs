//! Tag conversion for `PoE` 2 `SkillStatMap` and per-skill `statMap` templates.

use std::collections::BTreeSet;

use pob_core::mod_db::{
    ModFlags, ModTag, MultiplierTag, MultiplierThresholdTag, PerStatTag, PercentStatTag,
    SkillNameTag, StatThresholdTag,
};
use pob_data_gen::constants::{StatModTemplate, StatTag};
use serde_json::Value;

use crate::calc::skill::skill_type_id;

/// Result of converting one template tag.
#[expect(
    clippy::large_enum_variant,
    reason = "The value lives for one call, so boxing only adds an allocation."
)]
pub(in crate::calc) enum TagOut {
    Keep(ModTag),
    Drop,
    Reject,
}

pub(in crate::calc) fn text<'a>(tag: &'a StatTag, key: &str) -> Option<&'a str> {
    tag.fields.get(key).and_then(Value::as_str)
}

pub(in crate::calc) fn names(tag: &StatTag, key: &str) -> Vec<String> {
    tag.fields
        .get(key)
        .and_then(Value::as_array)
        .map_or_default(|list| {
            list.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
}

fn number(tag: &StatTag, key: &str) -> Option<f64> {
    tag.fields.get(key).and_then(Value::as_f64)
}

pub(in crate::calc) fn flag_field(tag: &StatTag, key: &str) -> bool {
    tag.fields.get(key).and_then(Value::as_bool) == Some(true)
}

fn stat_target(tag: &StatTag) -> Option<(String, Vec<String>)> {
    let stat_list = names(tag, "statList");
    let stat = text(tag, "stat");
    if stat.is_none() && stat_list.is_empty() {
        return None;
    }
    Some((stat.unwrap_or_default().to_owned(), stat_list))
}

fn convert_multiplier_tag(tag: &StatTag) -> TagOut {
    let valid_keys = tag.fields.keys().all(|k| {
        matches!(
            k.as_str(),
            "type"
                | "var"
                | "varList"
                | "actor"
                | "base"
                | "div"
                | "divVar"
                | "noFloor"
                | "invert"
                | "limit"
                | "limitVar"
                | "limitStat"
                | "limitActor"
                | "limitTotal"
                | "limitNegTotal"
                // `SkillSetup::apply_scalars` applies `scalar` to the value.
                | "scalar"
        )
    });
    let var_list = names(tag, "varList");
    let var = text(tag, "var");
    if !valid_keys || (var.is_none() && var_list.is_empty()) {
        return TagOut::Reject;
    }
    TagOut::Keep(ModTag::Multiplier(MultiplierTag {
        var: var.unwrap_or_default().to_owned(),
        var_list,
        actor: text(tag, "actor").map(str::to_owned),
        base: number(tag, "base").unwrap_or(0.0),
        div: number(tag, "div"),
        div_var: text(tag, "divVar").map(str::to_owned),
        no_floor: flag_field(tag, "noFloor"),
        invert: flag_field(tag, "invert"),
        limit: number(tag, "limit"),
        limit_var: text(tag, "limitVar").map(str::to_owned),
        limit_stat: text(tag, "limitStat").map(str::to_owned),
        limit_actor: text(tag, "limitActor").map(str::to_owned),
        limit_total: flag_field(tag, "limitTotal"),
        limit_neg_total: flag_field(tag, "limitNegTotal"),
    }))
}

fn convert_multiplier_threshold(tag: &StatTag) -> TagOut {
    let valid = tag.fields.keys().all(|k| {
        matches!(
            k.as_str(),
            "type"
                | "var"
                | "varList"
                | "actor"
                | "threshold"
                | "thresholdVar"
                | "thresholdActor"
                | "upper"
                | "equals"
                | "scalar"
        )
    });
    let var_list = names(tag, "varList");
    let var = text(tag, "var");
    if !valid || (var.is_none() && var_list.is_empty()) {
        return TagOut::Reject;
    }
    TagOut::Keep(ModTag::MultiplierThreshold(MultiplierThresholdTag {
        var: var.unwrap_or_default().to_owned(),
        var_list,
        actor: text(tag, "actor").map(str::to_owned),
        threshold: number(tag, "threshold"),
        threshold_var: text(tag, "thresholdVar").map(str::to_owned),
        threshold_actor: text(tag, "thresholdActor").map(str::to_owned),
        upper: flag_field(tag, "upper"),
        equals: flag_field(tag, "equals"),
    }))
}

fn convert_per_stat(tag: &StatTag) -> TagOut {
    let Some((stat, stat_list)) = stat_target(tag) else {
        return TagOut::Reject;
    };
    TagOut::Keep(ModTag::PerStat(PerStatTag {
        stat,
        stat_list,
        actor: text(tag, "actor").map(str::to_owned),
        base: number(tag, "base").unwrap_or(0.0),
        div: Some(number(tag, "div").unwrap_or(1.0)),
        div_var: text(tag, "divVar").map(str::to_owned),
        limit: number(tag, "limit"),
        limit_var: text(tag, "limitVar").map(str::to_owned),
        limit_total: flag_field(tag, "limitTotal"),
    }))
}

fn convert_percent_stat(tag: &StatTag) -> TagOut {
    let Some((stat, stat_list)) = stat_target(tag) else {
        return TagOut::Reject;
    };
    TagOut::Keep(ModTag::PercentStat(PercentStatTag {
        stat,
        stat_list,
        actor: text(tag, "actor").map(str::to_owned),
        percent: number(tag, "percent"),
        percent_var: text(tag, "percentVar").map(str::to_owned),
        floor: flag_field(tag, "floor"),
        base: number(tag, "base").unwrap_or(0.0),
        limit: number(tag, "limit"),
        limit_var: text(tag, "limitVar").map(str::to_owned),
        limit_total: flag_field(tag, "limitTotal"),
    }))
}

fn convert_skill_type_tag(
    tag: &StatTag,
    types: &BTreeSet<String>,
    defer_skill_types: bool,
    extra: &mut Vec<ModTag>,
) -> TagOut {
    let neg = flag_field(tag, "neg");
    let mut wanted = names(tag, "skillTypeList");
    wanted.extend(text(tag, "skillType").map(str::to_owned));
    if !defer_skill_types {
        let present = wanted.iter().any(|t| types.contains(t));
        return if present == neg {
            TagOut::Reject
        } else {
            TagOut::Drop
        };
    }
    let unique: BTreeSet<u32> = wanted.iter().map(|name| skill_type_id(name)).collect();
    let mut skill_types: Vec<u32> = unique.into_iter().collect();
    match skill_types.len() {
        0 => return TagOut::Reject,
        1 => extra.extend(
            skill_types
                .pop()
                .map(|skill_type| ModTag::SkillType { skill_type, neg }),
        ),
        _ => extra.push(ModTag::SkillTypeList { skill_types, neg }),
    }
    TagOut::Drop
}

fn convert_skill_name_tag(tag: &StatTag, neg: bool) -> TagOut {
    let mut values = names(tag, "skillNameList");
    values.extend(text(tag, "skillName").map(str::to_owned));
    if values.is_empty() {
        return TagOut::Reject;
    }
    let (skill_names, name_parts) = if flag_field(tag, "partialMatch") {
        (Vec::new(), values)
    } else {
        (values, Vec::new())
    };
    TagOut::Keep(ModTag::SkillName(SkillNameTag {
        skill_names,
        neg,
        summon_skill: flag_field(tag, "summonSkill"),
        include_transfigured: flag_field(tag, "includeTransfigured"),
        name_parts,
    }))
}

fn convert_distance_ramp(tag: &StatTag) -> TagOut {
    let Some(arr) = tag.fields.get("ramp").and_then(Value::as_array) else {
        return TagOut::Reject;
    };
    let mut ramp = Vec::with_capacity(arr.len());
    for pair in arr {
        let Some(items) = pair.as_array() else {
            return TagOut::Reject;
        };
        let (Some(d), Some(f)) = (
            items.first().and_then(Value::as_f64),
            items.get(1).and_then(Value::as_f64),
        ) else {
            return TagOut::Reject;
        };
        ramp.push((d, f));
    }
    TagOut::Keep(ModTag::DistanceRamp { ramp })
}

fn convert_tag(
    tag: &StatTag,
    types: &BTreeSet<String>,
    defer_skill_types: bool,
    extra: &mut Vec<ModTag>,
) -> TagOut {
    let neg = flag_field(tag, "neg");
    match tag.tag_type.as_str() {
        "Condition" => match (text(tag, "var"), names(tag, "varList")) {
            (Some(var), _) => TagOut::Keep(ModTag::Condition {
                var: var.to_owned(),
                neg,
            }),
            (None, list) if !list.is_empty() => TagOut::Keep(ModTag::ConditionList {
                var_list: list,
                neg,
            }),
            _ => TagOut::Reject,
        },
        "Multiplier" => convert_multiplier_tag(tag),
        "MultiplierThreshold" => convert_multiplier_threshold(tag),
        "StatThreshold" => match (text(tag, "stat"), number(tag, "threshold")) {
            (Some(stat), Some(threshold)) => {
                TagOut::Keep(ModTag::StatThreshold(StatThresholdTag {
                    stat: stat.to_owned(),
                    threshold,
                    upper: flag_field(tag, "upper"),
                    threshold_stat: None,
                }))
            }
            _ => TagOut::Reject,
        },
        "SkillType" => convert_skill_type_tag(tag, types, defer_skill_types, extra),
        "SkillName" => convert_skill_name_tag(tag, neg),
        "ActorCondition" => match (text(tag, "actor"), text(tag, "var")) {
            (Some(actor), Some(var)) => TagOut::Keep(ModTag::ActorCondition {
                actor: Some(actor.to_owned()),
                var: Some(var.to_owned()),
                neg,
            }),
            _ => TagOut::Reject,
        },
        "PerStat" => convert_per_stat(tag),
        "PercentStat" => convert_percent_stat(tag),
        "Limit" => TagOut::Keep(ModTag::Limit {
            limit: number(tag, "limit"),
            limit_var: text(tag, "limitVar").map(str::to_owned),
            neg,
        }),
        "ModFlagOr" => {
            tag.fields
                .get("modFlags")
                .and_then(Value::as_u64)
                .map_or(TagOut::Reject, |bits| {
                    TagOut::Keep(ModTag::ModFlagOr {
                        mod_flags: ModFlags::from_bits(bits),
                    })
                })
        }
        "DistanceRamp" => convert_distance_ramp(tag),
        "GlobalEffect" | "GemTag" => TagOut::Drop,
        _ => TagOut::Reject,
    }
}

/// Converts a tag that does not depend on the types of a skill.
pub(in crate::calc) fn convert_static_tag(tag: &StatTag) -> TagOut {
    convert_tag(tag, &BTreeSet::new(), false, &mut Vec::new())
}

pub(super) fn build_tags_for(
    template: &StatModTemplate,
    types: &BTreeSet<String>,
    is_global: bool,
) -> Option<Vec<ModTag>> {
    let mut tags = Vec::new();
    for tag in &template.tags {
        match convert_tag(tag, types, is_global, &mut tags) {
            TagOut::Keep(t) => tags.push(t),
            TagOut::Drop => {}
            TagOut::Reject => return None,
        }
    }
    Some(tags)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use pob_core::mod_db::ModTag;
    use pob_data_gen::constants::StatModTemplate;
    use serde_json::json;

    use super::build_tags_for;
    use crate::calc::skill::skill_type_id;

    #[test]
    fn global_modifier_can_need_one_of_several_skill_types() -> Result<(), serde_json::Error> {
        let template: StatModTemplate = serde_json::from_value(json!({
            "name": "Damage", "mod_type": "MORE", "value": null, "flags": 0, "keyword_flags": 0,
            "tags": [{ "type": "SkillType", "skillTypeList": ["Fire", "Cold"] }]
        }))?;
        let mut skill_types = ["Fire", "Cold"].map(skill_type_id).to_vec();
        skill_types.sort_unstable();
        assert_eq!(
            build_tags_for(&template, &BTreeSet::new(), true),
            Some(vec![ModTag::SkillTypeList {
                skill_types,
                neg: false
            }])
        );
        Ok(())
    }
}
