//! Phrases and lines that name a skill (`skillNameList` and `preSkillNameList` upstream),
//! derived from the loaded [`GameDataBundle`].

use std::collections::{BTreeMap, HashSet};

use pob_core::mod_db::{KeywordFlags, Mod, ModTag};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef, SkillOrigin};

use super::modifiers::{base, inc, pascal_case, skill_mod};
use super::scope::Scope;
use super::tags::{condition, global_effect};

/// Skills from older versions of the game that cannot be obtained anymore and whose names collide
/// with stat words (`deprecatedSkillNames` in upstream `ModParser.lua`).
const DEPRECATED_SKILL_NAMES: &[&str] = &["Flammability"];

/// Properties of an active skill gem that unlock additional modifier wordings.
#[derive(Clone, Copy, Default)]
struct SkillTraits {
    bits: u16,
}

impl SkillTraits {
    const AURA: u16 = 1 << 0;
    const BUFF: u16 = 1 << 1;
    const CHAINING: u16 = 1 << 2;
    const CURSE: u16 = 1 << 3;
    const MINE: u16 = 1 << 4;
    const TRAP: u16 = 1 << 5;
    const BOW: u16 = 1 << 6;
    const PROJECTILE: u16 = 1 << 7;
    const TOTEM: u16 = 1 << 8;

    fn collect(gem: &GemDef, granted: &SkillDef) -> Self {
        let mut bits = 0;
        for tag in &gem.tags {
            bits |= match tag.as_str() {
                "aura" | "herald" => Self::AURA,
                "chaining" => Self::CHAINING,
                "curse" => Self::CURSE,
                "mine" => Self::MINE,
                "trap" => Self::TRAP,
                "bow" => Self::BOW,
                "projectile" => Self::PROJECTILE,
                "totem" => Self::TOTEM,
                _ => 0,
            };
        }
        if has_buff_trait(granted) {
            bits |= Self::BUFF;
        }
        Self { bits }
    }

    const fn has(self, mask: u16) -> bool {
        (self.bits & mask) != 0
    }
}

fn is_skipped_skill(granted: &SkillDef) -> bool {
    granted.hidden
        || granted.is_support
        || granted.origin == SkillOrigin::Item
        || DEPRECATED_SKILL_NAMES.contains(&granted.name.as_str())
}

fn has_buff_trait(granted: &SkillDef) -> bool {
    granted.skill_types.iter().any(|ty| ty == "Buff")
        || granted
            .stat_sets
            .iter()
            .flat_map(|set| &set.base_flags)
            .any(|flag| flag == "buff")
}

struct Skill {
    name: Box<str>,
    lower: Box<str>,
    traits: SkillTraits,
}

impl Skill {
    const fn has(&self, mask: u16) -> bool {
        self.traits.has(mask)
    }

    fn tag(&self) -> ModTag {
        ModTag::skill_name(&[&self.name])
    }
}

/// Active skill names and traits built from the loaded game data.
#[derive(Default)]
pub(super) struct SkillNames {
    skills: Vec<Skill>,
    lower_set: HashSet<Box<str>>,
}

impl SkillNames {
    /// Collects active, non-hidden, non-item skill names and their parser traits from `data`.
    pub(super) fn from_bundle(data: &GameDataBundle) -> Self {
        let mut by_name: BTreeMap<String, SkillTraits> = BTreeMap::new();
        for gem in &data.gems {
            let Some(granted) = data.skill_by_id(&gem.granted_effect_id) else {
                continue;
            };
            if is_skipped_skill(granted) {
                continue;
            }
            let traits = SkillTraits::collect(gem, granted);
            by_name.entry(granted.name.clone()).or_default().bits |= traits.bits;
        }
        let mut lower_set = HashSet::with_capacity(by_name.len());
        let skills = by_name
            .into_iter()
            .map(|(name, traits)| {
                let lower: Box<str> = name.to_lowercase().into();
                lower_set.insert(lower.clone());
                Skill {
                    name: name.into(),
                    lower,
                    traits,
                }
            })
            .collect();
        Self { skills, lower_set }
    }

    pub(super) const fn len(&self) -> usize {
        self.skills.len()
    }

    pub(super) fn contains_lower(&self, lower: &str) -> bool {
        self.lower_set.contains(lower)
    }

