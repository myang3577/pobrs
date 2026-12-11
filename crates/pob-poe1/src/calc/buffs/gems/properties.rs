//! Gem level and quality modifiers (`GemProperty` and `SupportedGemProperty`).

use pob_core::mod_db::{EvalConfig, ModStore, ModValue};
use pob_data_gen::game_data::SkillDef;

#[expect(
    clippy::cast_possible_truncation,
    reason = "gem property shifts are small signed values"
)]
fn gem_property(
    db: &dyn ModStore,
    skill: &SkillDef,
    tags: &[String],
    slot: Option<&str>,
    key: &str,
) -> i32 {
    let has_type = |word: &str| {
        skill
            .skill_types
            .iter()
            .any(|t| t.eq_ignore_ascii_case(word))
    };
    let has_tag = |word: &str| tags.iter().any(|tag| tag.eq_ignore_ascii_case(word));
    let word_matches = |word: &str| match word {
        "skill" | "grants_active_skill" => !skill.is_support,
        "support" => skill.is_support,
        "aoe" => has_tag("area"),
        "non-exceptional" => !has_tag("exceptional"),
        "non-vaal" => !has_tag("vaal"),
        "elemental" => ["Fire", "Cold", "Lightning"].iter().any(|t| has_type(t)),
        _ => has_type(word) || has_tag(word),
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
    let matches = |keyword: &str| {
        keyword == "all"
            || keyword == name
            || keyword == plain_name
            || is_base_name(keyword)
            || keyword.split_whitespace().all(word_matches)
    };
    let cfg = EvalConfig {
        slot_name: slot.map(str::to_owned),
        ..EvalConfig::default()
    };
    let total: f64 = db
        .list(&["GemProperty"], &cfg)
        .iter()
        .filter_map(|value| match value {
            ModValue::ListEntry(entry) => Some(entry),
            _ => None,
        })
        .filter(|entry| matches!(entry.get("key"), Some(ModValue::Text(k)) if k == key))
        .filter(|entry| matches!(entry.get("keyword"), Some(ModValue::Text(k)) if matches(k)))
        .filter_map(|entry| entry.get("value")?.as_number())
        .sum();
    total.round() as i32
}

/// Gem level after applying `GemProperty` modifiers such as "+1 to Level of all Spell Skill Gems".
pub(in crate::calc) fn gem_level(
    db: &dyn ModStore,
    skill: &SkillDef,
    tags: &[String],
    slot: Option<&str>,
    base: u32,
) -> u32 {
    base.saturating_add_signed(gem_property(db, skill, tags, slot, "level"))
        .max(1)
}

/// Extra gem quality from `GemProperty` modifiers.
pub(in crate::calc) fn quality_bonus(
    db: &dyn ModStore,
    skill: &SkillDef,
    tags: &[String],
    slot: Option<&str>,
) -> u32 {
    u32::try_from(gem_property(db, skill, tags, slot, "quality")).unwrap_or(0)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "support level/quality bonuses are small non-negative integers"
)]
/// Extra active gem level or quality from linked support `SupportedGemProperty` modifiers.
pub(in crate::calc) fn support_gem_bonus(db: &dyn ModStore, cfg: &EvalConfig, key: &str) -> u32 {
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
    total.max(0.0).round() as u32
}
