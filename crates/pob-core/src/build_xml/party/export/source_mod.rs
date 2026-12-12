//! A modifier as upstream `modLib.formatSourceMod` writes it:
//! `value|source|name|type|flags|keywordFlags|tags`.

use crate::Game;
use crate::mod_db::{
    ItemConditionTag, KeywordFlags, Mod, ModFlags, ModTag, ModValue, MultiplierTag,
    MultiplierThresholdTag, PerStatTag, PercentStatTag, SkillNameTag, StatThresholdTag,
};

/// Formats a number as Lua `tostring` does (`%.14g`).
#[must_use]
pub fn lua_tostring(value: f64) -> String {
    if let Some(text) = special_text(value) {
        return text.to_owned();
    }
    // The exponent after the rounding to 14 significant digits selects the notation.
    let scientific = format!("{value:.13e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if !(-4..14).contains(&exponent) {
        let mantissa = trim_fraction(mantissa);
        let sign = if exponent < 0 { '-' } else { '+' };
        return format!("{mantissa}e{sign}{:02}", exponent.abs());
    }
    let decimals = usize::try_from(13 - exponent).unwrap_or(0);
    trim_fraction(&format!("{value:.decimals$}")).to_owned()
}

/// The text of zero, infinity, and `NaN`.
fn special_text(value: f64) -> Option<&'static str> {
    let negative = value.is_sign_negative();
    if value.is_nan() {
        Some(if negative { "-nan" } else { "nan" })
    } else if value.is_infinite() {
        Some(if negative { "-inf" } else { "inf" })
    } else if value == 0.0 {
        Some(if negative { "-0" } else { "0" })
    } else {
        None
    }
}

fn trim_fraction(text: &str) -> &str {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text
    }
}

/// Writes the fields of a tag as `modLib.formatTag` does: `type` first, then the other names in
/// order.
#[must_use]
pub fn format_tag(tag_type: &str, fields: Vec<(String, String)>) -> String {
    let mut fields = fields;
    fields.sort_by(|a, b| a.0.cmp(&b.0));
    std::iter::once(format!("type={tag_type}"))
        .chain(
            fields
                .into_iter()
                .map(|(name, value)| format!("{name}={value}")),
        )
        .collect::<Vec<_>>()
        .join("/")
}

/// Writes a modifier as `modLib.formatSourceMod` does. `global_effect` is the text of its
/// `GlobalEffect` tag, which [`ModTag::GlobalEffect`] does not keep in full. Without it, the tag
/// has the effect type and name only.
#[must_use]
pub fn format_source_mod(m: &Mod, game: Game, global_effect: Option<&str>) -> String {
    let tags: Vec<String> = m
        .tags
        .iter()
        .filter_map(|tag| match tag {
            ModTag::GlobalEffect { .. } if global_effect.is_some() => {
                global_effect.map(str::to_owned)
            }
            _ => tag_text(tag, game),
        })
        .collect();
    let tags = if tags.is_empty() {
        "-".to_owned()
    } else {
        tags.join(",")
    };
    format!(
        "{}|{}|{}|{}|{}|{}|{tags}",
        value_text(&m.value),
        m.source.as_deref().unwrap_or_default(),
        m.name,
        m.mod_type.pob_name(),
        m.flags
            .upstream_names(game)
            .unwrap_or_else(|| "-".to_owned()),
        m.keyword_flags
            .upstream_names()
            .unwrap_or_else(|| "-".to_owned()),
    )
}

/// `modLib.formatValue`.
fn value_text(value: &ModValue) -> String {
    match value {
        ModValue::Number(n) => lua_tostring(*n),
        ModValue::Bool(b) => b.to_string(),
        ModValue::Text(text) => text.clone(),
        ModValue::ListEntry(fields) => {
            let mut names: Vec<&String> = fields.keys().filter(|k| *k != "type").collect();
            names.sort();
            let typed = fields.get("type").map(|_| "type");
            let parts: Vec<String> = typed
                .into_iter()
                .chain(names.into_iter().map(String::as_str))
                .filter_map(|name| {
                    let value = fields.get(name)?;
                    Some(format!("{name}={}", value_text(value)))
                })
                .collect();
            format!("{{{}}}", parts.join("/"))
        }
    }
}

/// The fields of a tag that are not their default.
struct Fields(Vec<(String, String)>);

impl Fields {
    fn new() -> Self {
        Self(Vec::new())
    }

    fn text(mut self, name: &str, value: &str) -> Self {
        if !value.is_empty() {
            self.0.push((name.to_owned(), value.to_owned()));
        }
        self
    }

