//! The grammar of a modifier line (`parseMod` upstream): the phrases of the line give the form, the
//! name, the flags, and the tags of its modifiers.

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModTag, ModType, ModValue};
use pob_core::mod_parser::forms::Form as SharedForm;

use super::modifiers::{allies_aura, aura, capitalize, enemy, minion, own_aura_mod, skill_mod};
use super::scan::{Captures, squash};
use super::scope::{Scope, Target, names};
use super::tables::forms::Form;
use super::tables::{self, CONDITIONS, FLAG_TYPES, FLAGS, FORMS, NAMES, PENETRATION, PREFIXES};
use super::tables::{RESOURCES, SUFFIXES};
use super::tags::{TagFields, condition, global_limit, multiplier, percent_stat, skill_type};
use super::{ParseResult, ParserTables};

/// Whether the scan looks for a skill name before or after the modifier name.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SkillName {
    AfterName,
    BeforeName,
}

/// Parses a line in lower case that has no special wording.
pub(super) fn parse_phrases(tables: &ParserTables, line: &str) -> ParseResult {
    let result = parse_in_order(tables, line, SkillName::AfterName);
    match result {
        Some(parsed) if parsed.unparsed_remainder.is_some() => {
            parse_in_order(tables, line, SkillName::BeforeName)
        }
        result => result,
    }
    .unwrap_or_else(|| ParseResult::unparsed(line))
}

/// The modifiers that a form makes, before the flags and tags of the line.
#[derive(Default)]
struct Stats {
    /// Name, type, and value of each modifier.
    entries: Vec<(String, ModType, ModValue)>,
    /// The flags and tags of the name, with the names themselves.
    scope: Scope,
    /// Text after each name. It replaces the text of the phrases.
    suffix: Option<&'static str>,
    /// Flags of a line that has no phrase for flags.
    default_flags: (ModFlags, KeywordFlags),
    /// Tags after the tags of the phrases.
    extra: Scope,
    /// The scope of the first modifier only.
    first: Scope,
    /// A tag of each modifier, in the order of `entries`.
    own_tags: Vec<ModTag>,
}

impl Stats {
    /// One modifier for each name of `scope`.
    fn named(scope: Scope, mod_type: ModType, value: f64) -> Self {
        let entries = scope
            .names
            .iter()
            .map(|name| (name.clone(), mod_type, value.into()))
            .collect();
        Self {
            entries,
            scope,
            ..Self::default()
        }
    }
}

fn take_prefix(tables: &ParserTables, line: &mut String) -> Option<Scope> {
    let best_class = tables.best_class_prefix(line);
    let static_hit = PREFIXES.best_match(line);
    if let Some((prefix, var)) = best_class {
        let beats_static = match &static_hit {
            None => true,
            Some((_, start, end, key_len, _)) => {
                (0, *end, *key_len) < (*start, prefix.len(), prefix.len() + 1)
            }
        };
        if beats_static {
            line.replace_range(..prefix.len(), "");
            return Some(Scope::default().tag(condition(var)));
        }
    }
    let (phrase, start, end, _, captures) = static_hit?;
    line.replace_range(start..end, "");
    Some(phrase(&captures))
}

