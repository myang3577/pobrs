//! `PoE` 2 core modifier text parser (`ModParser.lua` upstream).
//!
//! The parser covers core stats, resistances, damage, regeneration, thresholds, and keystones.
//! Special lines, skill names, per-stat tags, and most conditions are not ported yet. A line the
//! parser cannot fully read returns the unread text in [`ParseResult::unparsed_remainder`].

mod cache;
mod condition_tables;
mod cost;
mod defence;
mod forms;
mod gem_level;
mod leech;
mod meta_skills;
mod on_kill;
mod projectiles;
mod scan;
mod special;
mod tables;
mod wordings;

use crate::calc::skill_type_id;
use pob_core::mod_db::{
    KeywordFlags, Mod, ModFlags, ModTag, ModType, PerStatTag, StatThresholdTag,
};

pub use cache::parse_shared;
use condition_tables::{CONDITIONS, ENEMY_CONDITIONS};
use forms::{Form, Parsed, parse_form, parse_minion_prefix};
use gem_level::parse_gem_level_line;
pub(crate) use gem_level::with_gem_types;
use scan::{scan, scan_tables, squash};
use special::parse_special_line;
use tables::ailment_and_charge_names::{AILMENT_NAMES, FLASK_CHARGE_NAMES};
use tables::{KEYSTONES, KEYWORDS, NAMES, NameEntry, PER_STAT, SLOTS, WEAPON_MOD_FLAGS};

/// Result of parsing one modifier line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParseResult {
    /// Mods the line produced.
    pub mods: Vec<Mod>,
    /// Text the parser could not read. `None` when the whole line was read.
    pub unparsed_remainder: Option<String>,
}

impl ParseResult {
    /// Returns `true` when the parser read the whole line and made at least one mod.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        !self.mods.is_empty() && self.unparsed_remainder.is_none()
    }

    fn unparsed(line: &str) -> Self {
        Self {
            mods: Vec::new(),
            unparsed_remainder: Some(squash(line)),
        }
    }
}

/// Parses the text after `non-channelling spells `. `have` and `deal` make the modifier need a
/// spell hit (`ModParser.lua:1343-1344`).
fn parse_non_channelling_spells(rest: &str) -> Option<ParseResult> {
    let (rest, needs_spell) = ["have ", "deal "]
        .iter()
        .find_map(|verb| rest.strip_prefix(verb))
        .map_or((rest, false), |rest| (rest, true));
    let mut result = build_mods(parse_form(rest)?);
    for m in &mut result.mods {
        if needs_spell {
            m.flags = ModFlags::from_bits(m.flags.bits() | ModFlags::SPELL.bits());
        } else {
            m.keyword_flags |= KeywordFlags::SPELL;
        }
        m.tags.push(ModTag::SkillType {
            skill_type: skill_type_id("Channel"),
            neg: true,
        });
    }
    Some(result)
}

/// Parses lines that start with a skill scope, such as `attacks have` (`ModParser.lua:1342`).
fn parse_scoped_prefix(lower: &str) -> Option<ParseResult> {
    if let Some(rest) = lower.strip_prefix("attacks have ") {
        let mut result = build_mods(parse_form(rest)?);
        for m in &mut result.mods {
            m.flags |= ModFlags::ATTACK;
        }
        return Some(result);
    }
    if let Some(rest) = lower.strip_prefix("attack skills deal ") {
        let mut result = build_mods(parse_form(rest)?);
        for m in &mut result.mods {
            m.keyword_flags |= KeywordFlags::ATTACK;
        }
        return Some(result);
    }
    if let Some(rest) = lower.strip_prefix("every rage also grants ") {
        let mut result = build_mods(parse_form(rest)?);
        for m in &mut result.mods {
            m.tags.push(ModTag::multiplier("RageEffect"));
        }
        return Some(result);
    }
    if let Some(rest) = lower.strip_prefix("non-channelling spells ") {
        return parse_non_channelling_spells(rest);
    }
    let (rest, neg) = match lower.strip_prefix("non-channelling skills have ") {
        Some(rest) => (rest, true),
        None => (lower.strip_prefix("channelling skills deal ")?, false),
    };
    let mut result = build_mods(parse_form(rest)?);
    for m in &mut result.mods {
        m.tags.push(ModTag::SkillType {
            skill_type: skill_type_id("Channel"),
            neg,
        });
    }
    Some(result)
}

/// Parses one modifier line, such as `+10% to Fire Resistance`.
#[must_use]
pub fn parse_mod(line: &str) -> ParseResult {
    ParseResult::clone(&parse_shared(line))
}

