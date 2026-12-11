//! `SkillStatMap` template and tag conversion (`StatModTemplate` -> `pob_core::mod_db::Mod`).

use std::collections::BTreeMap;

use pob_core::mod_db::{
    EvalConfig, KeywordFlags, Mod, ModFlags, ModStore, ModTag, ModType, ModValue, MultiplierTag,
    MultiplierThresholdTag, PerStatTag, PercentStatTag, SkillNameTag, StatThresholdTag,
};
use pob_data_gen::constants::{Poe1Constants, StatModTemplate, StatTag};
use pob_data_gen::game_data::SkillDef;

use super::skill_types::skill_type_id;
use crate::calc::modlib::skill_data_flag;

/// Metadata of a `GlobalEffect` tag used by `auras.rs` to route and scale buffs.
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct GlobalEffectMeta {
    pub(in crate::calc) effect_type: String,
    pub(in crate::calc) effect_name: Option<String>,
    pub(in crate::calc) effect_cond: Option<String>,
    pub(in crate::calc) mod_cond: Option<String>,
    pub(in crate::calc) apply_not_player: bool,
    /// The buff also affects the player's minions (`applyMinions`).
    pub(in crate::calc) apply_minions: bool,
    pub(in crate::calc) unscalable: bool,
    pub(in crate::calc) stack_var: Option<String>,
    pub(in crate::calc) stack_limit: Option<f64>,
    pub(in crate::calc) stack_limit_var: Option<String>,
    pub(in crate::calc) div: Option<f64>,
    pub(in crate::calc) limit: Option<f64>,
}

impl GlobalEffectMeta {
    /// True when the buff skips the player. Buffs of the active skill itself (`active_source`)
    /// inherit its `buffNotPlayer` data (`CalcActiveSkill.lua:880`).
    pub(in crate::calc) fn skips_player(
        &self,
        m: &Mod,
        active_source: &str,
        skill_db: &dyn ModStore,
        cfg: &EvalConfig,
    ) -> bool {
        self.apply_not_player
            || (m.source.as_deref() == Some(active_source)
                && skill_data_flag(skill_db, cfg, "buffNotPlayer"))
    }

    fn from_tag(tag: &StatTag) -> Option<Self> {
        if tag.tag_type != "GlobalEffect" {
            return None;
        }
        Some(Self {
            effect_type: str_field(tag, "effectType")?,
            effect_name: str_field(tag, "effectName"),
            effect_cond: str_field(tag, "effectCond"),
            mod_cond: str_field(tag, "modCond"),
            apply_not_player: bool_field(tag, "applyNotPlayer"),
            apply_minions: bool_field(tag, "applyMinions"),
            unscalable: bool_field(tag, "unscalable"),
            stack_var: str_field(tag, "effectStackVar"),
            stack_limit: f64_field(tag, "effectStackLimit"),
            stack_limit_var: str_field(tag, "effectStackLimitVar"),
            div: f64_field(tag, "div"),
            limit: f64_field(tag, "limit"),
        })
    }
}

fn str_field(tag: &StatTag, key: &str) -> Option<String> {
    tag.fields
        .get(key)
        .and_then(|v| v.as_str())
        .map(str::to_owned)
}

fn f64_field(tag: &StatTag, key: &str) -> Option<f64> {
    tag.fields.get(key).and_then(serde_json::Value::as_f64)
}

