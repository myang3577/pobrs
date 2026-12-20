//! `#flags` of the `PoE` 2 export, and the facts of a stat set that `#flags auto` infers base
//! flags from (`inferBaseFlags`).

use std::collections::BTreeSet;

use super::super::level::SkillLevel;
use super::super::lua::has_word;
use super::flag_rules::infer;
use super::skill::{Skill, weapon_classes};
use super::stat_set::Set;
use super::{StatTotals, ids};

/// Runs `#flags [auto] [<flag> | -<flag> | <flag>=false ...]`. `minion_list` is the length of the
/// skill's `#minionList`.
pub(super) fn apply(
    template: &str,
    skill: &Skill<'_>,
    set: &mut Set,
    minion_list: Option<usize>,
    args: &str,
) -> Result<(), String> {
    if has_word(args, "auto") && !skill.is_support {
        let facts = Facts::read(skill, set, minion_list)?;
        infer(&facts, &mut Inference { set });
    }
    for token in args.split_ascii_whitespace() {
        let (flag, new) = parse_token(token).ok_or_else(|| {
            format!(
                "Skills/{template}.txt: invalid #flags token '{token}' in skill {}",
                skill.granted_id
            )
        })?;
        if flag == "auto" {
            continue;
        }
        if set.flags.get(flag).copied() != new {
            set.rules.remove(flag);
        }
        match new {
            Some(value) => set.flags.insert(flag.to_owned(), value),
            None => set.flags.remove(flag),
        };
    }
    Ok(())
}

/// A token `^(%-?)(%a+)=?(%a*)$`: the flag and its new value. `-flag` removes the flag, and
/// `flag=false` sets it to `false` to stop the run time from deriving it.
fn parse_token(token: &str) -> Option<(&str, Option<bool>)> {
    let (remove, rest) = match token.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, token),
    };
    let name_len = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    let (flag, value) = rest.split_at(name_len);
    let value = value.strip_prefix('=').unwrap_or(value);
    if flag.is_empty() || !value.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    match (remove, value) {
        (true, "") => Some((flag, None)),
        (false, "") => Some((flag, Some(true))),
        (false, "false") => Some((flag, Some(false))),
        _ => None,
    }
}

/// The stats of a stat set whose contributions have a nonzero sum at any level
/// (`activeStatIds`).
fn active_stats(
    stats: &[String],
    levels: &[SkillLevel],
    constants: &[(String, f64)],
) -> BTreeSet<String> {
    let mut base = StatTotals::new();
    for (id, value) in constants {
        *base.entry(id.clone()).or_default() += value;
    }
    let mut active = BTreeSet::new();
    for level in levels {
        let mut totals = base.clone();
        for (index, id) in stats.iter().enumerate() {
            *totals.entry(id.clone()).or_default() +=
                level.values.get(index).copied().unwrap_or(1.0);
        }
        active.extend(
            totals
                .into_iter()
                .filter(|(_, value)| *value != 0.0)
                .map(|(id, _)| id),
        );
    }
    active
}

/// The length of the match of `pattern` at the start of `text`. A `[...]` part of the pattern
/// matches one of its characters, and other characters match themselves.
fn prefix_len(text: &str, pattern: &str) -> Option<usize> {
    let text = text.as_bytes();
    let pattern = pattern.as_bytes();
    let (mut at, mut part) = (0, 0);
    while part < pattern.len() {
        let byte = *text.get(at)?;
        if pattern[part] == b'[' {
            let close = part + pattern[part..].iter().position(|b| *b == b']')?;
            if !pattern[part + 1..close].contains(&byte) {
                return None;
            }
            part = close + 1;
        } else {
            if pattern[part] != byte {
                return None;
            }
            part += 1;
        }
        at += 1;
    }
    Some(at)
}

/// Whether a stat id matches the Lua pattern `<head>%a+<suffix>$`, which starts the id when
/// `anchored` (`^`) and may start anywhere otherwise.
pub(super) fn letters_between(id: &str, head: &str, suffix: &str, anchored: bool) -> bool {
    let Some(body) = id.strip_suffix(suffix) else {
        return false;
    };
    let starts = if anchored { 0..1 } else { 0..body.len() };
    starts.into_iter().any(|at| {
        body.get(at..)
            .and_then(|rest| Some(&rest[prefix_len(rest, head)?..]))
            .is_some_and(|letters| {
                !letters.is_empty() && letters.bytes().all(|b| b.is_ascii_alphabetic())
            })
    })
}

/// What `inferBaseFlags` reads of a stat set: the skill types and stat contexts of the skill,
/// and the active stats of the stat set and of the skill's first stat set.
pub(super) struct Facts {
    types: BTreeSet<String>,
    contexts: BTreeSet<String>,
    stats: BTreeSet<String>,
    pub(super) base_stats: BTreeSet<String>,
    pub(super) label_id: Option<String>,
    /// The item classes of the active skill's weapon restriction, if it has one.
    pub(super) weapons: Option<Vec<String>>,
    pub(super) minion_list: Option<usize>,
    pub(super) is_base: bool,
}