    fn opt_text(self, name: &str, value: Option<&str>) -> Self {
        self.text(name, value.unwrap_or_default())
    }

    fn number(mut self, name: &str, value: Option<f64>) -> Self {
        if let Some(value) = value {
            self.0.push((name.to_owned(), lua_tostring(value)));
        }
        self
    }

    fn flag(mut self, name: &str, value: bool) -> Self {
        if value {
            self.0.push((name.to_owned(), "true".to_owned()));
        }
        self
    }

    fn list(mut self, name: &str, values: &[String]) -> Self {
        if !values.is_empty() {
            self.0
                .push((name.to_owned(), format!("{{{}}}", values.join(","))));
        }
        self
    }

    fn done(self, tag_type: &str) -> String {
        format_tag(tag_type, self.0)
    }
}

fn nonzero(value: f64) -> Option<f64> {
    (value != 0.0).then_some(value)
}

fn tag_text(tag: &ModTag, game: Game) -> Option<String> {
    let text = match tag {
        ModTag::Condition { var, neg } => Fields::new()
            .text("var", var)
            .flag("neg", *neg)
            .done("Condition"),
        ModTag::ConditionList { var_list, neg } => Fields::new()
            .list("varList", var_list)
            .flag("neg", *neg)
            .done("Condition"),
        ModTag::ActorCondition { actor, var, neg } => Fields::new()
            .opt_text("actor", actor.as_deref())
            .opt_text("var", var.as_deref())
            .flag("neg", *neg)
            .done("ActorCondition"),
        ModTag::ActorConditionList {
            actor,
            var_list,
            neg,
        } => Fields::new()
            .text("actor", actor)
            .list("varList", var_list)
            .flag("neg", *neg)
            .done("ActorCondition"),
        ModTag::Multiplier(tag) => multiplier(tag),
        ModTag::PerStat(tag) => per_stat(tag),
        ModTag::PercentStat(tag) => percent_stat(tag),
        ModTag::StatThreshold(tag) => stat_threshold(tag),
        ModTag::StatSumThreshold {
            stat_list,
            threshold,
        } => Fields::new()
            .list("statList", stat_list)
            .number("threshold", Some(*threshold))
            .done("StatThreshold"),
        ModTag::MultiplierThreshold(tag) => multiplier_threshold(tag),
        ModTag::Limit {
            limit, limit_var, ..
        } => Fields::new()
            .number("limit", *limit)
            .opt_text("limitVar", limit_var.as_deref())
            .done("Limit"),
        ModTag::ItemCondition(tag) => item_condition(tag),
        ModTag::ModFlagOr { mod_flags } => Fields::new()
            .opt_text("modFlags", mod_flags.upstream_names(game).as_deref())
            .done("ModFlagOr"),
        ModTag::KeywordFlagAnd { keyword_flags } => Fields::new()
            .opt_text("keywordFlags", keyword_flags.upstream_names().as_deref())
            .done("KeywordFlagAnd"),
        ModTag::SkillName(tag) => skill_name(tag),
        ModTag::SkillId { skill_id } => Fields::new().text("skillId", skill_id).done("SkillId"),
        ModTag::SkillPart { skill_parts, neg } => {
            let parts: Vec<String> = skill_parts.iter().map(u32::to_string).collect();
            let fields = Fields::new().flag("neg", *neg);
            match parts.as_slice() {
                [one] => fields.text("skillPart", one),
                _ => fields.list("skillPartList", &parts),
            }
            .done("SkillPart")
        }
        ModTag::BaseFlag { base_flag, neg } => Fields::new()
            .text("baseFlag", base_flag)
            .flag("neg", *neg)
            .done("BaseFlag"),
        ModTag::SlotNumber { num } => Fields::new()
            .number("num", Some(f64::from(*num)))
            .done("SlotNumber"),
        ModTag::SlotName { slot_name, neg } => Fields::new()
            .text("slotName", slot_name)
            .flag("neg", *neg)
            .done("SlotName"),
        ModTag::SlotNameList { slot_names, neg } => Fields::new()
            .list("slotNameList", slot_names)
            .flag("neg", *neg)
            .done("SlotName"),
        ModTag::GlobalEffect {
            effect_type,
            effect_name,
        } => Fields::new()
            .text("effectName", effect_name)
            .text("effectType", effect_type)
            .done("GlobalEffect"),
        ModTag::GlobalLimit { limit, key } => Fields::new()
            .number("limit", Some(*limit))
            .text("limitKey", key)
            .done("GlobalLimit"),
        // Upstream keeps `unscalable` in the `GlobalEffect` tag, and the other tags have no text.
        ModTag::Unscalable
        | ModTag::SocketedIn(_)
        | ModTag::SkillType { .. }
        | ModTag::SkillTypeList { .. }
        | ModTag::DistanceRamp { .. }
        | ModTag::MeleeProximity { .. } => return None,
    };
    Some(text)
}

