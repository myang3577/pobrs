//! Modifier tag note formatting (`CalcBreakdownControl:AddModSection`).

use pob_core::Game;
use pob_core::breakdown::ModMetadata;
use pob_core::mod_db::{ModTag, ModType};
use pob_data_gen::game_data::GameDataBundle;

use super::mod_table::{format_general, format_mod_base, format_mod_name};

pub(super) fn format_notes(
    game: Game,
    mod_type: ModType,
    meta: &ModMetadata,
    data: &GameDataBundle,
) -> String {
    let mut base_val = meta
        .raw_value
        .map_or_default(|val| format!("{} ", format_mod_base(mod_type, val)));
    let mut notes = Vec::new();
    for tag in &meta.tags {
        let desc = format_tag(game, tag, mod_type, meta.raw_value, &mut base_val, data);
        if !desc.is_empty() {
            notes.push(desc);
        }
    }
    notes.join(", ")
}

fn format_var_list(single: &str, list: &[String]) -> String {
    if list.is_empty() {
        format_mod_name(single)
    } else {
        format_mod_name(&list.join(" / "))
    }
}

fn capitalize_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

const fn neg_prefix(neg: bool) -> &'static str {
    if neg { "Not " } else { "" }
}

fn format_tag(
    game: Game,
    tag: &ModTag,
    mod_type: ModType,
    raw_value: Option<f64>,
    base_val: &mut String,
    data: &GameDataBundle,
) -> String {
    if let Some(text) = format_condition_tag(tag) {
        return text;
    }
    if let Some(text) = format_scaling_tag(tag, mod_type, raw_value, base_val) {
        return text;
    }
    if let Some(text) = format_threshold_tag(tag) {
        return text;
    }
    format_skill_or_misc_tag(game, tag, mod_type, data)
}

fn format_condition_tag(tag: &ModTag) -> Option<String> {
    let text = match tag {
        ModTag::Condition { var, neg } => {
            format!("Condition: {}{}", neg_prefix(*neg), format_mod_name(var))
        }
        ModTag::ConditionList { var_list, neg } => format!(
            "Condition: {}{}",
            neg_prefix(*neg),
            format_mod_name(&var_list.join(" / "))
        ),
        ModTag::ActorCondition { actor, var, neg } => {
            let actor_prefix = actor
                .as_deref()
                .map_or_default(|a| format!("{} ", capitalize_first(a)));
            let cond = var.as_deref().map_or_else(String::new, |v| {
                format!(": {}{}", neg_prefix(*neg), format_mod_name(v))
            });
            format!("{actor_prefix}Condition{cond}")
        }
        ModTag::ActorConditionList {
            actor,
            var_list,
            neg,
        } => format!(
            "{} Condition: {}{}",
            capitalize_first(actor),
            neg_prefix(*neg),
            format_mod_name(&var_list.join(" / "))
        ),
        _ => return None,
    };
    Some(text)
}

fn scaling_base(
    mod_type: ModType,
    base: f64,
    raw_value: Option<f64>,
    base_val: &mut String,
) -> String {
    if base == 0.0 {
        std::mem::take(base_val)
    } else {
        format!(
            "{} + {} ",
            format_mod_base(mod_type, base),
            format_general(raw_value.unwrap_or(0.0).abs())
        )
    }
}

fn format_scaling_tag(
    tag: &ModTag,
    mod_type: ModType,
    raw_value: Option<f64>,
    base_val: &mut String,
) -> Option<String> {
    let text = match tag {
        ModTag::Multiplier(m) => {
            let base = scaling_base(mod_type, m.base, raw_value, base_val);
            let div = m.div.map_or_default(|d| format!("{} ", format_general(d)));
            format!("{base}per {div}{}", format_var_list(&m.var, &m.var_list))
        }
        ModTag::PerStat(p) => {
            let base = scaling_base(mod_type, p.base, raw_value, base_val);
            let div = format_general(p.div.unwrap_or(1.0));
            let actor = p.actor.as_deref().map_or_default(|a| format!("{a} "));
            format!(
                "{base}per {div} {actor}{}",
                format_var_list(&p.stat, &p.stat_list)
            )
        }
        ModTag::PercentStat(p) => {
            let pct = raw_value.unwrap_or(0.0) * p.percent.unwrap_or(1.0);
            let base = if p.base == 0.0 {
                format_mod_base(mod_type, pct)
            } else {
                format!(
                    "{} + {} ",
                    format_mod_base(mod_type, p.base),
                    format_general(pct.abs())
                )
            };
            base_val.clear();
            let actor = p.actor.as_deref().map_or_default(|a| format!("{a} "));
            let stat = p
                .percent_var
                .as_deref()
                .map_or_else(|| format_var_list(&p.stat, &p.stat_list), format_mod_name);
            format!("{base}% of {actor}{stat}")
        }
        _ => return None,
    };
    Some(text)
}

