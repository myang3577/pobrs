//! Converts `PoE` 2 `SkillStatMap` and per-skill `statMap` templates into `ModDB` modifiers.

use std::collections::BTreeSet;

use pob_core::mod_db::{
    KeywordFlags, Mod, ModFlags, ModTag, ModType, ModValue, MultiplierTag, MultiplierThresholdTag,
    PerStatTag, PercentStatTag, StatThresholdTag,
};
use pob_data_gen::constants::{GameConstantsBundle, SkillStatMapping, StatModTemplate, StatTag};
use pob_data_gen::game_data::StatSetDef;
use serde_json::Value;

use super::skill::{GlobalMod, SkillSetup, skill_type_id};

/// Result of converting one template tag.
#[expect(
    clippy::large_enum_variant,
    reason = "The value lives for one call, so boxing only adds an allocation."
)]
enum TagOut {
    Keep(ModTag),
    Drop,
    Reject,
}

pub(super) fn text<'a>(tag: &'a StatTag, key: &str) -> Option<&'a str> {
    tag.fields.get(key).and_then(Value::as_str)
}

pub(super) fn names(tag: &StatTag, key: &str) -> Vec<String> {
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

fn flag_field(tag: &StatTag, key: &str) -> bool {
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
    let unique: BTreeSet<String> = wanted.into_iter().collect();
    if unique.is_empty() || (!neg && unique.len() > 1) {
        return TagOut::Reject;
    }
    for name in unique {
        extra.push(ModTag::SkillType {
            skill_type: skill_type_id(&name),
            neg,
        });
    }
    TagOut::Drop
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
                }))
            }
            _ => TagOut::Reject,
        },
        "SkillType" => convert_skill_type_tag(tag, types, defer_skill_types, extra),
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

struct GlobalEffectInfo {
    effect_type: String,
    effect_name: String,
    effect_cond: Option<String>,
    unscalable: bool,
    apply_not_player: bool,
}

fn extract_global_effect(template: &StatModTemplate, owner: &str) -> Option<GlobalEffectInfo> {
    let tag = template
        .tags
        .iter()
        .find(|t| t.tag_type == "GlobalEffect")?;
    let effect_type = text(tag, "effectType")?.to_owned();
    let effect_name = text(tag, "effectName").unwrap_or(owner).to_owned();
    let effect_cond = text(tag, "effectCond").map(str::to_owned);
    let unscalable = flag_field(tag, "unscalable");
    let apply_not_player = flag_field(tag, "applyNotPlayer");
    Some(GlobalEffectInfo {
        effect_type,
        effect_name,
        effect_cond,
        unscalable,
        apply_not_player,
    })
}

fn make_mod(
    name: &str,
    kind: ModType,
    value: ModValue,
    source: &str,
    template: &StatModTemplate,
    tags: Vec<ModTag>,
) -> Mod {
    let mut m = Mod::new(name, kind, value).with_source(source);
    m.flags = ModFlags::from_bits(u64::from(template.flags));
    m.keyword_flags = KeywordFlags::from_bits(u64::from(template.keyword_flags));
    m.tags = tags;
    m
}

/// Destination for modifiers converted from one skill stat set.
pub(super) struct Sink<'a> {
    pub owner_name: &'a str,
    pub source: &'a str,
    pub types: &'a BTreeSet<String>,
    pub collect_globals: bool,
    pub only_globals: bool,
    pub is_active_skill: bool,
    pub selected_globals: BTreeSet<String>,
    pub setup: &'a mut SkillSetup,
}