fn parse_in_order(tables: &ParserTables, line: &str, order: SkillName) -> Option<ParseResult> {
    let mut line = format!("{line} ");
    let prefix = take_prefix(tables, &mut line);
    let mut skill = tables.skills.take_skill_prefix(&mut line);
    let (form, captures) = FORMS.take(&mut line)?;
    let mut conditions = Vec::new();
    for _ in 0..2 {
        match take_phrase(&CONDITIONS, &mut line) {
            Some(scope) => conditions.push(scope),
            None => break,
        }
    }
    if order == SkillName::BeforeName && skill.is_none() {
        skill = tables.skills.take_skill_name(&mut line);
    }
    let name = match take_name(form, &mut line) {
        Name::Found(scope) => scope,
        Name::Missing => return Some(incomplete(&line)),
        Name::Invalid => return None,
    };
    if order == SkillName::AfterName && skill.is_none() {
        skill = tables.skills.take_skill_name(&mut line);
    }
    let flags = take_phrase(&FLAGS, &mut line);
    let mut stats = form_stats(form, &captures, name, &mut line);
    if stats.entries.is_empty() {
        return Some(incomplete(&line));
    }
    if flags.is_none() {
        stats.extra.flags |= stats.default_flags.0;
        stats.extra.keyword_flags |= stats.default_flags.1;
    }
    let mut scope = std::mem::take(&mut stats.scope);
    let extra = std::mem::take(&mut stats.extra);
    let phrases = prefix
        .into_iter()
        .chain(flags)
        .chain(conditions)
        .chain(skill)
        .chain([extra]);
    for phrase in phrases {
        scope.merge(phrase);
    }
    let rest = squash(&line);
    Some(ParseResult {
        mods: build(stats, &scope),
        unparsed_remainder: (!rest.is_empty()).then_some(rest),
    })
}

fn incomplete(line: &str) -> ParseResult {
    ParseResult::unparsed(line)
}

fn take_phrase(table: &super::scan::Table<tables::Phrase>, line: &mut String) -> Option<Scope> {
    let (phrase, captures) = table.take(line)?;
    Some(phrase(&captures))
}

/// The modifier name that a form needs.
enum Name {
    Found(Scope),
    /// The line has no name.
    Missing,
    /// The line is not valid without the name.
    Invalid,
}

/// Reads the modifier name that `form` needs.
fn take_name(form: Form, line: &mut String) -> Name {
    let own = match form {
        Form::Shared(SharedForm::Penetration) => {
            PENETRATION.take(line).map(|(name, _)| names(&[name]))
        }
        Form::Shared(SharedForm::BaseCost) => take_resource(line, "CostNoMult"),
        Form::Shared(SharedForm::TotalCost) => take_resource(line, "Cost"),
        Form::Shared(SharedForm::Flag) => match FLAG_TYPES.take(line) {
            Some((name, _)) => Some(names(&[name])),
            None => return Name::Invalid,
        },
        _ => return Name::Found(take_phrase(&NAMES, line).unwrap_or_default()),
    };
    let Some(own) = own else {
        return Name::Missing;
    };
    take_phrase(&NAMES, line);
    Name::Found(own)
}

fn take_resource(line: &mut String, suffix: &str) -> Option<Scope> {
    let (resources, _) = RESOURCES.take(line)?;
    Some(resource_names(resources, suffix))
}

fn resource_names(resources: &[&str], suffix: &str) -> Scope {
    let stats: Vec<String> = resources.iter().map(|r| format!("{r}{suffix}")).collect();
    Scope {
        names: stats,
        ..Scope::default()
    }
}

fn form_stats(form: Form, captures: &Captures, name: Scope, line: &mut String) -> Stats {
    let thorns = (ModFlags::THORNS, KeywordFlags::NONE);
    let mut stats = match form {
        Form::Shared(form) => shared_form_stats(form, captures, name),
        Form::GrantsGlobal | Form::Chance => Stats::named(name, ModType::Base, captures.num(1)),
        Form::Thorns => damage_stats(captures.text(3), added_range(captures), thorns),
        Form::ThornsOfOne => Stats {
            scope: Scope::default().flags(ModFlags::THORNS),
            ..damage_stats(captures.text(1), (1.0, 1.0), thorns)
        },
        // The two percents are the minimum and the maximum, not the range of a roll.
        Form::ThornsOfLife => Stats {
            scope: Scope::default().flags(ModFlags::THORNS),
            own_tags: vec![
                percent_stat("Life", captures.num(2)),
                percent_stat("Life", captures.num(3)),
            ],
            ..damage_stats(captures.text(1), (1.0, 1.0), thorns)
        },
        Form::Immune => immune_stats(line),
    };
    match form {
        Form::Shared(SharedForm::Grants | SharedForm::Removes) => {
            stats.extra = Scope::default().tag(condition("{Hand}Attack"));
        }
        Form::Shared(SharedForm::Base | SharedForm::Gain | SharedForm::Lose)
        | Form::GrantsGlobal => {}
        _ => return stats,
    }
    stats.suffix = SUFFIXES.take(line).map(|(suffix, _)| suffix);
    stats
}

