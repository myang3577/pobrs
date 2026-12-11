//! The parse of one line (`parseMod` in `ModParser.lua`).
//!
//! A line is a special line as a whole, or a sequence of phrases. Each scan removes the phrase
//! that it finds. Text left over at the end means that the line is not supported.

use std::sync::LazyLock;

use pob_core::mod_db::{Mod, ModType};
use pob_core::mod_parser::forms::{self, AddedDamage, Form};
use pob_core::mod_parser::words::{PENETRATION, SUFFIXES};

use super::ParseResult;
use super::nearby;
use super::normalize::normalize;
use super::part::{Part, part};
use super::scan::{Captures, Entry, PatternTable, TextTable};
use super::skills::{SKILL_PHRASES, SKILL_STARTS};
use super::specials;
use super::tables::flag_names::{FLAG_NAMES, FlagName};
use super::tables::flags::MOD_FLAGS;
use super::tables::forms::FORMS;
use super::tables::names::{NAME_TABLES, Name};
use super::tables::pre_flags::PRE_FLAG_TABLES;
use super::tables::tags::TAG_TABLES;
use super::tables::words::{COSTS, damage_type, resources};
use super::tag::{cond, global_limit, mult};

/// Builds the part of a phrase from the captures of its pattern.
type BuildPart = fn(&Captures) -> Part;

/// A phrase and what it adds to the modifiers.
pub(super) type PartEntry = Entry<BuildPart>;

static NAMES: LazyLock<TextTable<Name>> = LazyLock::new(|| TextTable::new(NAME_TABLES));
static FLAGS: LazyLock<TextTable<BuildPart>> = LazyLock::new(|| TextTable::new(&[MOD_FLAGS]));
static SUFFIX: LazyLock<TextTable<&str>> = LazyLock::new(|| TextTable::new(&[SUFFIXES]));
static PENETRATIONS: LazyLock<TextTable<&str>> = LazyLock::new(|| TextTable::new(&[PENETRATION]));
static COST: LazyLock<TextTable<&[&str]>> = LazyLock::new(|| TextTable::new(&[COSTS]));
static FORM: LazyLock<PatternTable<Form>> =
    LazyLock::new(|| PatternTable::from_tables(&[forms::FORMS, FORMS]));
static PRE_FLAGS: LazyLock<PatternTable<BuildPart>> =
    LazyLock::new(|| PatternTable::from_tables(PRE_FLAG_TABLES));
static TAGS: LazyLock<PatternTable<BuildPart>> =
    LazyLock::new(|| PatternTable::from_tables(TAG_TABLES));
static FLAG_TYPES: LazyLock<PatternTable<FlagName>> =
    LazyLock::new(|| PatternTable::from_tables(&[FLAG_NAMES]));

/// When the scan for a skill name inside the line happens. It decides which words a line such as
/// `20% increased Cold Snap Cooldown Recovery Rate` gives to the skill and which to the stat.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SkillScan {
    AfterName,
    BeforeName,
}

/// What a line holds, as upstream returns it.
struct Parsed {
    /// `None` when the line has no known form.
    mods: Option<Vec<Mod>>,
    /// Text that no scan removed. `None` when the line is supported.
    rest: Option<String>,
}

impl Parsed {
    const fn is_complete(&self) -> bool {
        self.mods.is_some() && self.rest.is_none()
    }
}

/// Parses one line without a cache.
pub(super) fn parse_uncached(line: &str) -> ParseResult {
    let line = normalize(line);
    let mut parsed = parse_ordered(&line);
    if !parsed.is_complete()
        && let Some(rewritten) = nearby::rewrite(&line)
    {
        let retry = parse_ordered(&rewritten);
        if retry.is_complete() {
            parsed = retry;
        }
    }
    ParseResult {
        mods: parsed.mods.unwrap_or_default(),
        unparsed_remainder: parsed.rest.map(|rest| rest.trim().to_owned()),
    }
}

fn parse_ordered(line: &str) -> Parsed {
    if let Some(mods) = specials::lookup(line) {
        return Parsed {
            mods: Some(mods),
            rest: None,
        };
    }
    let parsed = parse_phrases(line, SkillScan::AfterName);
    if parsed.mods.is_some() && parsed.rest.is_some() {
        return parse_phrases(line, SkillScan::BeforeName);
    }
    parsed
}