fn parse_uncached(line: &str) -> ParseResult {
    let lower = squash(&line.to_lowercase());
    if let Some(result) = parse_keystone_line(&lower) {
        return result;
    }
    if let Some(result) = parse_special(&lower) {
        return result;
    }
    if let Some(result) = parse_scoped_prefix(&lower) {
        return result;
    }
    if let Some(result) = parse_minion_prefix(&lower) {
        return result;
    }
    let Some(parsed) = parse_form(&lower) else {
        return ParseResult::unparsed(&lower);
    };
    build_mods(parsed)
}

fn parse_keystone_line(lower: &str) -> Option<ParseResult> {
    let (body, using_flask) = if let Some(stem) = lower
        .strip_suffix(" during flask effect")
        .or_else(|| lower.strip_suffix(" during effect"))
    {
        (stem, true)
    } else {
        (lower, false)
    };
    let stem = body.strip_prefix("grants ").unwrap_or(body);
    let name = KEYSTONES.iter().find(|name| name.to_lowercase() == stem)?;
    let mut mods = keystone_mods(name);
    if using_flask {
        for m in &mut mods {
            m.tags.push(ModTag::condition("UsingFlask"));
        }
    }
    Some(ParseResult {
        mods,
        unparsed_remainder: None,
    })
}

/// Parses lines with fixed wording: charm slots.
fn parse_special(lower: &str) -> Option<ParseResult> {
    if let Some(result) = parse_gem_level_line(lower) {
        return Some(result);
    }
    if let Some(result) =
        meta_skills::parse_meta_skill_wording(lower).or_else(|| parse_special_line(lower))
    {
        return Some(result);
    }
    if lower == "cannot use charms" {
        return Some(ParseResult {
            mods: vec![Mod::number("CharmLimit", ModType::Override, 0.0)],
            unparsed_remainder: None,
        });
    }
    let count = lower.strip_prefix("has ").unwrap_or(lower);
    let count = count.strip_prefix('+').unwrap_or(count);
    let (count, tail) = count.split_once(' ')?;
    matches!(tail, "charm slot" | "charm slots").then_some(())?;
    Some(ParseResult {
        mods: vec![Mod::number(
            "CharmLimit",
            ModType::Base,
            count.parse().ok()?,
        )],
        unparsed_remainder: None,
    })
}

/// Returns the mods of an allocated keystone: the `Keystone` list entry and its condition.
#[must_use]
pub fn keystone_mods(name: &str) -> Vec<Mod> {
    let condition: String = name
        .split(' ')
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map_or_default(|first| first.to_uppercase().chain(chars).collect::<String>())
        })
        .collect();
    vec![
        Mod::new("Keystone", ModType::List, name.into()),
        Mod::flag(&format!("Condition:Have{condition}")),
    ]
}

/// Parses a line and tags every mod with `source`, for example `Item:Foo`.
#[must_use]
pub fn parse_mod_with_source(line: &str, source: &str) -> ParseResult {
    let mut result = parse_mod(line);
    for m in &mut result.mods {
        m.source = Some(source.to_owned());
    }
    result
}

/// Mod type and value of a form, or `None` for forms that carry their own names.
fn typed_value(form: &Form) -> Option<(ModType, f64)> {
    match *form {
        Form::Inc(v) => Some((ModType::Inc, v)),
        Form::More(v) => Some((ModType::More, v)),
        Form::Base(v) => Some((ModType::Base, v)),
        Form::Damage(_) | Form::Regen(_) => None,
    }
}

/// Name entry for forms with their own names.
fn own_names(form: &Form) -> Option<(Vec<Mod>, KeywordFlags)> {
    match form {
        Form::Damage(d) => Some((
            vec![
                Mod::number(&format!("{}Min", d.kind), ModType::Base, d.min),
                Mod::number(&format!("{}Max", d.kind), ModType::Base, d.max),
            ],
            d.keyword_flags,
        )),
        Form::Regen(r) => {
            let suffix = if r.percent { "RegenPercent" } else { "Regen" };
            Some((
                vec![Mod::number(
                    &format!("{}{suffix}", r.resource),
                    ModType::Base,
                    r.amount,
                )],
                KeywordFlags::NONE,
            ))
        }
        _ => None,
    }
}

/// Suffixes that need a skill with a life cost (`ModParser.lua:1708-1709`).
const LIFE_COST_SUFFIXES: [(&str, KeywordFlags); 2] = [
    (" with skills that cost life", KeywordFlags::NONE),
    (" with spells that cost life", KeywordFlags::SPELL),
];