impl Facts {
    fn read(skill: &Skill<'_>, set: &Set, minion_list: Option<usize>) -> Result<Self, String> {
        let active = skill
            .granted
            .link("ActiveSkill", "ActiveSkills")?
            .ok_or_else(|| format!("{} has no ActiveSkill", skill.granted_id))?;
        let mut types: BTreeSet<String> = ids(&active.links("SkillTypes", "ActiveSkillType")?)?
            .into_iter()
            .collect();
        types.extend(skill.add_skill_types.iter().flatten().cloned());
        let contexts = ids(&active.links("StatContextFlags", "VirtualStatContextFlags")?)?
            .into_iter()
            .collect();
        let base_stats = match &skill.base_set {
            Some(base) if !set.is_base => active_stats(
                &base.stats.stats,
                &base.stats.levels,
                &base.stats.constant_stats,
            ),
            _ => BTreeSet::new(),
        };
        let has_requirement = active
            .link("WeaponRestrictions", "ActiveSkillWeaponRequirement")?
            .is_some();
        Ok(Self {
            types,
            contexts,
            stats: active_stats(&set.stats, &set.levels, &set.constant_stats),
            base_stats,
            label_id: set.label_id.clone(),
            weapons: has_requirement
                .then(|| weapon_classes(active))
                .transpose()?,
            minion_list,
            is_base: set.is_base,
        })
    }

    /// Whether the skill has the skill type `name`.
    pub(super) fn t(&self, name: &str) -> bool {
        self.types.contains(name)
    }

    /// Whether the stat set has the active stat `name`.
    pub(super) fn s(&self, name: &str) -> bool {
        self.stats.contains(name)
    }

    /// Whether the skill has the stat context `name`.
    pub(super) fn c(&self, name: &str) -> bool {
        self.contexts.contains(name)
    }

    /// Whether an active stat matches `<head>%a+<suffix>$`.
    pub(super) fn any_stat(&self, head: &str, suffix: &str, anchored: bool) -> bool {
        self.stats
            .iter()
            .any(|id| letters_between(id, head, suffix, anchored))
    }

    pub(super) const fn stats(&self) -> &BTreeSet<String> {
        &self.stats
    }
}

/// The base flags that the inference sets, with the rules that set each.
pub(super) struct Inference<'s> {
    set: &'s mut Set,
}

impl Inference<'_> {
    pub(super) fn add(&mut self, flag: &str, enabled: bool, rule: &'static str) {
        self.add_value(flag, enabled, rule, true);
    }

    /// Sets `flag` to `value` when `enabled`, and records the rule. A changed value starts a new
    /// list of rules.
    pub(super) fn add_value(&mut self, flag: &str, enabled: bool, rule: &'static str, value: bool) {
        if !enabled {
            return;
        }
        if self.set.flags.get(flag) != Some(&value) {
            self.set.flags.insert(flag.to_owned(), value);
            self.set.rules.insert(flag.to_owned(), Vec::new());
        }
        self.set
            .rules
            .entry(flag.to_owned())
            .or_default()
            .push(rule);
    }

    pub(super) fn flag(&self, flag: &str) -> bool {
        self.set.flags.get(flag) == Some(&true)
    }
}

#[cfg(test)]
mod tests {
    use super::{letters_between, parse_token};

    #[test]
    fn stat_patterns_need_letters_between_the_parts() {
        let dot = "_damage_to_deal_per_minute";
        assert!(letters_between(
            "base_fire_damage_to_deal_per_minute",
            "base_",
            dot,
            true
        ));
        assert!(!letters_between(
            "base_fire_2_damage_to_deal_per_minute",
            "base_",
            dot,
            true
        ));
        let hit = "m[ia][nx]imum_base_";
        assert!(letters_between(
            "spell_minimum_base_fire_damage",
            hit,
            "_damage",
            false
        ));
        assert!(letters_between(
            "spell_maximum_base_cold_damage",
            hit,
            "_damage",
            false
        ));
        assert!(!letters_between(
            "spell_minimum_base_fire_damage",
            hit,
            "_damage",
            true
        ));
        assert!(!letters_between(
            "spell_medium_base_fire_damage",
            hit,
            "_damage",
            false
        ));
    }

    #[test]
    fn flag_tokens_set_clear_or_remove_a_flag() {
        assert_eq!(parse_token("duration"), Some(("duration", Some(true))));
        assert_eq!(parse_token("hit=false"), Some(("hit", Some(false))));
        assert_eq!(parse_token("-melee"), Some(("melee", None)));
        assert_eq!(parse_token("-melee=false"), None);
        assert_eq!(parse_token("hit=true"), None);
        assert_eq!(parse_token("--x"), None);
    }
}