/// Removes the match of a table scan from `rest`. Gives the value of the match and its captures.
macro_rules! take {
    ($rest:expr, $table:expr) => {
        $table.scan(&*$rest).map(|found| {
            *$rest = found.rest;
            (found.value, found.captures)
        })
    };
}

/// The phrases of a line that add flags and tags.
#[derive(Default)]
struct Phrases {
    pre_flag: Option<Part>,
    flag: Option<Part>,
    tags: Vec<Part>,
    skill: Option<Part>,
}

impl Phrases {
    /// Joins the phrases with that of the stat `name`, in the order in which upstream does.
    fn join(self, name: Part) -> Part {
        let first = self.pre_flag.into_iter().chain(self.flag);
        let rest = first.chain(self.tags).chain(self.skill);
        rest.fold(name, Part::join)
    }
}

fn parse_phrases(text: &str, skill_scan: SkillScan) -> Parsed {
    let line = &mut format!("{text} ");
    let mut phrases = Phrases {
        pre_flag: take!(line, PRE_FLAGS).map(|(build, captures)| build(&captures)),
        skill: take!(line, SKILL_STARTS).map(|(phrase, _)| phrase.part()),
        ..Phrases::default()
    };
    let Some((&form, captures)) = take!(line, FORM) else {
        return Parsed {
            mods: None,
            rest: Some(line.clone()),
        };
    };
    for _ in 0..2 {
        let tag = take!(line, TAGS).map(|(build, captures)| build(&captures));
        phrases.tags.extend(tag);
    }
    if skill_scan == SkillScan::BeforeName && phrases.skill.is_none() {
        phrases.skill = take!(line, SKILL_PHRASES).map(|(phrase, _)| phrase.part());
    }
    let stat = match scan_stat(line, form) {
        Ok(stat) => stat,
        Err(Missing) => {
            return Parsed {
                mods: (form != Form::Flag).then(Vec::new),
                rest: Some(line.clone()),
            };
        }
    };
    if skill_scan == SkillScan::AfterName && phrases.skill.is_none() {
        phrases.skill = take!(line, SKILL_PHRASES).map(|(phrase, _)| phrase.part());
    }
    phrases.flag = take!(line, FLAGS).map(|(build, captures)| build(&captures));
    let suffix = match form {
        Form::Base | Form::Gain | Form::Lose | Form::Grants | Form::Removes => {
            take!(line, SUFFIX).map(|(&suffix, _)| suffix)
        }
        Form::RegenPercent | Form::DegenPercent => Some("Percent"),
        Form::Degen => Some(""),
        _ => None,
    };
    let mods = build_mods(form, &captures, stat, suffix, phrases);
    let complete = mods.is_some() && line.trim().is_empty();
    Parsed {
        mods: Some(mods.unwrap_or_default()),
        rest: (!complete).then(|| line.clone()),
    }
}

/// The stat that the form of a line needs is not in the line.
struct Missing;

/// The stat that a line changes.
#[derive(Default)]
struct Stat {
    /// Empty when the line has no stat name.
    names: Vec<String>,
    /// What the name adds to the modifiers.
    part: Part,
    /// The condition that the line turns on, for [`Form::Flag`].
    flag: Option<FlagName>,
}

impl Stat {
    fn named(names: impl IntoIterator<Item = String>) -> Self {
        Self {
            names: names.into_iter().collect(),
            ..Self::default()
        }
    }
}

