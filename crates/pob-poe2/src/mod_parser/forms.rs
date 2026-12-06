//! Modifier forms: the leading wording that fixes the value and the mod type (`formList`
//! upstream), and the leading wording that gives the modifier to minions or allies.

use std::collections::BTreeMap;

use pob_core::mod_db::{KeywordFlags, Mod, ModTag, ModType, ModValue};

use super::{ParseResult, build_mods};
use crate::calc::skill_type_id;

/// Wraps the modifiers of a `Minions have ...` or `Companions have ...` line in `MinionModifier`
/// lists (`ModParser.lua:1232-1233`, `1278-1279`, and `7031-7042`), and the modifiers of an
/// `Allies in your Presence have ...` line in `ExtraAura` lists that only affect allies
/// (`ModParser.lua:1419-1420` and `7020-7030`). The inner modifier is stored as JSON text.
pub(super) fn parse_minion_prefix(lower: &str) -> Option<ParseResult> {
    let (rest, list, tag) = if let Some(rest) = lower.strip_prefix("allies in your presence ") {
        (rest, "ExtraAura", None)
    } else if let Some(rest) = lower.strip_prefix("minions ") {
        (rest, "MinionModifier", None)
    } else {
        let companion = ModTag::SkillType {
            skill_type: skill_type_id("CreatesCompanion"),
            neg: false,
        };
        (
            lower.strip_prefix("companions ")?,
            "MinionModifier",
            Some(companion),
        )
    };
    let (rest, suffix) = if let Some(rest) = rest.strip_prefix("take ") {
        (rest, Some("Taken"))
    } else {
        let rest = ["have ", "has ", "deal ", "cause ", "gain "]
            .iter()
            .find_map(|verb| rest.strip_prefix(verb))
            .unwrap_or(rest);
        (rest, None)
    };
    let mut result = build_mods(parse_form(rest)?);
    if result.mods.is_empty() {
        return None;
    }
    for m in &mut result.mods {
        if let Some(suffix) = suffix
            && !m.name.ends_with(suffix)
        {
            m.name.push_str(suffix);
        }
        // `ExtraAura` evaluates parsed conditions and multipliers on the player
        // (`ModParser.lua:7023-7029`).
        let hoisted = if list == "ExtraAura" {
            std::mem::take(&mut m.tags)
        } else {
            Vec::new()
        };
        let json = ModValue::Text(serde_json::to_string(m).ok()?);
        let mut entry = BTreeMap::from([("mod".to_owned(), json)]);
        if list == "ExtraAura" {
            entry.insert("onlyAllies".to_owned(), ModValue::Bool(true));
        }
        let mut outer = Mod::new(list, ModType::List, ModValue::ListEntry(entry));
        outer.tags.extend(tag.clone());
        outer.tags.extend(hoisted);
        *m = outer;
    }
    Some(result)
}

/// Damage types of added-damage lines.
const DAMAGE_TYPES: &[(&str, &str)] = &[
    ("physical", "Physical"),
    ("fire", "Fire"),
    ("cold", "Cold"),
    ("lightning", "Lightning"),
    ("chaos", "Chaos"),
];

/// Resources of regeneration lines.
const RESOURCES: &[(&str, &str)] = &[
    ("life", "Life"),
    ("mana", "Mana"),
    ("energy shield", "EnergyShield"),
    ("spirit", "Spirit"),
    ("rage", "Rage"),
    ("runic ward", "Ward"),
];

/// Added damage, such as `adds 5 to 10 fire damage to attacks`.
#[derive(Debug, PartialEq)]
pub(super) struct AddedDamage {
    pub(super) min: f64,
    pub(super) max: f64,
    /// Stat prefix, for example `Fire`.
    pub(super) kind: &'static str,
    pub(super) keyword_flags: KeywordFlags,
}

/// Regeneration, such as `regenerate 5 life per second`.
#[derive(Debug, PartialEq)]
pub(super) struct Regen {
    pub(super) amount: f64,
    pub(super) percent: bool,
    /// Stat prefix, for example `Life`.
    pub(super) resource: &'static str,
}

/// The form of a mod line.
#[derive(Debug, PartialEq)]
pub(super) enum Form {
    /// `N% increased`, or `N% reduced` with a negative value.
    Inc(f64),
    /// `N% more`, or `N% less` with a negative value.
    More(f64),
    /// `+N to`, `+N%`, or a bare number.
    Base(f64),
    /// Added damage range.
    Damage(AddedDamage),
    /// Regeneration.
    Regen(Regen),
}

/// A form and the text left after it.
pub(super) struct Parsed {
    pub(super) form: Form,
    pub(super) rest: String,
}

/// Splits `[+-]?\d+(\.\d+)?` off the start of `s`.
fn take_number(s: &str) -> Option<(f64, &str)> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    let sign_len = s.len() - digits.len();
    let int_len = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    if int_len == 0 {
        return None;
    }
    let mut end = int_len;
    if digits.get(end..).is_some_and(|r| r.starts_with('.')) {
        let frac = digits.get(end + 1..)?;
        let frac_len = frac
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(frac.len());
        if frac_len > 0 {
            end += 1 + frac_len;
        }
    }
    let value = s.get(..sign_len + end)?.parse().ok()?;
    Some((value, s.get(sign_len + end..)?))
}

