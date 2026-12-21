//! Converts `PoE` 2 `SkillStatMap` and per-skill `statMap` templates into `ModDB` modifiers.

mod skill_type_names;
pub(super) mod tags;
#[cfg(test)]
mod tests;

pub use skill_type_names::skill_type_name;

use std::collections::{BTreeMap, BTreeSet};

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModTag, ModType, ModValue};
use pob_data_gen::constants::{Poe2Constants, SkillStatMapping, StatModTemplate};
use pob_data_gen::game_data::StatSetDef;
use serde_json::Value;

use super::skill::{EffectScope, GlobalMod, SkillSetup};
use tags::{build_tags_for, flag_field};
pub(super) use tags::{names, text};

struct GlobalEffectInfo {
    effect_type: String,
    effect_name: String,
    effect_cond: Option<String>,
    unscalable: bool,
    scope: EffectScope,
    remnant: bool,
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
    let scope = EffectScope {
        not_player: flag_field(tag, "applyNotPlayer"),
        minions: flag_field(tag, "applyMinions"),
    };
    let remnant = flag_field(tag, "remnant");
    Some(GlobalEffectInfo {
        effect_type,
        effect_name,
        effect_cond,
        unscalable,
        scope,
        remnant,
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

/// The value of a modifier. The value of a stat replaces the number of the template
/// (`mergeLevelMod`), and a modifier without a stat keeps the number of its template.
fn convert_mod_val(kind: ModType, tpl_val: &Value, stat_value: Option<f64>) -> Option<ModValue> {
    let value = stat_value.unwrap_or(0.0);
    match tpl_val {
        Value::Null if kind == ModType::Flag => Some(ModValue::Bool(value != 0.0)),
        Value::Null => Some(ModValue::Number(value)),
        Value::Number(n) if kind == ModType::Flag => {
            Some(ModValue::Bool(n.as_f64().unwrap_or(0.0) != 0.0))
        }
        Value::Number(_) if stat_value.is_some() => Some(ModValue::Number(value)),
        Value::Number(n) => Some(ModValue::Number(n.as_f64().unwrap_or(0.0))),
        Value::Bool(b) => Some(ModValue::Bool(*b)),
        _ => None,
    }
}

/// The number that upstream keeps as the value of a `FLAG` modifier, which is true. A modifier of a
/// stat takes the value of the stat (`mergeLevelMod`).
fn flag_number(kind: ModType, tpl_val: &Value, stat_value: Option<f64>) -> Option<f64> {
    match tpl_val {
        _ if kind != ModType::Flag => None,
        _ if stat_value.is_some() => stat_value,
        Value::Number(n) => n.as_f64(),
        _ => None,
    }
}

/// Converts fixed modifier templates (such as `MinionDef.mod_list`) into `ModDB` modifiers.
pub(super) fn convert_static_mods(templates: &[StatModTemplate], source: &str) -> Vec<Mod> {
    let empty_types = BTreeSet::new();
    templates
        .iter()
        .filter_map(|tpl| {
            let kind = ModType::from_pob_name(&tpl.mod_type)?;
            let mod_val = if kind == ModType::List {
                skill_data_entry(tpl)?
            } else {
                convert_mod_val(kind, &tpl.value, None)?
            };
            let tags = build_tags_for(tpl, &empty_types, false)?;
            Some(make_mod(&tpl.name, kind, mod_val, source, tpl, tags))
        })
        .collect()
}

/// The `{key, value}` entry of a fixed numeric `SkillData` template, which
/// `SkillSetup::apply_skill_data` reads.
fn skill_data_entry(template: &StatModTemplate) -> Option<ModValue> {
    if template.name != "SkillData" {
        return None;
    }
    let key = template.value.get("key")?.as_str()?;
    let value = template.value.get("value")?.as_f64()?;
    Some(ModValue::ListEntry(BTreeMap::from([
        ("key".to_owned(), ModValue::Text(key.to_owned())),
        ("value".to_owned(), ModValue::Number(value)),
    ])))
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

    fn push_global(
        &mut self,
        info: GlobalEffectInfo,
        template: &StatModTemplate,
        (kind, mod_val, stat_value): (ModType, ModValue, Option<f64>),
        mut tags: Vec<ModTag>,
        scalar: Option<String>,
    ) {
        // The tag keeps the name and the place of the data, which an export of the buffs writes.
        let index = template
            .tags
            .iter()
            .position(|tag| tag.tag_type == "GlobalEffect")
            .unwrap_or(0);
        let data_name = template
            .tags
            .get(index)
            .and_then(|tag| text(tag, "effectName"))
            .unwrap_or_default();
        tags.insert(
            index.min(tags.len()),
            ModTag::GlobalEffect {
                effect_type: info.effect_type.clone(),
                effect_name: data_name.to_owned(),
            },
        );
        if info.unscalable {
            tags.push(ModTag::Unscalable);
        }
        // A buff keeps the number of a flag: the buff lists show it, and a merge of two buffs
        // keeps the greater one (`mergeBuff`).
        let mod_val =
            flag_number(kind, &template.value, stat_value).map_or(mod_val, ModValue::Number);
        let modifier = make_mod(&template.name, kind, mod_val, self.source, template, tags);
        self.setup.global_mods.push(GlobalMod {
            effect_type: info.effect_type,
            effect_name: info.effect_name,
            effect_cond: info.effect_cond,
            scope: info.scope,
            remnant: info.remnant,
            from_active_skill: self.is_active_skill,
            modifier,
            scalar,
            raw_tags: template.tags.clone(),
        });
    }

    fn add_template(&mut self, stat_key: Option<&str>, template: &StatModTemplate, value: f64) {
        let global = extract_global_effect(template, self.owner_name);
        if !self.allow_global(stat_key, global.is_some()) {
            return;
        }
        if template.mod_type == "LIST" {
            match template.name.as_str() {
                "SkillData" => return self.add_skill_data(template, stat_key.map(|_| value)),
                "SupportedGemProperty" => return,
                "ExtraMinionSkill" => {
                    let id = template.value.get("skillId").and_then(Value::as_str);
                    self.setup.extra_minion_skills.extend(id.map(str::to_owned));
                    return;
                }
                "MinionModifier" | "TriggeredSkillMod" => {
                    return self.add_nested_template(template, stat_key.map(|_| value), global);
                }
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
        let Some(tags) = self.build_tags(template, global.is_some()) else {
            return;
        };
        let Some(mod_val) = convert_mod_val(kind, &template.value, stat_key.map(|_| value)) else {
            return;
        };
        if let Some(info) = global {
            self.push_global(
                info,
                template,
                (kind, mod_val, stat_key.map(|_| value)),
                tags,
                scalar,
            );
            return;
        }
        let m = make_mod(&template.name, kind, mod_val, self.source, template, tags);
        if let Some(name) = scalar {
            self.setup.scaled_mods.push((self.setup.mods.len(), name));
        }
        self.setup.mods.push(m);
    }

    /// Converts a list entry that holds a modifier for the minions of the skill
    /// (`CalcPerform.lua` `addMinionModifiers`) or for the skills that it triggers.
    fn add_nested_template(
        &mut self,
        template: &StatModTemplate,
        stat_value: Option<f64>,
        global: Option<GlobalEffectInfo>,
    ) {
        let Some(outer_tags) = self.build_tags(template, global.is_some()) else {
            return;
        };
        let Some(Ok(inner)) = template
            .value
            .get("mod")
            .cloned()
            .map(serde_json::from_value::<StatModTemplate>)
        else {
            return;
        };
        let Some(kind) = ModType::from_pob_name(&inner.mod_type).filter(|&k| k != ModType::List)
        else {
            return;
        };
        let Some(mod_val) = convert_mod_val(kind, &inner.value, stat_value) else {
            return;
        };
        let Some(inner_tags) = self.build_tags(&inner, false) else {
            return;
        };
        let inner_mod = make_mod(&inner.name, kind, mod_val, self.source, &inner, inner_tags);
        let Ok(json) = serde_json::to_string(&inner_mod) else {
            return;
        };
        let mut entry = BTreeMap::from([("mod".to_owned(), ModValue::Text(json))]);
        if let Some(minion_type) = template.value.get("type").and_then(Value::as_str) {
            entry.insert("type".to_owned(), ModValue::Text(minion_type.to_owned()));
        }
        let mod_val = ModValue::ListEntry(entry);
        if let Some(info) = global {
            self.push_global(
                info,
                template,
                (ModType::List, mod_val, None),
                outer_tags,
                None,
            );
        } else {
            let m = make_mod(
                &template.name,
                ModType::List,
                mod_val,
                self.source,
                template,
                outer_tags,
            );
            if template.name == "MinionModifier" {
                self.setup.minion_mods.push(m);
            } else {
                self.setup.mods.push(m);
            }
        }
    }

    fn build_tags(&self, template: &StatModTemplate, is_global: bool) -> Option<Vec<ModTag>> {
        build_tags_for(template, self.types, is_global)
    }

    /// Sets the data of the skill. The value of the stat replaces the value of the template
    /// (`mergeLevelMod`), and a base modifier has no stat.
    fn add_skill_data(&mut self, template: &StatModTemplate, stat_value: Option<f64>) {
        let Some(tags) = self.build_tags(template, false) else {
            return;
        };
        if let Some(key) = template.value.get("key").and_then(Value::as_str) {
            let literal = match template.value.get("value") {
                Some(Value::Bool(b)) => Some(if *b { 1.0 } else { 0.0 }),
                Some(v) => v.as_f64(),
                None => None,
            };
            // In Lua, a stat value of 0 also sets a flag.
            let value = stat_value
                .filter(|value| *value != 0.0)
                .or(literal)
                .or(stat_value)
                .unwrap_or(0.0);
            if let Some(text) = template.value.get("value").and_then(Value::as_str) {
                self.setup.text_data.insert(key.to_owned(), text.to_owned());
            } else if tags.is_empty() {
                self.setup.data.insert(key.to_owned(), value);
            } else {
                // `SkillSetup::apply_skill_data` evaluates the tags.
                let entry = BTreeMap::from([
                    ("key".to_owned(), ModValue::Text(key.to_owned())),
                    ("value".to_owned(), ModValue::Number(value)),
                ]);
                let value = ModValue::ListEntry(entry);
                let kind = ModType::List;
                let m = make_mod("SkillData", kind, value, self.source, template, tags);
                self.setup.mods.push(m);
            }
        }
    }

    /// Adds the skill flags of a stat.
    fn add_stat_flags(&mut self, mapping: &SkillStatMapping, stat_value: f64) {
        if self.is_active_skill
            && !self.only_globals
            && stat_value != 0.0
            && let Some(ailment) = &mapping.fake_hit_ailment
        {
            self.setup.skill_flags.insert("fakeHit".to_owned());
            self.setup
                .text_data
                .insert("fakeHitAilment".to_owned(), ailment.clone());
        }
        if stat_value != 0.0
            && !self.only_globals
            && let Some(flag) = &mapping.skill_flag
        {
            self.setup.skill_flags.insert(flag.clone());
        }
    }

    /// Adds the modifiers of a stat.
    fn add_stat_mods(&mut self, stat_key: &str, mapping: &SkillStatMapping, stat_value: f64) {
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

/// Adds the mapped modifiers and skill flags of `stats`. The stat set's `stat_map` overrides the
/// modifiers of the shared map. The skill flags come only from the shared map: upstream reads them
/// from the `statMap` of the granted effect (`CalcActiveSkill.lua:603`). In `PoE` 2 data that map
/// is empty and falls back to the shared map (`Data.lua:972-984`, `:1014-1016`).
pub(super) fn merge_stats(
    set: &StatSetDef,
    stats: &BTreeMap<String, f64>,
    constants: &Poe2Constants,
    sink: &mut Sink<'_>,
) {
    for (stat, value) in stats {
        let shared = constants.skill_stat_map.get(stat);
        let own = set.stat_map.get(stat);
        if let Some(mapping) = shared {
            sink.add_stat_flags(mapping, *value);
        }
        if let Some(mapping) = own.or(shared) {
            sink.add_stat_mods(stat, mapping, *value);
        }
    }
}

/// Adds the `baseMods` of `set` (`mod_list:AddList(set.baseMods)`, `CalcActiveSkill.lua:126`).
pub(super) fn merge_base_mods(set: &StatSetDef, sink: &mut Sink<'_>) {
    for template in &set.base_mods {
        sink.add_template(None, template, 0.0);
    }
}