fn multiplier(tag: &MultiplierTag) -> String {
    Fields::new()
        .text("var", &tag.var)
        .list("varList", &tag.var_list)
        .opt_text("actor", tag.actor.as_deref())
        .number("base", nonzero(tag.base))
        .number("div", tag.div)
        .opt_text("divVar", tag.div_var.as_deref())
        .flag("noFloor", tag.no_floor)
        .flag("invert", tag.invert)
        .number("limit", tag.limit)
        .opt_text("limitVar", tag.limit_var.as_deref())
        .opt_text("limitStat", tag.limit_stat.as_deref())
        .opt_text("limitActor", tag.limit_actor.as_deref())
        .flag("limitTotal", tag.limit_total)
        .flag("limitNegTotal", tag.limit_neg_total)
        .done("Multiplier")
}

fn per_stat(tag: &PerStatTag) -> String {
    Fields::new()
        .text("stat", &tag.stat)
        .list("statList", &tag.stat_list)
        .opt_text("actor", tag.actor.as_deref())
        .number("base", nonzero(tag.base))
        .number("div", tag.div)
        .opt_text("divVar", tag.div_var.as_deref())
        .number("limit", tag.limit)
        .opt_text("limitVar", tag.limit_var.as_deref())
        .flag("limitTotal", tag.limit_total)
        .done("PerStat")
}

fn percent_stat(tag: &PercentStatTag) -> String {
    Fields::new()
        .text("stat", &tag.stat)
        .list("statList", &tag.stat_list)
        .opt_text("actor", tag.actor.as_deref())
        .number("percent", tag.percent)
        .opt_text("percentVar", tag.percent_var.as_deref())
        .flag("floor", tag.floor)
        .number("base", nonzero(tag.base))
        .number("limit", tag.limit)
        .opt_text("limitVar", tag.limit_var.as_deref())
        .flag("limitTotal", tag.limit_total)
        .done("PercentStat")
}

fn stat_threshold(tag: &StatThresholdTag) -> String {
    Fields::new()
        .text("stat", &tag.stat)
        .number("threshold", Some(tag.threshold))
        .flag("upper", tag.upper)
        .opt_text("thresholdStat", tag.threshold_stat.as_deref())
        .done("StatThreshold")
}

fn multiplier_threshold(tag: &MultiplierThresholdTag) -> String {
    Fields::new()
        .text("var", &tag.var)
        .list("varList", &tag.var_list)
        .opt_text("actor", tag.actor.as_deref())
        .number("threshold", tag.threshold)
        .opt_text("thresholdVar", tag.threshold_var.as_deref())
        .opt_text("thresholdActor", tag.threshold_actor.as_deref())
        .flag("upper", tag.upper)
        .flag("equals", tag.equals)
        .done("MultiplierThreshold")
}

fn item_condition(tag: &ItemConditionTag) -> String {
    let bool_text = |value: Option<bool>| value.map(|v| v.to_string());
    Fields::new()
        .text("itemSlot", &tag.item_slot)
        .opt_text("searchCond", tag.search_cond.as_deref())
        .opt_text("rarityCond", tag.rarity_cond.as_deref())
        .opt_text("corruptedCond", bool_text(tag.corrupted_cond).as_deref())
        .opt_text("shaperCond", bool_text(tag.shaper_cond).as_deref())
        .opt_text("elderCond", bool_text(tag.elder_cond).as_deref())
        .opt_text("nameCond", tag.name_cond.as_deref())
        .flag("excludeSelf", tag.exclude_self)
        .flag("neg", tag.neg)
        .done("ItemCondition")
}

fn skill_name(tag: &SkillNameTag) -> String {
    let fields = Fields::new()
        .flag("neg", tag.neg)
        .flag("summonSkill", tag.summon_skill)
        .flag("includeTransfigured", tag.include_transfigured);
    match tag.skill_names.as_slice() {
        [one] => fields.text("skillName", one),
        names => fields.list("skillNameList", names),
    }
    .done("SkillName")
}

impl ModFlags {
    fn upstream_names(self, game: Game) -> Option<String> {
        crate::mod_db::mod_flag_names(game, self.bits())
    }
}

impl KeywordFlags {
    fn upstream_names(self) -> Option<String> {
        crate::mod_db::keyword_flag_names(self.bits())
    }
}