impl Sink<'_> {
    fn allow_global(&mut self, stat_key: Option<&str>, is_global: bool) -> bool {
        if self.only_globals && !is_global {
            return false;
        }
        if is_global && !self.collect_globals {
            return false;
        }
        if let Some(key) = stat_key
            && is_global
        {
            if !self.only_globals {
                self.selected_globals.insert(key.to_owned());
            } else if self.selected_globals.contains(key) {
                return false;
            }
        }
        true
    }

    fn convert_mod_val(kind: ModType, tpl_val: &Value, value: f64) -> Option<ModValue> {
        match tpl_val {
            Value::Null if kind == ModType::Flag => Some(ModValue::Bool(value != 0.0)),
            Value::Null => Some(ModValue::Number(value)),
            Value::Number(n) => Some(ModValue::Number(n.as_f64().unwrap_or(0.0))),
            Value::Bool(b) => Some(ModValue::Bool(*b)),
            _ => None,
        }
    }

    fn add_template(&mut self, stat_key: Option<&str>, template: &StatModTemplate, value: f64) {
        let global = extract_global_effect(template, self.owner_name);
        if !self.allow_global(stat_key, global.is_some()) {
            return;
        }
        if template.mod_type == "LIST" {
            match template.name.as_str() {
                "SkillData" => return self.add_skill_data(template, value),
                "SupportedGemProperty" => return,
                "MinionModifier" => return self.add_minion_template(template, value),
                _ => {}
            }
        }
        let kind = if template.mod_type == "CHANCE" {
            ModType::Base
        } else {
            let Some(kind) =
                ModType::from_pob_name(&template.mod_type).filter(|&k| k != ModType::List)
            else {
                return;
            };
            kind
        };
        let scalar = template
            .tags
            .iter()
            .find_map(|tag| text(tag, "scalar"))
            .map(str::to_owned);
        let Some(mut tags) = self.build_tags(template, global.is_some()) else {
            return;
        };
        let Some(mod_val) = Self::convert_mod_val(kind, &template.value, value) else {
            return;
        };
        if let Some(info) = global {
            if info.unscalable {
                tags.push(ModTag::Unscalable);
            }
            tags.push(ModTag::GlobalEffect {
                effect_type: info.effect_type.clone(),
                effect_name: info.effect_name.clone(),
            });
            let modifier = make_mod(&template.name, kind, mod_val, self.source, template, tags);
            self.setup.global_mods.push(GlobalMod {
                effect_type: info.effect_type,
                effect_name: info.effect_name,
                effect_cond: info.effect_cond,
                apply_not_player: info.apply_not_player,
                from_active_skill: self.is_active_skill,
                modifier,
                scalar,
            });
            return;
        }
        let m = make_mod(&template.name, kind, mod_val, self.source, template, tags);
        if let Some(name) = scalar {
            self.setup.scaled_mods.push((self.setup.mods.len(), name));
        }
        self.setup.mods.push(m);
    }

    /// Converts the inner modifier of a `MinionModifier` list entry, which applies to the minions
    /// of the skill (`CalcPerform.lua` `addMinionModifiers`).
    fn add_minion_template(&mut self, template: &StatModTemplate, value: f64) {
        let inner = template
            .value
            .get("mod")
            .cloned()
            .map(serde_json::from_value::<StatModTemplate>);
        let Some(Ok(inner)) = inner else {
            return;
        };
        let kind = ModType::from_pob_name(&inner.mod_type).filter(|&k| k != ModType::List);
        let mod_val = kind.and_then(|kind| Self::convert_mod_val(kind, &inner.value, value));
        if let (Some(kind), Some(mod_val), Some(tags)) =
            (kind, mod_val, self.build_tags(&inner, false))
        {
            let m = make_mod(&inner.name, kind, mod_val, self.source, &inner, tags);
            self.setup.minion_mods.push(m);
        }
    }

    fn build_tags(&self, template: &StatModTemplate, is_global: bool) -> Option<Vec<ModTag>> {
        let mut tags = Vec::new();
        for tag in &template.tags {
            match convert_tag(tag, self.types, is_global, &mut tags) {
                TagOut::Keep(t) => tags.push(t),
                TagOut::Drop => {}
                TagOut::Reject => return None,
            }
        }
        Some(tags)
    }

    fn add_skill_data(&mut self, template: &StatModTemplate, value: f64) {
        if self.build_tags(template, false).is_none() {
            return;
        }
        if let Some(key) = template.value.get("key").and_then(Value::as_str) {
            let fixed = match template.value.get("value") {
                Some(Value::Bool(b)) => Some(if *b { 1.0 } else { 0.0 }),
                Some(v) => v.as_f64(),
                None => None,
            };
            let multiplier = template
                .tags
                .iter()
                .filter(|tag| tag.tag_type == "Multiplier")
                .find_map(|tag| text(tag, "var"));
            if let Some(var) = multiplier {
                self.setup
                    .scaled_data
                    .push((key.to_owned(), var.to_owned()));
            }
            self.setup
                .data
                .insert(key.to_owned(), fixed.unwrap_or(value));
        }
    }

    fn add_stat(&mut self, stat_key: &str, mapping: &SkillStatMapping, stat_value: f64) {
        if stat_value != 0.0
            && !self.only_globals
            && let Some(flag) = &mapping.skill_flag
        {
            self.setup.skill_flags.insert(flag.clone());
        }
        let value = mapping.scaled_value(stat_value);
        for template in &mapping.mods {
            self.add_template(Some(stat_key), template, value);
        }
        for group in &mapping.groups {
            let value = group.scaled_value(stat_value);
            for template in &group.mods {
                self.add_template(Some(stat_key), template, value);
            }
        }
    }
}

/// Adds the mapped modifiers of `stats`. The stat set's `stat_map` overrides the shared map.
pub(super) fn merge_stats(
    set: &StatSetDef,
    stats: &std::collections::BTreeMap<String, f64>,
    constants: Option<&GameConstantsBundle>,
    sink: &mut Sink<'_>,
) {
    for (stat, value) in stats {
        let mapping = set
            .stat_map
            .get(stat)
            .or_else(|| constants.and_then(|c| c.skill_stat(stat)));
        if let Some(mapping) = mapping {
            sink.add_stat(stat, mapping, *value);
        }
    }
}

/// Adds the `baseMods` of `set` (`mod_list:AddList(set.baseMods)`, `CalcActiveSkill.lua:126`).
pub(super) fn merge_base_mods(set: &StatSetDef, sink: &mut Sink<'_>) {
    for template in &set.base_mods {
        sink.add_template(None, template, 0.0);
    }
}
