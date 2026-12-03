//! Active skill and support gems (`CalcActiveSkill.lua` and `CalcTools.lua` upstream): stat
//! interpolation, `SkillStatMap` templates, and support gem linking.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_core::mod_db::{
    EvalConfig, KeywordFlags, Mod, ModFlags, ModStore, ModTag, ModType, ModValue, MultiplierTag,
};
use pob_data_gen::constants::{GameConstantsBundle, SkillStatMapping, StatModTemplate, StatTag};
use pob_data_gen::game_data::{GameDataBundle, SkillDef, StatSetDef};
use serde_json::Value;

use super::output::CalcOutput;
use super::setup::Env;
use super::skill_map;

/// The skill that the build marks as main skill, with the gems of its socket group.
pub(super) struct MainSkill<'a> {
    pub skill: &'a SkillDef,
    /// Gem instance of the skill. `None` for the default attack.
    pub gem: Option<&'a GemSpec>,
    /// Gems of the socket group, which can link supports. Empty for the default attack.
    pub group_gems: &'a [GemSpec],
}

/// Skill that a build without an active skill uses (`MeleeUnarmedPlayer` upstream).
const DEFAULT_ATTACK: &str = "MeleeUnarmedPlayer";

/// Returns the default attack, which upstream `CalcSetup` adds when no main skill exists.
pub(super) fn default_attack(data: &GameDataBundle) -> Option<MainSkill<'_>> {
    Some(MainSkill {
        skill: data.skill_by_id(DEFAULT_ATTACK)?,
        gem: None,
        group_gems: &[],
    })
}

/// Modifiers and data that the main skill and its supports add.
#[derive(Debug, Default)]
pub(super) struct SkillSetup {
    /// Modifiers for the skill modifier list.
    pub mods: Vec<Mod>,
    /// `SkillData` entries, for example `FireMin`.
    pub data: BTreeMap<String, f64>,
    /// Skill types of the active skill, including the types that supports add.
    pub types: BTreeSet<String>,
    /// Names of the linked support gems.
    pub supports: Vec<String>,
}

/// Resolves the skill of a gem instance.
pub(super) fn gem_skill<'a>(data: &'a GameDataBundle, gem: &GemSpec) -> Option<&'a SkillDef> {
    let by_id = gem.skill_id.as_deref().and_then(|id| data.skill_by_id(id));
    by_id.or_else(|| {
        let gem_def = data.gem_by_name(&gem.name_spec)?;
        data.skill_for_gem(gem_def)
    })
}

/// Finds the main skill: the main active gem of the main socket group of the active skill set.
pub(super) fn find_main_skill<'a>(
    doc: &'a BuildDocument,
    data: &'a GameDataBundle,
) -> Option<MainSkill<'a>> {
    let set = doc
        .skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set)
        .or_else(|| doc.skill_sets.first())?;
    let group: &SkillGroup = set.groups.get(
        usize::try_from(doc.meta.main_socket_group)
            .ok()?
            .checked_sub(1)?,
    )?;
    let index = usize::try_from(group.main_active_skill)
        .ok()?
        .checked_sub(1)?;
    group
        .gems
        .iter()
        .filter(|gem| gem.enabled)
        .filter_map(|gem| {
            let skill = gem_skill(data, gem)?;
            (!skill.is_support).then_some(MainSkill {
                skill,
                gem: Some(gem),
                group_gems: &group.gems,
            })
        })
        .nth(index)
}

/// Returns the level definition that applies at `level`: the exact level, else the highest below.
fn level_requirement(skill: &SkillDef, level: u32) -> f64 {
    let exact = skill.levels.iter().find(|l| l.level == level);
    exact
        .or_else(|| skill.levels.iter().rfind(|l| l.level <= level))
        .or_else(|| skill.levels.first())
        .map_or(1.0, |l| f64::from(l.level_requirement))
}

/// Value of a stat with effectiveness interpolation (type 3).
fn effectiveness_value(set: &StatSetDef, actor_level: f64, raw: f64, base: f64) -> f64 {
    let incremental = set.incremental_effectiveness.unwrap_or(0.0);
    let available =
        base * set.base_effectiveness.unwrap_or(1.0) * (1.0 + incremental * (actor_level - 1.0));
    (available * raw).round()
}