fn scan_stat(line: &mut String, form: Form) -> Result<Stat, Missing> {
    let stat = match form {
        Form::Penetration => {
            let (&name, _) = take!(line, PENETRATIONS).ok_or(Missing)?;
            Stat::named([name.to_owned()])
        }
        Form::BaseCost | Form::TotalCost => {
            let (&resources, _) = take!(line, COST).ok_or(Missing)?;
            let suffix = match form {
                Form::BaseCost => "CostNoMult",
                _ => "Cost",
            };
            Stat::named(resources.iter().map(|r| format!("{r}{suffix}")))
        }
        Form::Flag => {
            let (&flag, _) = take!(line, FLAG_TYPES).ok_or(Missing)?;
            Stat {
                flag: Some(flag),
                ..Stat::default()
            }
        }
        _ => {
            let Some((name, _)) = take!(line, NAMES) else {
                return Ok(Stat::default());
            };
            return Ok(Stat {
                part: name.part(),
                ..Stat::named(name.stats.iter().map(|&stat| stat.to_owned()))
            });
        }
    };
    // The line can name the stat that the form already gives.
    let _ = take!(line, NAMES);
    Ok(stat)
}

/// Stat names that the captures of a form give, in place of a name in the line.
fn form_stat(form: Form, captures: &Captures) -> Option<Vec<String>> {
    let resource = |suffix| {
        let found = resources(captures.text(2)).unwrap_or_default();
        found.iter().map(|r| format!("{r}{suffix}")).collect()
    };
    let damage = |index, suffixes: &[&str]| {
        let kind = damage_type(captures.text(index));
        let names = |kind| suffixes.iter().map(move |suffix| format!("{kind}{suffix}"));
        kind.into_iter().flat_map(names).collect()
    };
    Some(match form {
        Form::RegenFlat | Form::RegenPercent => resource("Regen"),
        Form::DegenFlat | Form::DegenPercent => resource("Degen"),
        Form::Degen => damage(2, &["Degen"]),
        Form::Damage(_) => damage(3, &["Min", "Max"]),
        _ => return None,
    })
}

/// Builds the modifiers of a line. `None` when the line names no stat.
fn build_mods(
    form: Form,
    captures: &Captures,
    mut stat: Stat,
    suffix: Option<&str>,
    mut phrases: Phrases,
) -> Option<Vec<Mod>> {
    if let Some(flag) = stat.flag {
        return Some(vec![phrases.join(part()).apply(flag.to_mod())]);
    }
    if let Some(names) = form_stat(form, captures) {
        stat = Stat::named(names);
    }
    let first = stat.names.first()?.clone();
    if let Form::Damage(damage) = form
        && damage != AddedDamage::Hits
    {
        let keywords = || part().keywords(damage.keyword_flags());
        phrases.flag.get_or_insert_with(keywords);
    }
    let mut all = phrases.join(stat.part);
    let suffix = suffix.unwrap_or_else(|| all.name_suffix());
    if form == Form::Doubled {
        return Some(doubled(&first, suffix, all));
    }
    if matches!(form, Form::Grants | Form::Removes) {
        all = all.tag(cond("{Hand}Attack"));
    }
    let (mod_type, value) = typed_value(form, captures.num(1));
    let last_value = match form {
        Form::Damage(_) => captures.num(2),
        _ => value,
    };
    let mods = stat.names.iter().enumerate().map(|(i, name)| {
        let value = if i == 0 { value } else { last_value };
        all.apply(Mod::number(&format!("{name}{suffix}"), mod_type, value))
    });
    Some(mods.collect())
}

/// Modifier type and value of a form with the number `value`.
const fn typed_value(form: Form, value: f64) -> (ModType, f64) {
    match form {
        Form::Increased => (ModType::Inc, value),
        Form::Reduced => (ModType::Inc, -value),
        Form::More => (ModType::More, value),
        Form::Less => (ModType::More, -value),
        Form::Lose | Form::Removes => (ModType::Base, -value),
        Form::Override => (ModType::Override, value),
        _ => (ModType::Base, value),
    }
}

/// Doubles `stat`. A multiplier that every such line sets to 1 makes it apply only once.
fn doubled(stat: &str, suffix: &str, all: Part) -> Vec<Mod> {
    let marker = format!("{stat}Doubled");
    let set = Mod::number(
        &format!("Multiplier:{marker}{suffix}"),
        ModType::Override,
        1.0,
    );
    let set = all.apply(set);
    let once = [
        mult(&marker),
        global_limit(100.0, &format!("{marker}Limit")),
    ];
    let double = Mod::number(&format!("{stat}{suffix}"), ModType::More, 100.0);
    vec![all.tag(once).apply(double), set]
}