fn format_threshold_tag(tag: &ModTag) -> Option<String> {
    let text = match tag {
        ModTag::MultiplierThreshold(m) => {
            let cmp = if m.upper { " <= " } else { " >= " };
            let rhs = m
                .threshold
                .map(format_general)
                .or_else(|| m.threshold_var.as_deref().map(format_mod_name))
                .unwrap_or_default();
            format!("If {}{cmp}{rhs}", format_var_list(&m.var, &m.var_list))
        }
        ModTag::StatThreshold(s) => {
            let cmp = if s.upper { " <= " } else { " >= " };
            let rhs = s
                .threshold_stat
                .as_deref()
                .map_or_else(|| format_general(s.threshold), format_mod_name);
            format!("If {}{cmp}{rhs}", format_mod_name(&s.stat))
        }
        ModTag::StatSumThreshold {
            stat_list,
            threshold,
        } => format!(
            "If {} >= {}",
            format_mod_name(&stat_list.join(" / ")),
            format_general(*threshold)
        ),
        _ => return None,
    };
    Some(text)
}

fn resolve_skill_type_name(game: Game, id: u32, data: &GameDataBundle) -> String {
    match game {
        Game::Poe1 => pob_poe1::calc::skill_type_name(id, data)
            .map_or_else(|| "?".to_owned(), format_mod_name),
        Game::Poe2 => pob_poe2::calc::skill_type_name(id, data)
            .or_else(|| poe2_skill_type_in_data(id, data))
            .map_or_else(|| id.to_string(), format_mod_name),
    }
}

fn poe2_skill_type_in_data(id: u32, data: &GameDataBundle) -> Option<&str> {
    data.skills.iter().find_map(|skill| {
        skill
            .skill_types
            .iter()
            .chain(&skill.require_skill_types)
            .chain(&skill.add_skill_types)
            .chain(&skill.exclude_skill_types)
            .chain(&skill.minion_skill_types)
            .find(|name| pob_poe2::calc::skill_type_id(name) == id)
            .map(String::as_str)
    })
}

fn format_skill_or_misc_tag(
    game: Game,
    tag: &ModTag,
    mod_type: ModType,
    data: &GameDataBundle,
) -> String {
    match tag {
        ModTag::SkillName(s) => format!("Skill: {}", s.skill_names.join(" / ")),
        ModTag::SkillId { skill_id } => {
            let name = data
                .skill_by_id(skill_id)
                .map_or_else(|| skill_id.clone(), |skill| skill.name.clone());
            format!("Skill: {name}")
        }
        ModTag::SkillType { skill_type, neg } => {
            let name = resolve_skill_type_name(game, *skill_type, data);
            format!("Skill type: {}{name}", neg_prefix(*neg))
        }
        ModTag::SkillTypeList { skill_types, neg } => {
            let joined: Vec<String> = skill_types
                .iter()
                .map(|&id| resolve_skill_type_name(game, id, data))
                .collect();
            format!("Skill type: {}{}", neg_prefix(*neg), joined.join(" / "))
        }
        ModTag::BaseFlag { base_flag, neg } => {
            format!(
                "Base flag: {}{}",
                neg_prefix(*neg),
                format_mod_name(base_flag)
            )
        }
        ModTag::SlotNumber { num } => format!("When in slot #{num}"),
        ModTag::GlobalEffect { effect_type, .. } => format_mod_name(effect_type),
        ModTag::Limit {
            limit,
            limit_var,
            neg,
        } => format_limit_tag(mod_type, *limit, limit_var.as_deref(), *neg),
        _ => format_static_tag(tag).to_owned(),
    }
}

fn format_limit_tag(
    mod_type: ModType,
    limit: Option<f64>,
    limit_var: Option<&str>,
    neg: bool,
) -> String {
    let bound = match (limit_var, limit) {
        (Some(var), _) if neg => format!("-{}", format_mod_name(var)),
        (Some(var), _) => format_mod_name(var),
        (None, Some(lim)) => format_mod_base(mod_type, if neg { -lim } else { lim }),
        (None, None) => String::new(),
    };
    format!("Limited to {bound}")
}

const fn format_static_tag(tag: &ModTag) -> &'static str {
    match tag {
        ModTag::ItemCondition(_) => "Item Condition",
        ModTag::SocketedIn(_) => "Socketed In",
        ModTag::ModFlagOr { .. } => "Mod Flag Or",
        ModTag::KeywordFlagAnd { .. } => "Keyword Flag And",
        ModTag::SkillPart { .. } => "Skill Part",
        ModTag::SlotName { .. } | ModTag::SlotNameList { .. } => "Slot Name",
        ModTag::DistanceRamp { .. } => "Distance Ramp",
        ModTag::MeleeProximity { .. } => "Melee Proximity",
        ModTag::GlobalLimit { .. } => "Global Limit",
        ModTag::Unscalable => "Unscalable",
        _ => "",
    }
}