/// Value of a stat with linear interpolation between two levels (type 2).
fn linear_value(skill: &SkillDef, set: &StatSetDef, index: usize, level: u32, actor: f64) -> f64 {
    let mut ordered: Vec<_> = set.levels.iter().collect();
    ordered.sort_by_key(|l| l.level);
    let Some(current) = ordered.iter().position(|l| l.level == level) else {
        return 1.0;
    };
    let value_of = |i: usize| ordered[i].values.get(index).copied().unwrap_or(1.0);
    let next = (current + 1).min(ordered.len() - 1);
    if next == current {
        return value_of(current).round();
    }
    let next_req = level_requirement(skill, ordered[next].level);
    let prev_req = level_requirement(skill, ordered[next - 1].level);
    let (prev, last) = (value_of(next - 1), value_of(next));
    if (next_req - prev_req).abs() < f64::EPSILON {
        return prev.round();
    }
    (prev + (last - prev) * (actor - prev_req) / (next_req - prev_req)).round()
}

/// Stat values of a skill instance at `level` (`calcLib.buildSkillInstanceStats`).
pub(super) fn instance_stats(
    skill: &SkillDef,
    set: &StatSetDef,
    level: u32,
    effectiveness_base: f64,
) -> BTreeMap<String, f64> {
    let level_def = set
        .levels
        .iter()
        .find(|l| l.level == level)
        .or_else(|| set.levels.first());
    let own_actor = level_requirement(skill, level);
    let mut stats = BTreeMap::new();
    for (index, key) in set.stat_keys.iter().enumerate() {
        let raw = level_def
            .and_then(|l| l.values.get(index).copied())
            .unwrap_or(1.0);
        let kind = level_def.and_then(|l| l.stat_interpolation.get(index).copied());
        let actor = if set.levels.len() < 5 {
            own_actor
        } else {
            level_def.and_then(|l| l.actor_level).unwrap_or(own_actor)
        };
        let value = match kind {
            Some(3) => effectiveness_value(set, actor, raw, effectiveness_base),
            Some(2) => linear_value(skill, set, index, level, actor),
            _ => raw,
        };
        *stats.entry(key.clone()).or_insert(0.0) += value;
    }
    for constant in &set.constant_stats {
        *stats.entry(constant.key.clone()).or_insert(0.0) += constant.value;
    }
    stats
}

/// Result of the conversion of one template tag.
#[expect(
    clippy::large_enum_variant,
    reason = "The value lives for one call, so boxing only adds an allocation."
)]
enum TagOut {
    Keep(ModTag),
    Drop,
    Reject,
}

fn text<'a>(tag: &'a StatTag, key: &str) -> Option<&'a str> {
    tag.fields.get(key).and_then(Value::as_str)
}

fn names(tag: &StatTag, key: &str) -> Vec<String> {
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

/// Converts a template tag. Skill type tags resolve at once against the skill types.
fn convert_tag(tag: &StatTag, types: &BTreeSet<String>) -> TagOut {
    let neg = tag.fields.get("neg").and_then(Value::as_bool) == Some(true);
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
        "Multiplier"
            if tag
                .fields
                .keys()
                .all(|k| matches!(k.as_str(), "type" | "var")) =>
        {
            text(tag, "var").map_or(TagOut::Reject, |var| {
                TagOut::Keep(ModTag::Multiplier(MultiplierTag {
                    var: var.to_owned(),
                    ..MultiplierTag::default()
                }))
            })
        }
        "SkillType" => {
            let mut wanted = names(tag, "skillTypeList");
            wanted.extend(text(tag, "skillType").map(str::to_owned));
            let present = wanted.iter().any(|t| types.contains(t));
            if present == neg {
                TagOut::Reject
            } else {
                TagOut::Drop
            }
        }
        "ActorCondition" => match (text(tag, "actor"), text(tag, "var")) {
            (Some(actor), Some(var)) => TagOut::Keep(ModTag::ActorCondition {
                actor: Some(actor.to_owned()),
                var: Some(var.to_owned()),
                neg,
            }),
            _ => TagOut::Reject,
        },
        "PerStat" => match (text(tag, "stat"), number(tag, "div")) {
            (Some(stat), div) => TagOut::Keep(ModTag::PerStat(pob_core::mod_db::PerStatTag {
                stat: stat.to_owned(),
                div: Some(div.unwrap_or(1.0)),
                ..pob_core::mod_db::PerStatTag::default()
            })),
            _ => TagOut::Reject,
        },
        "GlobalEffect" | "GemTag" => TagOut::Drop,
        _ => TagOut::Reject,
    }
}