fn shared_form_stats(form: SharedForm, captures: &Captures, name: Scope) -> Stats {
    let value = captures.num(1);
    match form {
        SharedForm::Increased => Stats::named(name, ModType::Inc, value),
        SharedForm::Reduced => Stats::named(name, ModType::Inc, -value),
        SharedForm::More => Stats::named(name, ModType::More, value),
        SharedForm::Less => Stats::named(name, ModType::More, -value),
        SharedForm::Lose | SharedForm::Removes => Stats::named(name, ModType::Base, -value),
        SharedForm::Override => Stats::named(name, ModType::Override, value),
        SharedForm::Base
        | SharedForm::Gain
        | SharedForm::Grants
        | SharedForm::Penetration
        | SharedForm::BaseCost
        | SharedForm::TotalCost => Stats::named(name, ModType::Base, value),
        SharedForm::Flag => flag_stats(name),
        SharedForm::RegenFlat => resource_stats(captures, "Regen", None),
        SharedForm::RegenPercent => resource_stats(captures, "Regen", Some("Percent")),
        SharedForm::DegenFlat => resource_stats(captures, "Degen", None),
        SharedForm::DegenPercent => resource_stats(captures, "Degen", Some("Percent")),
        SharedForm::Degen => degen_stats(captures),
        SharedForm::Damage(damage) => {
            let flags = (ModFlags::NONE, damage.keyword_flags());
            damage_stats(captures.text(3), added_range(captures), flags)
        }
        SharedForm::Doubled => doubled_stats(name),
    }
}

fn flag_stats(name: Scope) -> Stats {
    if name.names == ["CurseEffectOnSelf"] {
        return Stats::named(name, ModType::More, -100.0);
    }
    let entries = name
        .names
        .iter()
        .map(|name| (name.clone(), ModType::Flag, true.into()))
        .collect();
    Stats {
        entries,
        ..Stats::default()
    }
}

fn resource_stats(captures: &Captures, kind: &str, suffix: Option<&'static str>) -> Stats {
    let Some((resources, _)) = RESOURCES.whole_line(captures.text(2)) else {
        return Stats::default();
    };
    Stats {
        suffix,
        ..Stats::named(
            resource_names(resources, kind),
            ModType::Base,
            captures.num(1),
        )
    }
}

/// The damage type with the name `word`.
pub(super) fn damage_type(word: &str) -> Option<&'static str> {
    ["Physical", "Lightning", "Cold", "Fire", "Chaos"]
        .into_iter()
        .find(|name| name.eq_ignore_ascii_case(word))
}

fn degen_stats(captures: &Captures) -> Stats {
    let Some(kind) = damage_type(captures.text(2)) else {
        return Stats::default();
    };
    let name = names(&[&format!("{kind}Degen")]);
    Stats {
        suffix: Some(""),
        ..Stats::named(name, ModType::Base, captures.num(1))
    }
}

/// The minimum and the maximum of added damage.
fn added_range(captures: &Captures) -> (f64, f64) {
    (captures.num(1), captures.num(2))
}

/// Added damage of the type `word`. A line that has no phrase for flags gets `default_flags`.
fn damage_stats(
    word: &str,
    (min, max): (f64, f64),
    default_flags: (ModFlags, KeywordFlags),
) -> Stats {
    let Some(kind) = damage_type(word) else {
        return Stats::default();
    };
    Stats {
        entries: vec![
            (format!("{kind}Min"), ModType::Base, min.into()),
            (format!("{kind}Max"), ModType::Base, max.into()),
        ],
        default_flags,
        ..Stats::default()
    }
}