/// Reads condition and keyword phrases after the stat name and applies them to `mods`.
fn apply_modifiers(mods: &mut [Mod], mut line: String, keyword_flags: KeywordFlags) -> String {
    let mut keywords = keyword_flags;
    let mut tags: Vec<_> = projectiles::take_nearby_enemy_distance(&mut line)
        .into_iter()
        .collect();
    if let Some(rest) = line.strip_suffix(" with channelling skills") {
        tags.push(ModTag::SkillType {
            skill_type: skill_type_id("Channel"),
            neg: false,
        });
        let rest_len = rest.len();
        line.truncate(rest_len);
    }
    for (suffix, flags) in LIFE_COST_SUFFIXES {
        if let Some(rest) = line.strip_suffix(suffix) {
            keywords |= flags;
            tags.push(ModTag::StatThreshold(StatThresholdTag {
                stat: "LifeCost".to_owned(),
                threshold: 1.0,
                upper: false,
                threshold_stat: None,
            }));
            let rest_len = rest.len();
            line.truncate(rest_len);
        }
    }
    if let Some((flags, rest)) = scan(&line, KEYWORDS) {
        keywords |= *flags;
        line = rest;
    }
    let mut mod_flags = ModFlags::NONE;
    if let Some((flags, rest)) = scan(&line, WEAPON_MOD_FLAGS) {
        mod_flags |= *flags;
        line = rest;
    }
    if let Some((slot, rest)) = scan(&line, SLOTS) {
        tags.push(ModTag::SlotName {
            slot_name: (*slot).to_owned(),
            neg: false,
        });
        line = rest;
    }
    if let Some((per_tags, rest)) = take_per_stat(&line) {
        tags.extend(per_tags);
        line = rest;
    }
    if let Some((tag, rest)) = take_per_multiplier(&line) {
        tags.push(tag);
        line = rest;
    }
    if let Some((tag, rest)) = condition_tables::take_consumed_charge(&line) {
        tags.push(tag);
        line = rest;
    }
    if let Some((tag, rest)) = condition_tables::take_fired_types(&line) {
        tags.push(tag);
        line = rest;
    }
    while let Some(((_, var, neg), rest)) = scan_condition(&line, CONDITIONS) {
        tags.push(ModTag::Condition {
            var: (*var).to_owned(),
            neg: *neg,
        });
        line = rest;
    }
    while let Some(((_, var, _), rest)) = scan_condition(&line, ENEMY_CONDITIONS) {
        tags.push(ModTag::ActorCondition {
            actor: Some("enemy".to_owned()),
            var: Some((*var).to_owned()),
            neg: false,
        });
        line = rest;
    }
    if let Some((var, rest)) = take_affected_by(&line) {
        tags.push(ModTag::Condition { var, neg: false });
        line = rest;
    }
    for m in mods {
        m.flags |= mod_flags;
        m.keyword_flags |= keywords;
        m.tags.extend(tags.iter().cloned());
    }
    line
}

/// Detects generic states that are not skill names. Upstream only builds `AffectedBy` tags from
/// aura and herald skill names (`ModParser.lua:6589`), so these lines stay unparsed.
fn is_generic_affected_phrase(after: &str) -> bool {
    const GENERIC_WORDS: [&str; 14] = [
        "a",
        "an",
        "any",
        "elemental",
        "ailment",
        "ailments",
        "damaging",
        "non",
        "your",
        "you",
        "the",
        "this",
        "chill",
        "curses",
    ];
    let mut words = after.split_whitespace().map(str::to_lowercase);
    let first_generic = words
        .next()
        .is_some_and(|w| GENERIC_WORDS.contains(&w.as_str()) || w.starts_with("non-"));
    first_generic || after.to_lowercase().contains("ailment")
}

/// Reads trailing `while affected by <Skill Name>` conditions into `AffectedBy<Name>` tags.
fn take_affected_by(line: &str) -> Option<(String, String)> {
    const PREFIX: &str = " while affected by ";
    let start = line.find(PREFIX)?;
    let after = line.get(start + PREFIX.len()..)?.trim();
    if after.is_empty() || is_generic_affected_phrase(after) {
        return None;
    }
    let name: String = after
        .split_whitespace()
        .enumerate()
        .map(|(idx, word)| {
            if idx > 0
                && matches!(
                    word,
                    "of" | "the" | "and" | "in" | "on" | "to" | "for" | "with"
                )
            {
                word.to_owned()
            } else {
                let mut chars = word.chars();
                chars
                    .next()
                    .map_or_default(|c| c.to_uppercase().chain(chars).collect())
            }
        })
        .collect();
    Some((format!("AffectedBy{name}"), line.get(..start)?.to_owned()))
}