fn mod_type(name: &str) -> Option<ModType> {
    Some(match name {
        "BASE" => ModType::Base,
        "INC" => ModType::Inc,
        "MORE" => ModType::More,
        "FLAG" => ModType::Flag,
        "OVERRIDE" => ModType::Override,
        "MAX" => ModType::Max,
        _ => return None,
    })
}

/// Where the templates of one stat go.
struct Sink<'a> {
    source: &'a str,
    types: &'a BTreeSet<String>,
    setup: &'a mut SkillSetup,
}

impl Sink<'_> {
    /// Adds the modifier of one template with the scaled stat `value`.
    fn add_template(&mut self, template: &StatModTemplate, value: f64) {
        if template.name == "SkillData" && template.mod_type == "LIST" {
            if let Some(key) = template.value.get("key").and_then(Value::as_str) {
                let fixed = template.value.get("value").and_then(Value::as_f64);
                self.setup
                    .data
                    .insert(key.to_owned(), fixed.unwrap_or(value));
            }
            return;
        }
        let Some(kind) = mod_type(&template.mod_type) else {
            return;
        };
        let mut tags = Vec::new();
        for tag in &template.tags {
            match convert_tag(tag, self.types) {
                TagOut::Keep(t) => tags.push(t),
                TagOut::Drop => {}
                TagOut::Reject => return,
            }
        }
        let value = match &template.value {
            Value::Null => ModValue::Number(value),
            Value::Number(n) => ModValue::Number(n.as_f64().unwrap_or(0.0)),
            Value::Bool(b) => ModValue::Bool(*b),
            _ => return,
        };
        let mut m = Mod::new(&template.name, kind, value).with_source(self.source);
        m.flags = ModFlags::from_bits(u64::from(template.flags));
        m.keyword_flags = KeywordFlags::from_bits(u64::from(template.keyword_flags));
        m.tags = tags;
        self.setup.mods.push(m);
    }

    /// Adds the modifiers that a stat value maps to.
    fn add_stat(&mut self, mapping: &SkillStatMapping, stat_value: f64) {
        let value = mapping.scaled_value(stat_value);
        for template in &mapping.mods {
            self.add_template(template, value);
        }
        for group in &mapping.groups {
            let value = group.scaled_value(stat_value);
            for template in &group.mods {
                self.add_template(template, value);
            }
        }
    }
}

/// Skill flags that a mapping can require (`skillFlag`).
fn skill_flags(types: &BTreeSet<String>) -> BTreeSet<String> {
    let mut flags: BTreeSet<String> = types.iter().map(|t| t.to_lowercase()).collect();
    if ["Attack", "Damage", "Projectile"]
        .iter()
        .any(|t| types.contains(*t))
    {
        flags.insert("hit".to_owned());
    }
    flags
}

/// Adds the mapped modifiers of `stats`. A table entry of the skill goes before the shared map.
fn merge_stats(
    skill: &SkillDef,
    stats: &BTreeMap<String, f64>,
    constants: &GameConstantsBundle,
    sink: &mut Sink<'_>,
) {
    let flags = skill_flags(sink.types);
    let allowed = |m: &SkillStatMapping| m.skill_flag.as_ref().is_none_or(|f| flags.contains(f));
    for (stat, value) in stats {
        let own = skill_map::entries(&skill.id, stat);
        if own.is_empty() {
            let mapping = constants.skill_stat(stat);
            if let Some(mapping) = mapping.filter(|m| allowed(m)) {
                sink.add_stat(mapping, *value);
            }
        }
        for entry in own {
            sink.setup.mods.push(entry.to_mod(*value, sink.source));
        }
    }
}

