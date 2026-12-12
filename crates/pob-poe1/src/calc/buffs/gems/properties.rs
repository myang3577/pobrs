//! Gem level and quality modifiers (`GemProperty` and `SupportedGemProperty`).

use pob_core::mod_db::{EvalConfig, ModStore, ModTag, ModType, ModValue};
use pob_data_gen::game_data::SkillDef;

/// Whether a `GemProperty` keyword matches the gem `skill` with `tags` (`calcLib.gemIsType`).
fn keyword_matches(skill: &SkillDef, tags: &[String], keyword: &str) -> bool {
    // Words match the tags of the gem, not the types of its effect (`calcLib.gemIsType`): the
    // support effect of Automation is a "skill gem".
    let has_tag = |word: &str| tags.iter().any(|tag| tag.eq_ignore_ascii_case(word));
    let word_matches = |word: &str| match word {
        "skill" | "grants_active_skill" => has_tag("grants_active_skill") && !has_tag("support"),
        "aoe" => has_tag("area"),
        "non-exceptional" => !has_tag("exceptional"),
        "non-vaal" => !has_tag("vaal"),
        "elemental" => ["fire", "cold", "lightning"].iter().any(|t| has_tag(t)),
        _ => has_tag(word),
    };
    let name = skill.name.to_lowercase();
    let plain_name = name.strip_prefix("vaal ").unwrap_or(&name);
    // Transfigured gems have an `Alt<letter>` id suffix. The base gem id usually names the base
    // gem, but not always (`SweepAltX` is "Holy Sweep of Hammerfalls"), so the display name
    // "<base gem> of <suffix>" is also matched.
    let base_id = skill
        .id
        .strip_suffix(|c: char| c.is_ascii_uppercase())
        .and_then(|id| id.strip_suffix("Alt"))
        .map(str::to_ascii_lowercase);
    let is_base_name = |keyword: &str| {
        base_id.as_deref().is_some_and(|id| {
            let squashed: String = keyword
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .collect();
            squashed == id
                || name
                    .strip_prefix(keyword)
                    .is_some_and(|rest| rest.starts_with(" of "))
        })
    };
    // A multi-word keyword such as "lightning spell" needs every word to match. The name tests
    // match `calcLib.gemIsType`: the gem name, the name without "vaal ", or the base gem.
    keyword == "all"
        || keyword == name
        || keyword == plain_name
        || is_base_name(keyword)
        || keyword.split_whitespace().all(word_matches)
}

/// The value of a `GemProperty` entry of `key` that matches the gem.
fn property_value(value: &ModValue, skill: &SkillDef, tags: &[String], key: &str) -> Option<f64> {
    let ModValue::ListEntry(entry) = value else {
        return None;
    };
    let key_matches = matches!(entry.get("key"), Some(ModValue::Text(k)) if k == key);
    let keyword =
        matches!(entry.get("keyword"), Some(ModValue::Text(k)) if keyword_matches(skill, tags, k));
    (key_matches && keyword)
        .then(|| entry.get("value")?.as_number())
        .flatten()
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "gem property shifts are small signed values"
)]
fn gem_property(
    db: &dyn ModStore,
    skill: &SkillDef,
    tags: &[String],
    cfg: &EvalConfig,
    key: &str,
) -> i32 {
    let total: f64 = db
        .list(&["GemProperty"], cfg)
        .iter()
        .filter_map(|value| property_value(value, skill, tags, key))
        .sum();
    total.round() as i32
}

/// The socketed-item and global bonuses of a gem property (`applyGemMods`).
pub(in crate::calc) fn gem_property_sources(
    db: &dyn ModStore,
    (skill, tags): (&SkillDef, &[String]),
    cfg: &EvalConfig,
    key: &str,
) -> (f64, f64) {
    let mut totals = (0.0, 0.0);
    for entry in db.tabulate(Some(ModType::List), &["GemProperty"], cfg) {
        if let Some(value) = property_value(&entry.value, skill, tags, key) {
            if entry
                .source_mod
                .tags
                .iter()
                .any(|tag| matches!(tag, ModTag::SocketedIn(_)))
            {
                totals.0 += value;
            } else {
                totals.1 += value;
            }
        }
    }
    totals
}

/// Gem level after applying `GemProperty` modifiers such as "+1 to Level of all Spell Skill Gems".
pub(in crate::calc) fn gem_level(
    db: &dyn ModStore,
    skill: &SkillDef,
    tags: &[String],
    cfg: &EvalConfig,
    base: u32,
) -> u32 {
    base.saturating_add_signed(gem_property(db, skill, tags, cfg, "level"))
        .max(1)
}

/// Extra gem quality from `GemProperty` modifiers.
pub(in crate::calc) fn quality_bonus(
    db: &dyn ModStore,
    skill: &SkillDef,
    tags: &[String],
    cfg: &EvalConfig,
) -> u32 {
    u32::try_from(gem_property(db, skill, tags, cfg, "quality")).unwrap_or(0)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "support level/quality bonuses are small integers"
)]
/// Added active gem level or quality from linked support `SupportedGemProperty` modifiers.
pub(in crate::calc) fn support_gem_bonus(db: &dyn ModStore, cfg: &EvalConfig, key: &str) -> i32 {
    let total: f64 = db
        .list(&["SupportedGemProperty"], cfg)
        .iter()
        .filter_map(|v| match v {
            ModValue::ListEntry(entry) => Some(entry),
            _ => None,
        })
        .filter(|e| matches!(e.get("key"), Some(ModValue::Text(k)) if k == key))
        .filter(
            |e| matches!(e.get("keyword"), Some(ModValue::Text(k)) if k == "grants_active_skill"),
        )
        .filter_map(|e| e.get("value")?.as_number())
        .sum();
    total.round() as i32
}