    /// Removes a skill name with its verb from the start of `line`.
    pub(super) fn take_skill_prefix(&self, line: &mut String) -> Option<Scope> {
        let (skill, after) = self
            .skills
            .iter()
            .filter_map(|skill| Some((skill, skill_tail(line, skill)?)))
            .max_by_key(|(skill, _)| skill.lower.len())?;
        let grants = after.strip_prefix("grants ");
        let totem_grants = after.strip_prefix("totem grants ");
        let buff = grants
            .filter(|_| skill.has(SkillTraits::BUFF))
            .or_else(|| totem_grants.filter(|_| skill.has(SkillTraits::TOTEM)));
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
            .filter(|_| skill.has(SkillTraits::TOTEM));
        let verb = || {
            ["has a ", "has ", "deals ", "damage "]
                .iter()
                .find_map(|verb| after.strip_prefix(verb))
        };
        *line = totem.or_else(verb).unwrap_or(after).to_owned();
        Some(Scope::default().tag(skill.tag()))
    }

    /// Removes the first skill name, or phrase with a skill name, from `line`.
    pub(super) fn take_skill_name(&self, line: &mut String) -> Option<Scope> {
        let mut best: Option<(usize, usize, Scope)> = None;
        for skill in &self.skills {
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

    /// Parses a line about the projectiles, chains, or throwing speed of one skill.
    pub(super) fn parse_skill_line(&self, line: &str) -> Option<Vec<Mod>> {
        self.skills.iter().find_map(|skill| {
            let modifier = skill_line_modifier(skill, line)?;
            Some(vec![modifier.with_tag(skill.tag())])
        })
    }
}

/// The text of `line` after the name of `skill`.
fn skill_tail<'a>(line: &'a str, skill: &Skill) -> Option<&'a str> {
    line.strip_prefix(skill.lower.as_ref())?.strip_prefix(' ')
}

fn skill_phrases(line: &str, skill: &Skill) -> Vec<(usize, usize, Scope)> {
    let Some(at) = line.find(skill.lower.as_ref()) else {
        return Vec::new();
    };
    let end = at + skill.lower.len();
    let (before, after) = (&line[..at], &line[end..]);
    let mut found = Vec::new();
    if before.ends_with(' ') && after.starts_with(' ') {
        found.push((at - 1, end + 1, Scope::default().tag(skill.tag())));
    }
    if skill.has(SkillTraits::AURA) {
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
    if skill.has(SkillTraits::CURSE)
        && before.ends_with("if you've cast ")
        && let Some((digits, rest)) = seconds
        && rest[digits..].starts_with(" seconds")
    {
        let var = format!("SelfCast{}", pascal_case(&skill.name));
        let phrase_end = end + " in the past ".len() + digits + " seconds".len();
        let start = at - "if you've cast ".len();
        found.push((start, phrase_end, Scope::default().tag(condition(&var))));
    }
    found
}

fn skill_line_modifier(skill: &Skill, line: &str) -> Option<Mod> {
    if let Some(rest) = skill_tail(line, skill) {
        if let Some(modifier) = projectile_modifier(skill, rest) {
            return Some(modifier);
        }
        if skill.has(SkillTraits::MINE)
            && let Some(speed) = rest
                .strip_prefix("has ")
                .and_then(|s| s.strip_suffix("% increased throwing speed"))
                .and_then(|n| n.parse::<f64>().ok())
        {
            return Some(skill_mod(&inc("MineLayingSpeed", speed)));
        }
    }
    if skill.has(SkillTraits::TRAP)
        && let Some(rest) = line.strip_suffix(" throwing speed")
        && let Some(prefix) = rest.strip_suffix(skill.lower.as_ref())
        && let Some(speed) = prefix
            .strip_suffix("% increased ")
            .and_then(|n| n.parse::<f64>().ok())
    {
        return Some(skill_mod(&inc("TrapThrowingSpeed", speed)));
    }
    None
}

/// The modifier of `<skill> chains|pierces|fires <count> ...`.
fn projectile_modifier(skill: &Skill, rest: &str) -> Option<Mod> {
    let (verb, rest) = rest.split_once(' ')?;
    let (count, object) = count_and_object(rest)?;
    let object = object.strip_prefix("shard ").unwrap_or(object);
    match (verb, object) {
        ("chains", "time" | "times") if skill.has(SkillTraits::CHAINING) => {
            Some(skill_mod(&base("ChainCountMax", count)))
        }
        ("pierces", "target" | "targets") if skill.has(SkillTraits::PROJECTILE) => {
            Some(base("PierceCount", count))
        }
        ("fires", "arrow" | "arrows") if skill.has(SkillTraits::BOW) => Some(skill_mod(
            &base("ProjectileCount", count).with_keyword_flags(KeywordFlags::ARROW),
        )),
        ("fires", "projectile" | "projectiles")
            if skill.has(SkillTraits::BOW | SkillTraits::PROJECTILE) =>
        {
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