/// A doubled stat: 100% more, limited so that several sources double it once.
fn doubled_stats(name: Scope) -> Stats {
    let Some(stat) = name.names.first().cloned() else {
        return Stats::default();
    };
    let doubled = format!("{stat}Doubled");
    Stats {
        entries: vec![
            (stat, ModType::More, 100.0.into()),
            (
                format!("Multiplier:{doubled}"),
                ModType::Override,
                1.0.into(),
            ),
        ],
        scope: name,
        first: Scope::default()
            .tag(multiplier(&doubled))
            .tag(global_limit(100.0, &format!("{doubled}Limit"))),
        ..Stats::default()
    }
}

/// The effect of a status in an immunity line, such as `Freeze` of `frozen`.
fn status_effect(status: &str) -> &str {
    match status {
        "bleeding" => "Bleed",
        "blinded" => "Blind",
        "chilled" => "Chill",
        "cursed" | "curses" => "Curse",
        "elemental ailments" => "ElementalAilment",
        "frozen" => "Freeze",
        "hindered" => "Hinder",
        "ignited" => "Ignite",
        "light stunned" => "Stun",
        "maimed" => "Maim",
        "poisoned" => "Poison",
        "shocked" => "Shock",
        other => other,
    }
}

/// The immunities to the one or two effects that `line` names. An effect has at most two words.
fn immune_stats(line: &mut String) -> Stats {
    let text = squash(line);
    let words = |text: &str| text.split_whitespace().count();
    let effects: Vec<&str> = text.splitn(2, " and ").collect();
    let valid = if effects.len() == 1 {
        (1..=2).contains(&words(&text)) && text != "used manually"
    } else {
        words(&text) <= 3 || effects.iter().all(|effect| words(effect) <= 2)
    };
    if !valid {
        return Stats::default();
    }
    line.clear();
    let entries = effects
        .into_iter()
        .map(|effect| {
            let effect = status_effect(effect);
            let name = effect
                .split_whitespace()
                .map(capitalize)
                .collect::<String>();
            (format!("{name}Immune"), ModType::Flag, true.into())
        })
        .collect();
    Stats {
        entries,
        ..Stats::default()
    }
}

fn build(stats: Stats, scope: &Scope) -> Vec<Mod> {
    let suffix = stats.suffix.or(scope.suffix).unwrap_or_default();
    let first_tags = stats.first.tags;
    let own_tags = stats.own_tags;
    stats
        .entries
        .into_iter()
        .enumerate()
        .map(|(index, (name, mod_type, value))| {
            let mut modifier = Mod::new(&format!("{name}{suffix}"), mod_type, value)
                .with_flags(scope.flags)
                .with_keyword_flags(scope.keyword_flags);
            modifier.tags.clone_from(&scope.tags);
            if index == 0 {
                modifier.tags.extend(first_tags.iter().cloned());
            }
            modifier.tags.extend(own_tags.get(index).cloned());
            aim(modifier, scope)
        })
        .collect()
}

/// Wraps `modifier` for the target of the line.
fn aim(mut modifier: Mod, scope: &Scope) -> Mod {
    match &scope.target {
        None => modifier,
        Some(Target::OwnAuras { banners_only }) => {
            let outer = own_aura_mod(&modifier);
            if *banners_only {
                outer
                    .with_tag(condition("BannerPlanted"))
                    .with_tag(skill_type("Banner"))
            } else {
                outer
            }
        }
        Some(Target::Aura) => {
            let tags = std::mem::take(&mut modifier.tags);
            let mut outer = if scope.only_allies {
                allies_aura(&modifier)
            } else {
                aura(&modifier)
            };
            outer.tags = tags;
            outer
        }
        Some(Target::Minions) => with_outer_tags(minion(&modifier), scope),
        Some(Target::Skill(tag)) => skill_mod(&modifier).with_tag(ModTag::clone(tag)),
        Some(Target::Enemies) => {
            if scope.enemy_actor
                && let Some(first) = modifier.tags.first_mut()
            {
                *first = first.clone().actor("enemy");
            }
            with_outer_tags(enemy(&modifier), scope)
        }
    }
}

fn with_outer_tags(mut outer: Mod, scope: &Scope) -> Mod {
    outer.tags.extend(scope.outer_tags.iter().cloned());
    outer
}