/// Returns whether `support` can support a skill with `types`
/// (`canGrantedEffectSupportActiveSkill`).
fn can_support(support: &SkillDef, types: &BTreeSet<String>) -> bool {
    if support
        .exclude_skill_types
        .iter()
        .any(|t| types.contains(t))
    {
        return false;
    }
    let mut stack: Vec<bool> = Vec::new();
    for token in &support.require_skill_types {
        match token.as_str() {
            "AND" | "OR" => {
                let (b, a) = (stack.pop().unwrap_or(false), stack.pop().unwrap_or(false));
                stack.push(if token == "AND" { a && b } else { a || b });
            }
            "NOT" => {
                let a = stack.pop().unwrap_or(false);
                stack.push(!a);
            }
            name => stack.push(types.contains(name)),
        }
    }
    stack.last().copied().unwrap_or(true)
}

/// Level of a gem instance with `bonus` levels, kept inside the levels that the skill defines.
pub(super) fn gem_level(skill: &SkillDef, gem: Option<&GemSpec>, bonus: f64) -> u32 {
    let wanted = f64::from(gem.and_then(|g| g.level).unwrap_or(1)) + bonus;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "The value is clamped to 1..=40."
    )]
    let wanted = wanted.clamp(1.0, 40.0).round() as u32;
    let highest = skill.levels.iter().map(|l| l.level).max().unwrap_or(1);
    wanted.min(highest).max(1)
}

/// Builds the modifiers of the main skill and the supports of its socket group.
pub(super) fn build(
    main: &MainSkill<'_>,
    data: &GameDataBundle,
    constants: &GameConstantsBundle,
    level_bonus: f64,
) -> SkillSetup {
    let mut setup = SkillSetup {
        types: main.skill.skill_types.iter().cloned().collect(),
        ..SkillSetup::default()
    };
    let base = constants
        .game_constants
        .get("SkillDamageBaseEffectiveness")
        .copied()
        .unwrap_or(1.0);
    let mut linked = Vec::new();
    for gem in main.group_gems.iter().filter(|g| g.enabled) {
        let Some(support) = gem_skill(data, gem).filter(|s| s.is_support) else {
            continue;
        };
        if can_support(support, &setup.types) {
            setup.types.extend(support.add_skill_types.iter().cloned());
            setup.supports.push(support.name.clone());
            linked.push((support, gem));
        }
    }
    let types = setup.types.clone();
    let level = gem_level(main.skill, main.gem, level_bonus);
    let mut all = vec![(main.skill, level)];
    all.extend(linked.iter().map(|(s, g)| (*s, gem_level(s, Some(g), 0.0))));
    for (skill, level) in all {
        let source = format!("Skill:{}", skill.id);
        let mut sink = Sink {
            source: &source,
            types: &types,
            setup: &mut setup,
        };
        if let Some(set) = skill.stat_sets.first() {
            let stats = instance_stats(skill, set, level, base);
            merge_stats(skill, &stats, constants, &mut sink);
        }
    }
    setup
}

/// Spirit that the enabled persistent skills reserve (`SpiritReserved` upstream), rounded up for
/// each skill after the reservation efficiency.
pub(super) fn reserve_spirit(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    out: &mut CalcOutput,
) {
    let Some(set) = doc
        .skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set)
        .or_else(|| doc.skill_sets.first())
    else {
        return;
    };
    let mut reserved = 0.0;
    for gem in set
        .groups
        .iter()
        .filter(|g| g.enabled)
        .flat_map(|g| &g.gems)
    {
        let Some(skill) = gem_skill(data, gem).filter(|s| !s.is_support && gem.enabled) else {
            continue;
        };
        let level = gem_level(skill, Some(gem), 0.0);
        let base = skill
            .levels
            .iter()
            .find(|l| l.level == level)
            .and_then(|l| l.reservation.get("spiritReservationFlat"))
            .copied()
            .unwrap_or(0.0);
        if base > 0.0 {
            let cfg = EvalConfig {
                skill_name: Some(skill.name.clone()),
                skill_id: Some(skill.id.clone()),
                ..EvalConfig::default()
            };
            let efficiency = env
                .db
                .sum(ModType::Inc, &["SpiritReservationEfficiency"], &cfg);
            reserved += (base / (1.0 + efficiency / 100.0)).ceil();
        }
    }
    let total = out.number("Spirit").unwrap_or(0.0);
    out.set("SpiritReserved", reserved);
    out.set("SpiritUnreserved", total - reserved);
    if total > 0.0 {
        out.set("SpiritReservedPercent", reserved / total * 100.0);
        out.set(
            "SpiritUnreservedPercent",
            (total - reserved) / total * 100.0,
        );
    }
}