/// Reads `per [N] [maximum] <stat>` or `for each of your <stat>` and returns the tags and rest. A
/// stat of the shield slot needs a shield (`ModParser.lua:1638-1641`).
fn take_per_stat(line: &str) -> Option<(Vec<ModTag>, String)> {
    let (start, after) = if let Some(pos) = line.find(" per ") {
        (pos, line.get(pos + 5..)?)
    } else {
        let pos = line.find(" for each of your ")?;
        (pos, line.get(pos + 18..)?)
    };
    let (div, after) = match after.split_once(' ') {
        Some((word, rest)) if word.trim_end_matches('%').parse::<f64>().is_ok() => {
            (word.trim_end_matches('%').parse().ok(), rest)
        }
        _ => (None, after),
    };
    let after = after.strip_prefix("maximum ").unwrap_or(after);
    if let Some((stat_list, tail)) = defence::per_shield_item(after) {
        let tag = PerStatTag {
            stat_list,
            div,
            ..PerStatTag::default()
        };
        let tags = vec![ModTag::PerStat(tag), ModTag::condition("UsingShield")];
        return Some((tags, format!("{} {tail}", line.get(..start)?)));
    }
    let (name, tail) = defence::per_equipped_item(after).or_else(|| {
        PER_STAT
            .iter()
            .find_map(|(text, stat)| Some(((*stat).to_owned(), after.strip_prefix(text)?)))
    })?;
    let tag = PerStatTag {
        stat: name,
        div,
        ..PerStatTag::default()
    };
    Some((
        vec![ModTag::PerStat(tag)],
        format!("{} {tail}", line.get(..start)?),
    ))
}

/// Reads `per equipped item with a <type> resistance modifier`.
fn take_per_resist_item(line: &str) -> Option<(ModTag, String)> {
    let (head, rest) = line.split_once(" per equipped item with a ")?;
    let (word, tail) = rest.split_once(" resistance modifier")?;
    let kind = match word {
        "fire" => "Fire",
        "cold" => "Cold",
        "lightning" => "Lightning",
        "chaos" => "Chaos",
        _ => return None,
    };
    Some((
        ModTag::multiplier(&format!("{kind}ResistModItem")),
        format!("{head} {tail}"),
    ))
}

/// Reads multiplier-based `per ...` phrases such as `per socketed grand spectrum`.
fn take_per_multiplier(line: &str) -> Option<(ModTag, String)> {
    if let Some(found) = take_per_resist_item(line) {
        return Some(found);
    }
    for phrase in [" per socketed grand spectrum", " per grand spectrum"] {
        if let Some(start) = line.find(phrase) {
            let tail = line.get(start + phrase.len()..).unwrap_or_default();
            return Some((
                ModTag::multiplier("GrandSpectrum"),
                format!("{} {tail}", line.get(..start)?),
            ));
        }
    }
    None
}

/// Scans for one condition phrase.
fn scan_condition(
    line: &str,
    table: &'static [(&'static str, &'static str, bool)],
) -> Option<(&'static (&'static str, &'static str, bool), String)> {
    table
        .iter()
        .filter_map(|entry| Some((line.find(entry.0)?, entry)))
        .min_by_key(|(start, entry)| (*start, usize::MAX - entry.0.len()))
        .map(|(start, entry)| {
            let end = start + entry.0.len();
            let rest = format!(
                "{} {}",
                line.get(..start).unwrap_or_default(),
                line.get(end..).unwrap_or_default()
            );
            (entry, rest)
        })
}

/// Builds the mods of a parsed form.
fn build_mods(parsed: Parsed) -> ParseResult {
    let Parsed { form, rest } = parsed;
    if let Some((mut mods, keywords)) = own_names(&form) {
        let rest = apply_modifiers(&mut mods, rest, keywords);
        return finish(mods, &rest);
    }
    let Some((mod_type, value)) = typed_value(&form) else {
        return ParseResult::unparsed(&rest);
    };
    let Some((entry, rest)) = scan_tables(&rest, &[AILMENT_NAMES, FLASK_CHARGE_NAMES, NAMES])
    else {
        return ParseResult::unparsed(&rest);
    };
    let mut mods = named_mods(entry, mod_type, value);
    let rest = apply_modifiers(&mut mods, rest, KeywordFlags::NONE);
    finish(mods, &rest)
}

/// Creates one mod per stat name of `entry`.
fn named_mods(entry: &NameEntry, mod_type: ModType, value: f64) -> Vec<Mod> {
    entry
        .names
        .iter()
        .map(|name| {
            Mod::number(name, mod_type, value)
                .with_flags(entry.flags)
                .with_keyword_flags(entry.keyword_flags)
        })
        .collect()
}

/// Wraps mods with the unread rest of the line.
fn finish(mods: Vec<Mod>, rest: &str) -> ParseResult {
    let rest = squash(rest);
    ParseResult {
        mods,
        unparsed_remainder: (!rest.is_empty()).then_some(rest),
    }
}