fn bool_field(tag: &StatTag, key: &str) -> bool {
    tag.fields
        .get(key)
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

fn str_list(tag: &StatTag, key: &str) -> Vec<String> {
    tag.fields
        .get(key)
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

fn stat_or_list(tag: &StatTag, single_key: &str, list_key: &str) -> Option<(String, Vec<String>)> {
    let single = str_field(tag, single_key).unwrap_or_default();
    let list = str_list(tag, list_key);
    (!single.is_empty() || !list.is_empty()).then_some((single, list))
}

fn convert_multiplier(tag: &StatTag) -> Option<ModTag> {
    let (var, var_list) = stat_or_list(tag, "var", "varList")?;
    Some(ModTag::Multiplier(MultiplierTag {
        var,
        var_list,
        actor: str_field(tag, "actor"),
        base: f64_field(tag, "base").unwrap_or(0.0),
        div: f64_field(tag, "div"),
        div_var: str_field(tag, "divVar"),
        no_floor: bool_field(tag, "noFloor"),
        invert: bool_field(tag, "invert"),
        limit: f64_field(tag, "limit"),
        limit_var: str_field(tag, "limitVar"),
        limit_stat: str_field(tag, "limitStat"),
        limit_actor: str_field(tag, "limitActor"),
        limit_total: bool_field(tag, "limitTotal"),
        limit_neg_total: bool_field(tag, "limitNegTotal"),
    }))
}

fn convert_per_stat(tag: &StatTag) -> Option<ModTag> {
    let (stat, stat_list) = stat_or_list(tag, "stat", "statList")?;
    Some(ModTag::PerStat(PerStatTag {
        stat,
        stat_list,
        actor: str_field(tag, "actor"),
        base: f64_field(tag, "base").unwrap_or(0.0),
        div: f64_field(tag, "div"),
        div_var: str_field(tag, "divVar"),
        limit: f64_field(tag, "limit"),
        limit_var: str_field(tag, "limitVar"),
        limit_total: bool_field(tag, "limitTotal"),
    }))
}

fn convert_percent_stat(tag: &StatTag) -> Option<ModTag> {
    let (stat, stat_list) = stat_or_list(tag, "stat", "statList")?;
    Some(ModTag::PercentStat(PercentStatTag {
        stat,
        stat_list,
        actor: str_field(tag, "actor"),
        percent: f64_field(tag, "percent"),
        percent_var: str_field(tag, "percentVar"),
        floor: bool_field(tag, "floor"),
        base: f64_field(tag, "base").unwrap_or(0.0),
        limit: f64_field(tag, "limit"),
        limit_var: str_field(tag, "limitVar"),
        limit_total: bool_field(tag, "limitTotal"),
    }))
}

fn convert_threshold(tag: &StatTag) -> Option<ModTag> {
    match tag.tag_type.as_str() {
        "StatThreshold" => Some(ModTag::StatThreshold(StatThresholdTag {
            stat: str_field(tag, "stat")?,
            threshold: f64_field(tag, "threshold").unwrap_or(0.0),
            upper: bool_field(tag, "upper"),
            threshold_stat: str_field(tag, "thresholdStat"),
        })),
        "MultiplierThreshold" => {
            let (var, var_list) = stat_or_list(tag, "var", "varList")?;
            Some(ModTag::MultiplierThreshold(MultiplierThresholdTag {
                var,
                var_list,
                actor: str_field(tag, "actor"),
                threshold: f64_field(tag, "threshold"),
                threshold_var: str_field(tag, "thresholdVar"),
                threshold_actor: str_field(tag, "thresholdActor"),
                upper: bool_field(tag, "upper"),
                equals: bool_field(tag, "equals"),
            }))
        }
        _ => None,
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "skill part indices are small non-negative integers"
)]
fn convert_skill_tag(tag: &StatTag) -> Option<ModTag> {
    match tag.tag_type.as_str() {
        "SkillType" => {
            let neg = bool_field(tag, "neg");
            let Some(name) = str_field(tag, "skillType") else {
                let names = str_list(tag, "skillTypeList");
                let skill_types = names.iter().filter_map(|name| skill_type_id(name));
                return Some(ModTag::SkillTypeList {
                    skill_types: skill_types.collect(),
                    neg,
                });
            };
            Some(ModTag::SkillType {
                skill_type: skill_type_id(&name)?,
                neg,
            })
        }
        "SkillName" => {
            let mut skill_names = str_list(tag, "skillNameList");
            if let Some(single) = str_field(tag, "skillName") {
                skill_names.push(single);
            }
            if skill_names.is_empty() {
                return None;
            }
            Some(ModTag::SkillName(SkillNameTag {
                skill_names,
                neg: bool_field(tag, "neg"),
                summon_skill: bool_field(tag, "summonSkill"),
                include_transfigured: bool_field(tag, "includeTransfigured"),
            }))
        }
        "SkillId" => Some(ModTag::SkillId {
            skill_id: str_field(tag, "skillId")?,
        }),
        "SkillPart" => {
            let mut skill_parts: Vec<u32> = tag
                .fields
                .get("skillPartList")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_u64().map(|n| n as u32))
                .collect();
            if let Some(single) = tag
                .fields
                .get("skillPart")
                .and_then(serde_json::Value::as_u64)
            {
                skill_parts.push(single as u32);
            }
            if skill_parts.is_empty() {
                return None;
            }
            Some(ModTag::SkillPart {
                skill_parts,
                neg: bool_field(tag, "neg"),
            })
        }
        _ => None,
    }
}

fn convert_tag(tag: &StatTag) -> Option<ModTag> {
    match tag.tag_type.as_str() {
        "Condition" => {
            let neg = bool_field(tag, "neg");
            if let Some(var) = str_field(tag, "var") {
                Some(ModTag::Condition { var, neg })
            } else {
                let var_list = str_list(tag, "varList");
                (!var_list.is_empty()).then_some(ModTag::ConditionList { var_list, neg })
            }
        }
        "ActorCondition" => Some(ModTag::ActorCondition {
            actor: str_field(tag, "actor"),
            var: str_field(tag, "var"),
            neg: bool_field(tag, "neg"),
        }),
        "ModFlagOr" => Some(ModTag::ModFlagOr {
            mod_flags: ModFlags::from_bits(tag.fields.get("modFlags")?.as_u64()?),
        }),
        "Limit" => Some(ModTag::Limit {
            limit: f64_field(tag, "limit"),
            limit_var: str_field(tag, "limitVar"),
            neg: bool_field(tag, "neg"),
        }),
        "GlobalEffect" => Some(ModTag::GlobalEffect {
            effect_type: str_field(tag, "effectType")?,
            effect_name: str_field(tag, "effectName").unwrap_or_default(),
        }),
        // The modifiers of a minion have a condition for each tag of the monster.
        "MonsterTag" => {
            let name = str_field(tag, "monsterTag")?.to_lowercase();
            Some(ModTag::condition(&format!("MonsterTag:{name}")))
        }
        "Multiplier" => convert_multiplier(tag),
        "PerStat" => convert_per_stat(tag),
        "PercentStat" => convert_percent_stat(tag),
        "StatThreshold" | "MultiplierThreshold" => convert_threshold(tag),
        "SkillType" | "SkillName" | "SkillPart" | "SkillId" => convert_skill_tag(tag),
        "DistanceRamp" => Some(ModTag::DistanceRamp {
            ramp: serde_json::from_value(tag.fields.get("ramp")?.clone()).ok()?,
        }),
        "MeleeProximity" => Some(ModTag::MeleeProximity {
            max_factor: tag.fields.get("ramp")?.get(0)?.as_f64()?,
        }),
        _ => None,
    }
}

fn list_entry_value(
    obj: &serde_json::Map<String, serde_json::Value>,
    value: f64,
) -> Option<ModValue> {
    if let Some(inner) = obj.get("mod") {
        let minion_type = obj.get("type").and_then(|v| v.as_str());
        return nested_mod_entry(inner, value, minion_type);
    }
    let mut entry = BTreeMap::new();
    for (k, v) in obj {
        let converted = match v {
            serde_json::Value::Null => ModValue::Number(value),
            serde_json::Value::Number(n) => ModValue::Number(n.as_f64()?),
            // A stat replaces the `true` of a skill data flag with its value.
            serde_json::Value::Bool(true) if k == "value" && value != 0.0 => {
                ModValue::Number(value)
            }
            serde_json::Value::Bool(b) => ModValue::Bool(*b),
            serde_json::Value::String(s) => ModValue::Text(s.clone()),
            _ => return None,
        };
        entry.insert(k.clone(), converted);
    }
    entry
        .entry("value".to_owned())
        .or_insert(ModValue::Number(value));
    Some(ModValue::ListEntry(entry))
}

/// Decodes a `{"mod": {...}}` `LIST` entry (`MinionModifier`, `EnemyModifier`, ...). The inner
/// modifier is stored as JSON text next to its scaled value.
fn nested_mod_entry(
    inner: &serde_json::Value,
    value: f64,
    minion_type: Option<&str>,
) -> Option<ModValue> {
    let template: StatModTemplate = serde_json::from_value(inner.clone()).ok()?;
    let (nested, _) = template_mod(&template, value)?;
    let mut map = BTreeMap::from([
        (
            "mod".to_owned(),
            ModValue::Text(serde_json::to_string(&nested).ok()?),
        ),
        ("value".to_owned(), nested.value),
    ]);
    if let Some(kind) = minion_type {
        map.insert("type".to_owned(), ModValue::Text(kind.to_owned()));
    }
    Some(ModValue::ListEntry(map))
}

/// Converts static `StatModTemplate` entries (such as a minion's innate `mod_list`).
pub(in crate::calc) fn convert_static_mods(
    templates: &[StatModTemplate],
    source: &str,
) -> Vec<Mod> {
    templates
        .iter()
        .filter_map(|t| template_mod(t, 0.0).map(|(m, _)| m.with_source(source)))
        .collect()
}

fn apply_template_tag(m: &mut Mod, tag: &StatTag) -> Option<()> {
    // A negated skill-type list excludes a skill if any listed type matches.
    if tag.tag_type == "SkillType" && bool_field(tag, "neg") {
        let types = str_list(tag, "skillTypeList");
        if !types.is_empty() {
            for skill_type in types {
                m.tags.push(ModTag::SkillType {
                    skill_type: skill_type_id(&skill_type)?,
                    neg: true,
                });
            }
            return Some(());
        }
    }
    m.tags.push(convert_tag(tag)?);
    Some(())
}

fn template_mod(template: &StatModTemplate, value: f64) -> Option<(Mod, Option<GlobalEffectMeta>)> {
    let kind = ModType::from_pob_name(&template.mod_type)
        .or_else(|| (template.mod_type == "CHANCE").then_some(ModType::Base))?;
    let mod_value = match (&template.value, kind) {
        (serde_json::Value::Bool(b), ModType::Flag) => ModValue::Bool(*b),
        (_, ModType::Flag) => ModValue::Bool(true),
        (serde_json::Value::Object(obj), ModType::List) => list_entry_value(obj, value)?,
        (_, ModType::List) => return None,
        (serde_json::Value::Null, _) => ModValue::Number(value),
        (serde_json::Value::Number(n), _) => ModValue::Number(n.as_f64()?),
        (serde_json::Value::Bool(b), _) => ModValue::Bool(*b),
        _ => return None,
    };
    let mut converted = Mod::new(&template.name, kind, mod_value)
        .with_flags(ModFlags::from_bits(u64::from(template.flags)))
        .with_keyword_flags(KeywordFlags::from_bits(u64::from(template.keyword_flags)));
    let mut global = None;
    for tag in &template.tags {
        // Upstream `ModStore:EvalMod` has no `Skill` branch, so the tag never restricts the mod.
        if tag.tag_type == "Skill" {
            continue;
        }
        if let Some(meta) = GlobalEffectMeta::from_tag(tag) {
            global = Some(meta);
        }
        apply_template_tag(&mut converted, tag)?;
    }
    Some((converted, global))
}

/// Resolves skill stats through the skill's own `stat_map` first, falling back to global
/// `constants.skill_stat_map`, then appends the fixed `base_mods` of the skill. Returns each
/// converted mod alongside optional `GlobalEffect` metadata.
pub(in crate::calc) fn stat_map_entries(
    skill: &SkillDef,
    stats: &BTreeMap<String, f64>,
    constants: &Poe1Constants,
    source: &str,
) -> Vec<(Mod, Option<GlobalEffectMeta>)> {
    let mut out = Vec::new();
    let local_map = skill.stat_sets.first().map(|ss| &ss.stat_map);
    for (stat, value) in stats.iter().filter(|(_, value)| **value != 0.0) {
        let Some(mapping) = local_map
            .and_then(|m| m.get(stat))
            .or_else(|| constants.skill_stat_map.get(stat))
        else {
            continue;
        };
        let scaled = mapping.scaled_value(*value);
        out.extend(
            mapping
                .mods
                .iter()
                .filter_map(|t| template_mod(t, scaled))
                .map(|(m, g)| (m.with_source(source), g)),
        );
        for group in &mapping.groups {
            let scaled = group.scaled_value(*value);
            out.extend(
                group
                    .mods
                    .iter()
                    .filter_map(|t| template_mod(t, scaled))
                    .map(|(m, g)| (m.with_source(source), g)),
            );
        }
    }
    // Upstream `calcs.mergeSkillInstanceMods` adds `grantedEffect.baseMods` after the stat map.
    out.extend(
        skill
            .base_mods
            .iter()
            .filter_map(|t| template_mod(t, 0.0))
            .map(|(m, g)| (m.with_source(source), g)),
    );
    out
}

/// Applies the per-skill and global `SkillStatMap` to a skill's stats, excluding `GlobalEffect`
/// modifiers (which are applied globally by `auras.rs`).
pub(in crate::calc) fn stat_map_mods(
    skill: &SkillDef,
    stats: &BTreeMap<String, f64>,
    constants: &Poe1Constants,
    source: &str,
) -> Vec<Mod> {
    stat_map_entries(skill, stats, constants, source)
        .into_iter()
        .filter_map(|(m, global)| global.is_none().then_some(m))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn template(value: &serde_json::Value, tags: &serde_json::Value) -> StatModTemplate {
        serde_json::from_value(json!({
            "name": "MinionModifier", "mod_type": "LIST", "value": value,
            "flags": 0, "keyword_flags": 0, "tags": tags,
        }))
        .unwrap_or_else(|e| unreachable!("{e}"))
    }

    #[test]
    fn nested_mod_list_entry_is_decoded_with_the_scaled_value() {
        let inner = json!({
            "name": "Damage", "mod_type": "MORE", "value": null,
            "flags": 0, "keyword_flags": 0, "tags": [],
        });
        let t = template(&json!({ "mod": inner }), &json!([]));
        let Some((m, _)) = template_mod(&t, 25.0) else {
            unreachable!("nested mod entry must convert");
        };
        let ModValue::ListEntry(entry) = m.value else {
            unreachable!("list entry expected");
        };
        assert_eq!(entry.get("value"), Some(&ModValue::Number(25.0)));
        let Some(ModValue::Text(text)) = entry.get("mod") else {
            unreachable!("nested mod JSON expected");
        };
        let decoded: Mod = serde_json::from_str(text).unwrap_or_else(|e| unreachable!("{e}"));
        assert_eq!(decoded.name, "Damage");
        assert_eq!(decoded.mod_type, ModType::More);
        assert_eq!(decoded.value, ModValue::Number(25.0));
    }

    #[test]
    fn skill_tag_does_not_drop_the_modifier() {
        let tags = json!([{ "type": "Skill", "skillPartList": [1, 2] }]);
        let t = StatModTemplate {
            name: "SkillData".to_owned(),
            ..template(&json!({ "key": "hitTimeMultiplier", "value": 2 }), &tags)
        };
        let Some((m, _)) = template_mod(&t, 0.0) else {
            unreachable!("Skill tag must not drop the modifier");
        };
        // Upstream `EvalMod` ignores the unknown `Skill` tag, so no tag remains.
        assert_eq!(m.tags, [] as [ModTag; 0]);
    }

    #[test]
    fn skill_part_tag_gates_on_the_selected_part() {
        use pob_core::mod_db::{EvalConfig, ModDB, ModStore};

        let sum = |tags: &serde_json::Value, part: Option<u32>| {
            let t = StatModTemplate {
                name: "Damage".to_owned(),
                mod_type: "BASE".to_owned(),
                ..template(&json!(10), tags)
            };
            let Some((m, _)) = template_mod(&t, 0.0) else {
                unreachable!("SkillPart tag must convert");
            };
            let mut db = ModDB::new();
            db.add_mod(m);
            let cfg = EvalConfig {
                skill_part: part,
                ..EvalConfig::default()
            };
            db.sum(ModType::Base, &["Damage"], &cfg)
        };
        let single = json!([{ "type": "SkillPart", "skillPart": 2 }]);
        let list = json!([{ "type": "SkillPart", "skillPartList": [1, 3] }]);
        let negated = json!([{ "type": "SkillPart", "skillPart": 1, "neg": true }]);
        assert_eq!(sum(&single, Some(1)), 0.0);
        assert_eq!(sum(&single, Some(2)), 10.0);
        assert_eq!(sum(&list, Some(1)), 10.0);
        assert_eq!(sum(&list, Some(2)), 0.0);
        assert_eq!(sum(&negated, Some(1)), 0.0);
        assert_eq!(sum(&negated, Some(2)), 10.0);
        // Skills without parts have no `skillPart`: a positive tag never matches.
        assert_eq!(sum(&single, None), 0.0);
    }
}
