//! Phrases and lines that name a skill (`skillNameList` and `preSkillNameList` upstream).

use std::sync::LazyLock;

use pob_core::mod_db::{Mod, ModTag};

use super::modifiers::{base, pascal_case, skill_mod};
use super::scope::Scope;
use super::tables::skill_names::{SKILLS, Trait};
use super::tags::{condition, global_effect};

struct Skill {
    name: &'static str,
    lower: String,
    traits: &'static [Trait],
}

impl Skill {
    fn has(&self, wanted: Trait) -> bool {
        self.traits.contains(&wanted)
    }

    fn tag(&self) -> ModTag {
        ModTag::skill_name(&[self.name])
    }
}

static NAMES: LazyLock<Vec<Skill>> = LazyLock::new(|| {
    SKILLS
        .iter()
        .map(|&(name, traits)| Skill {
            name,
            lower: name.to_lowercase(),
            traits,
        })
        .collect()
});

/// Removes a skill name with its verb from the start of `line`.
pub(super) fn take_skill_prefix(line: &mut String) -> Option<Scope> {
    let (skill, after) = NAMES
        .iter()
        .filter_map(|skill| Some((skill, skill_tail(line, skill)?)))
        .max_by_key(|(skill, _)| skill.lower.len())?;
    let grants = after.strip_prefix("grants ");
    let totem_grants = after.strip_prefix("totem grants ");
    let buff = grants
        .filter(|_| skill.has(Trait::Buff))
        .or_else(|| totem_grants.filter(|_| skill.has(Trait::Totem)));
    if let Some(rest) = buff {
        let rest = ["an additional ", "a additional ", "additional "]
            .iter()
            .find_map(|article| rest.strip_prefix(article))
            .unwrap_or(rest);
        *line = rest.to_owned();
        let scope = Scope::default().for_skill(skill.tag());
        return Some(scope.tag(global_effect("Buff", "")));
    }
    let totem = after
        .strip_prefix("totem deals ")
        .filter(|_| skill.has(Trait::Totem));
    let verb = || {
        ["has a ", "has ", "deals ", "damage "]
            .iter()
            .find_map(|verb| after.strip_prefix(verb))
    };
    *line = totem.or_else(verb).unwrap_or(after).to_owned();
    Some(Scope::default().tag(skill.tag()))
}

/// The text of `line` after the name of `skill`.
fn skill_tail<'a>(line: &'a str, skill: &Skill) -> Option<&'a str> {
    line.strip_prefix(skill.lower.as_str())?.strip_prefix(' ')
}

/// Removes the first skill name, or phrase with a skill name, from `line`.
pub(super) fn take_skill_name(line: &mut String) -> Option<Scope> {
    let mut best: Option<(usize, usize, Scope)> = None;
    for skill in NAMES.iter() {
        for (start, end, scope) in skill_phrases(line, skill) {
            let better = best
                .as_ref()
                .is_none_or(|(old_start, old_end, _)| (start, *old_end) < (*old_start, end));
            if better {
                best = Some((start, end, scope));
            }
        }
    }
    let (start, end, scope) = best?;
    line.replace_range(start..end, "");
    Some(scope)
}

fn skill_phrases(line: &str, skill: &Skill) -> Vec<(usize, usize, Scope)> {
    let Some(at) = line.find(skill.lower.as_str()) else {
        return Vec::new();
    };
    let end = at + skill.lower.len();
    let (before, after) = (&line[..at], &line[end..]);
    let mut found = Vec::new();
    if before.ends_with(' ') && after.starts_with(' ') {
        found.push((at - 1, end + 1, Scope::default().tag(skill.tag())));
    }
    if skill.has(Trait::Aura) {
        for phrase in ["while affected by ", "while using "] {
            if before.ends_with(phrase) {
                let var = format!("AffectedBy{}", skill.name.replace(' ', ""));
                found.push((
                    at - phrase.len(),
                    end,
                    Scope::default().tag(condition(&var)),
                ));
            }
        }
    }
    let seconds = after.strip_prefix(" in the past ").map(|rest| {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        (digits, rest)
    });
    if skill.has(Trait::Curse)
        && before.ends_with("if you've cast ")
        && let Some((digits, rest)) = seconds
        && rest[digits..].starts_with(" seconds")
    {
        let var = format!("SelfCast{}", pascal_case(skill.name));
        let phrase_end = end + " in the past ".len() + digits + " seconds".len();
        let start = at - "if you've cast ".len();
        found.push((start, phrase_end, Scope::default().tag(condition(&var))));
    }
    found
}

/// Parses a line about the projectiles or chains of one skill.
pub(super) fn parse_skill_line(line: &str) -> Option<Vec<Mod>> {
    NAMES.iter().find_map(|skill| {
        let modifier = projectile_modifier(skill, skill_tail(line, skill)?)?;
        Some(vec![modifier.with_tag(skill.tag())])
    })
}

/// The modifier of `<skill> chains|pierces|fires <count> ...`.
fn projectile_modifier(skill: &Skill, rest: &str) -> Option<Mod> {
    let (verb, rest) = rest.split_once(' ')?;
    let (count, object) = count_and_object(rest)?;
    let object = object.strip_prefix("shard ").unwrap_or(object);
    match (verb, object) {
        ("chains", "time" | "times") if skill.has(Trait::Chaining) => {
            Some(skill_mod(&base("ChainCountMax", count)))
        }
        ("pierces", "target" | "targets") if skill.has(Trait::Projectile) => {
            Some(base("PierceCount", count))
        }
        ("fires", "projectile" | "projectiles") if skill.has(Trait::Projectile) => {
            Some(skill_mod(&base("ProjectileCount", count)))
        }
        _ => None,
    }
}

/// Reads `an additional <object>`, `an additional <n> <object>`, or `<n> additional <object>`.
fn count_and_object(text: &str) -> Option<(f64, &str)> {
    let Some(rest) = text.strip_prefix("an additional ") else {
        let (count, object) = text.split_once(" additional ")?;
        return Some((count.parse().ok()?, object));
    };
    match rest.split_once(' ') {
        Some((count, object)) => Some((count.parse().ok()?, object)),
        None => Some((1.0, rest)),
    }
}