/// Parses the leading word table form of `N% increased` and similar wording.
fn parse_word_form(value: f64, after: &str) -> Option<Parsed> {
    let (word, rest) = after.split_once(' ').unwrap_or((after, ""));
    let form = match word {
        "increased" | "faster" => Form::Inc(value),
        "reduced" | "slower" => Form::Inc(-value),
        "more" => Form::More(value),
        "less" => Form::More(-value),
        _ => return None,
    };
    Some(Parsed {
        form,
        rest: rest.to_owned(),
    })
}

/// Parses a number form. A sign or the wording after the number picks the mod type.
fn parse_number_form(line: &str) -> Option<Parsed> {
    let (value, after) = take_number(line)?;
    let after = after.strip_prefix('%').unwrap_or(after);
    let after = after.trim_start();
    if !line.starts_with(['+', '-'])
        && let Some(parsed) = parse_word_form(value, after)
    {
        return Some(parsed);
    }
    let rest = ["to ", "of ", "base ", "additional "]
        .iter()
        .find_map(|word| after.strip_prefix(word))
        .unwrap_or(after);
    Some(Parsed {
        form: Form::Base(value),
        rest: rest.to_owned(),
    })
}

/// Looks up `word` at the start of `s` in `table`.
fn take_word<'a>(s: &'a str, table: &[(&str, &'static str)]) -> Option<(&'static str, &'a str)> {
    table
        .iter()
        .find_map(|(word, name)| Some((*name, s.strip_prefix(word)?)))
}

/// Parses `adds N to M <type> damage[ to attacks| to spells| to attacks and spells]`.
fn parse_added_damage(line: &str) -> Option<Parsed> {
    let line = line.strip_prefix("adds ")?;
    let (min, rest) = take_number(line)?;
    let (max, rest) = take_number(rest.strip_prefix(" to ")?)?;
    let (kind, rest) = take_word(rest.trim_start(), DAMAGE_TYPES)?;
    let rest = rest.strip_prefix(" damage")?;
    let (keyword_flags, rest) = [
        (
            " to attacks and spells",
            KeywordFlags::ATTACK | KeywordFlags::SPELL,
        ),
        (
            " to spells and attacks",
            KeywordFlags::ATTACK | KeywordFlags::SPELL,
        ),
        (" to attacks", KeywordFlags::ATTACK),
        (" to spells", KeywordFlags::SPELL),
        (" to hits", KeywordFlags::ATTACK | KeywordFlags::SPELL),
    ]
    .iter()
    .find_map(|(text, flags)| Some((*flags, rest.strip_prefix(text)?)))
    .unwrap_or((KeywordFlags::NONE, rest));
    Some(Parsed {
        form: Form::Damage(AddedDamage {
            min,
            max,
            kind,
            keyword_flags,
        }),
        rest: rest.to_owned(),
    })
}

/// Parses `regenerate N[%[ of]] <resource> per second`.
fn parse_regen(line: &str) -> Option<Parsed> {
    let line = line.strip_prefix("regenerate ")?;
    let (amount, rest) = take_number(line)?;
    let (percent, rest) = rest
        .strip_prefix('%')
        .map_or((false, rest), |after| (true, after));
    let rest = rest
        .trim_start()
        .strip_prefix("of ")
        .unwrap_or(rest.trim_start());
    let rest = rest.strip_prefix("your ").unwrap_or(rest);
    let rest = rest.strip_prefix("maximum ").unwrap_or(rest);
    let (resource, rest) = take_word(rest, RESOURCES)?;
    let rest = rest.trim_start().strip_prefix("per second")?;
    Some(Parsed {
        form: Form::Regen(Regen {
            amount,
            percent,
            resource,
        }),
        rest: rest.to_owned(),
    })
}

/// Parses `lose N[%[ of]] ...` (`LOSE` upstream) into a negative base value. Per-second loss
/// wordings are degeneration upstream, so they are not a plain base value.
fn parse_lose(line: &str) -> Option<Parsed> {
    let line = line.strip_prefix("lose ")?;
    let (amount, rest) = take_number(line)?;
    let rest = rest.strip_prefix('%').unwrap_or(rest).trim_start();
    let rest = rest.strip_prefix("of ").unwrap_or(rest);
    if rest.contains("per second") {
        return None;
    }
    Some(Parsed {
        form: Form::Base(-amount),
        rest: rest.to_owned(),
    })
}

/// Parses the form at the start of a lower-case line.
pub(super) fn parse_form(line: &str) -> Option<Parsed> {
    parse_added_damage(line)
        .or_else(|| parse_regen(line))
        .or_else(|| parse_lose(line))
        .or_else(|| parse_number_form(line))
}
