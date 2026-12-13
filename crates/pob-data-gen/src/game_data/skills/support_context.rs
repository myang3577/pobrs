//! Support context suffix parsing for `PoE` 2 support-granted skills (`Data.lua`).
//!
//! Supports that grant both an attack and a spell version of a skill export names such as
//! `"Mana Flare (<<support_context_spell>>)"` or `"Mana Flare(<<support_context_attack>>)"`.
//! Upstream strips the suffix from `grantedEffect.name` and stores the context on
//! `grantedEffect.supportContext`.

use super::SkillDef;

/// Splits a trailing `(<<support_context_<context>>>)` suffix from `name`, returning the trimmed
/// base name and context name. Matches upstream `^(.-)%s*%(<<support_context_(%a+)>>%)$`.
pub(super) fn split_support_context(name: &str) -> Option<(&str, &str)> {
    let body = name.strip_suffix(">>)")?;
    let (prefix, context) = body.rsplit_once("(<<support_context_")?;
    if context.is_empty() || !context.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }
    Some((prefix.trim_end(), context))
}

/// Strips a `(<<support_context_...>>)` suffix from `skill.name` into `skill.support_context`
/// when `skill.support_context` is not set yet.
pub(super) fn normalize(skill: &mut SkillDef) {
    if skill.support_context.is_some() {
        return;
    }
    if let Some((base, context)) = split_support_context(&skill.name) {
        let base = base.to_owned();
        let context = context.to_owned();
        skill.name = base;
        skill.support_context = Some(context);
    }
}

/// Formats `name` with its capitalized `support_context` suffix
/// (`calcs.getActiveSkillDisplayName`).
pub(super) fn display_name(name: &str, support_context: Option<&str>) -> String {
    let Some(context) = support_context else {
        return name.to_owned();
    };
    let mut chars = context.chars();
    let Some(first) = chars.next() else {
        return name.to_owned();
    };
    format!("{name} ({}{})", first.to_ascii_uppercase(), chars.as_str())
}

#[cfg(test)]
mod tests {
    use super::{display_name, normalize, split_support_context};
    use crate::game_data::SkillDef;

    #[test]
    fn splits_support_context_with_or_without_space() {
        assert_eq!(
            split_support_context("Fan the Flames (<<support_context_spell>>)"),
            Some(("Fan the Flames", "spell"))
        );
        assert_eq!(
            split_support_context("Mana Flare(<<support_context_attack>>)"),
            Some(("Mana Flare", "attack"))
        );
        assert_eq!(split_support_context("Fireball"), None);
        assert_eq!(split_support_context("Bad (<<support_context_123>>)"), None);
        assert_eq!(split_support_context("Bad (<<support_context_>>)"), None);
    }

    #[test]
    fn normalizes_skill_def_and_formats_display_name() {
        let mut skill = SkillDef {
            name: "Mana Flare(<<support_context_attack>>)".to_owned(),
            ..SkillDef::default()
        };
        normalize(&mut skill);
        assert_eq!(skill.name, "Mana Flare");
        assert_eq!(skill.support_context.as_deref(), Some("attack"));
        assert_eq!(skill.display_name(), "Mana Flare (Attack)");
        assert_eq!(display_name("Fireball", None), "Fireball");
    }
}
