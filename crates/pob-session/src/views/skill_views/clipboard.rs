//! Skill group clipboard serialization and parsing in upstream `CopySocketGroup` format.

use std::fmt::Write as _;

use pob_build::{GemCorruption, GemPaste, GroupWeaponSets, SkillGroupPaste};
use pob_core::build_xml::{SkillCount, SkillWeaponSets};
use serde_json::Value;

use super::SkillGroupView;

const DEFAULT_LEVEL: u32 = 20;
const DEFAULT_QUALITY: u32 = 0;
const MIN_LEVEL: u32 = 1;
const MIN_QUALITY: u32 = 0;
const DISABLED_TOKEN: &str = "DISABLED";

fn enabled_weapon_sets(flags: [bool; 3], limit: usize) -> Vec<u8> {
    let mut result = Vec::new();
    for (idx, &enabled) in flags.iter().take(limit).enumerate() {
        if enabled && let Ok(num) = u8::try_from(idx + 1) {
            result.push(num);
        }
    }
    result
}

fn format_enabled_sets(enabled: &[u8]) -> String {
    if let [single] = enabled {
        format!("Set {single}")
    } else {
        let joined: Vec<String> = enabled.iter().map(u8::to_string).collect();
        format!("Sets {}", joined.join(", "))
    }
}

/// Formats `group_sets` in upstream `GetSocketGroupWeaponSetLabel` text.
#[must_use]
pub fn weapon_set_label(group_sets: GroupWeaponSets) -> String {
    let flags = [
        group_sets.sets.set1,
        group_sets.sets.set2,
        group_sets.sets.set3,
    ];
    let active_count = usize::try_from(group_sets.count.clamp(2, 3)).unwrap_or(2);
    if flags.iter().take(active_count).all(|&enabled| enabled) {
        return if active_count == 3 {
            "All".to_owned()
        } else {
            "Both".to_owned()
        };
    }
    let enabled = enabled_weapon_sets(flags, active_count);
    if enabled.is_empty() {
        format_enabled_sets(&enabled_weapon_sets(flags, 3))
    } else {
        format_enabled_sets(&enabled)
    }
}

const fn corruption_suffix(corruption: Option<GemCorruption>) -> &'static str {
    match corruption {
        Some(GemCorruption::Corrupted) => " C",
        Some(GemCorruption::LevelUp) => " C+1",
        Some(GemCorruption::LevelDown) => " C-1",
        Some(GemCorruption::None) | None => "",
    }
}

/// Serializes `group` in upstream `CopySocketGroup` text format with `\r\n` line endings.
#[must_use]
pub fn format_skill_group(group: &SkillGroupView) -> String {
    let mut lines: Vec<String> = Vec::new();
    if let Some(label) = group.label.as_deref()
        && !label.trim().is_empty()
    {
        lines.push(format!("Label: {label}"));
    }
    if let Some(slot) = group.slot.as_deref() {
        lines.push(format!("Slot: {slot}"));
    }
    if let Some(weapon_sets) = group.weapon_sets {
        lines.push(format!("Weapon Set: {}", weapon_set_label(weapon_sets)));
    }
    for gem in &group.gems {
        let state = if gem.enabled { "" } else { DISABLED_TOKEN };
        let level = gem.level.unwrap_or(MIN_LEVEL);
        let quality = gem.quality.unwrap_or(DEFAULT_QUALITY);
        let corruption = corruption_suffix(gem.corruption);
        lines.push(format!(
            "{} {level}/{quality} {state} {}{corruption}",
            gem.name_spec,
            gem.count.short_text()
        ));
    }
    let mut out = String::new();
    for line in lines {
        let _ = write!(out, "{line}\r\n");
    }
    out
}

fn weapon_sets_from_label(value: &str) -> SkillWeaponSets {
    match value {
        "set1" => {
            return SkillWeaponSets {
                set1: true,
                set2: false,
                set3: false,
            };
        }
        "set2" => {
            return SkillWeaponSets {
                set1: false,
                set2: true,
                set3: false,
            };
        }
        "set3" => {
            return SkillWeaponSets {
                set1: false,
                set2: false,
                set3: true,
            };
        }
        _ => {}
    }
    let rest = value
        .strip_prefix("Sets ")
        .or_else(|| value.strip_prefix("Set "));
    let Some(rest) = rest else {
        return SkillWeaponSets::ALL;
    };
    if !rest
        .bytes()
        .all(|b| b.is_ascii_digit() || b == b',' || b == b' ')
    {
        return SkillWeaponSets::ALL;
    }
    let parsed = SkillWeaponSets {
        set1: rest.contains('1'),
        set2: rest.contains('2'),
        set3: rest.contains('3'),
    };
    if parsed.set1 || parsed.set2 || parsed.set3 {
        parsed
    } else {
        SkillWeaponSets::ALL
    }
}

fn weapon_sets_from_json(value: Option<&Value>) -> SkillWeaponSets {
    match value {
        Some(Value::Object(map)) => {
            let parsed = SkillWeaponSets {
                set1: map.get("set1").and_then(Value::as_bool) != Some(false),
                set2: map.get("set2").and_then(Value::as_bool) != Some(false),
                set3: map.get("set3").and_then(Value::as_bool) != Some(false),
            };
            if parsed.set1 || parsed.set2 || parsed.set3 {
                parsed
            } else {
                SkillWeaponSets::ALL
            }
        }
        Some(Value::String(text)) => weapon_sets_from_label(text),
        _ => SkillWeaponSets::ALL,
    }
}

fn normalize_json_u32(value: Option<&Value>, fallback: u32, min: u32) -> u32 {
    let Some(num) = value.and_then(Value::as_f64) else {
        return fallback;
    };
    if !num.is_finite() {
        return fallback;
    }
    let floored = num.floor();
    if floored <= f64::from(min) {
        return min;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Floored value is clamped to finite non-negative u32 range."
    )]
    let clamped = floored.min(f64::from(u32::MAX)) as u32;
    clamped.max(min)
}

fn parse_corruption_json(value: Option<&Value>) -> GemCorruption {
    match value.and_then(Value::as_str) {
        Some("corrupted") => GemCorruption::Corrupted,
        Some("level_up") => GemCorruption::LevelUp,
        Some("level_down") => GemCorruption::LevelDown,
        _ => GemCorruption::None,
    }
}

fn parse_json_gem(value: &Value) -> Option<GemPaste> {
    let map = value.as_object()?;
    let name_spec = map.get("name_spec")?.as_str()?.to_owned();
    Some(GemPaste {
        name_spec,
        gem_id: map.get("gem_id").and_then(Value::as_str).map(str::to_owned),
        skill_id: map
            .get("skill_id")
            .and_then(Value::as_str)
            .map(str::to_owned),
        level: normalize_json_u32(map.get("level"), DEFAULT_LEVEL, MIN_LEVEL),
        quality: normalize_json_u32(map.get("quality"), DEFAULT_QUALITY, MIN_QUALITY),
        enabled: map.get("enabled").and_then(Value::as_bool) != Some(false),
        count: map
            .get("count")
            .and_then(Value::as_f64)
            .and_then(SkillCount::new)
            .unwrap_or(SkillCount::ONE),
        corruption: parse_corruption_json(map.get("corruption")),
    })
}

fn parse_json_group(text: &str) -> Option<SkillGroupPaste> {
    let Value::Object(map) = serde_json::from_str::<Value>(text).ok()? else {
        return None;
    };
    let gems = map.get("gems")?.as_array()?;
    let parsed_gems = gems.iter().filter_map(parse_json_gem).collect();
    Some(SkillGroupPaste {
        label: map.get("label").and_then(Value::as_str).map(str::to_owned),
        slot: map.get("slot").and_then(Value::as_str).map(str::to_owned),
        enabled: map.get("enabled").and_then(Value::as_bool) != Some(false),
        include_in_full_dps: map
            .get("include_in_full_dps")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        weapon_sets: weapon_sets_from_json(map.get("weapon_sets")),
        gems: parsed_gems,
    })
}

fn parse_line_corruption(token: &str) -> Option<GemCorruption> {
    let rest = token.strip_prefix('C')?;
    if rest.is_empty() {
        return Some(GemCorruption::Corrupted);
    }
    let delta: i32 = rest.parse().ok()?;
    Some(match delta.cmp(&0) {
        std::cmp::Ordering::Equal => GemCorruption::Corrupted,
        std::cmp::Ordering::Greater => GemCorruption::LevelUp,
        std::cmp::Ordering::Less => GemCorruption::LevelDown,
    })
}

fn parse_count_token(token: &str) -> Option<(SkillCount, Option<&str>)> {
    let (num_part, suffix) = match token.find('C') {
        Some(idx) => (&token[..idx], Some(&token[idx..])),
        None => (token, None),
    };
    let (int_part, frac_part) = num_part.split_once('.').unwrap_or((num_part, "0"));
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    if !digits(int_part) || !digits(frac_part) {
        return None;
    }
    let count = num_part.parse::<SkillCount>().ok()?;
    Some((count, suffix))
}

fn parse_level_quality_token(token: &str) -> Option<(u32, u32)> {
    let (level_str, quality_str) = token.split_once('/')?;
    if level_str.is_empty()
        || quality_str.is_empty()
        || !level_str.bytes().all(|b| b.is_ascii_digit())
        || !quality_str.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let level = level_str.parse::<u32>().ok()?.max(MIN_LEVEL);
    let quality = quality_str.parse::<u32>().ok()?;
    Some((level, quality))
}

fn parse_gem_line(line: &str) -> Option<GemPaste> {
    // Match the first `<name> <level>/<quality> [STATE] <count>[C[+1|-1]]` (non-greedy name).
    let bytes = line.as_bytes();
    let mut pos = 0;
    while let Some(rel) = line[pos..].find(' ') {
        let space_idx = pos + rel;
        let name = line[..space_idx].trim();
        let after_space = &line[space_idx + 1..];
        let token_end = after_space
            .find(|ch: char| ch.is_whitespace())
            .unwrap_or(after_space.len());
        let lq_token = &after_space[..token_end];
        if !name.is_empty()
            && let Some((level, quality)) = parse_level_quality_token(lq_token)
            && let Some(parsed) = parse_gem_tail(name, level, quality, &after_space[token_end..])
        {
            return Some(parsed);
        }
        pos = space_idx + 1;
        if pos >= bytes.len() {
            break;
        }
    }
    None
}

fn parse_gem_tail(name: &str, level: u32, quality: u32, tail: &str) -> Option<GemPaste> {
    let mut parts = tail.split_whitespace();
    let first = parts.next()?;
    let (state, count_token) = if first.bytes().all(|b| b.is_ascii_uppercase()) {
        (first, parts.next()?)
    } else {
        ("", first)
    };
    let (count, attached_corruption) = parse_count_token(count_token)?;
    let corruption = if let Some(tok) = attached_corruption {
        parse_line_corruption(tok)?
    } else if let Some(next_tok) = parts.next() {
        parse_line_corruption(next_tok).unwrap_or(GemCorruption::None)
    } else {
        GemCorruption::None
    };
    Some(GemPaste {
        name_spec: name.to_owned(),
        gem_id: None,
        skill_id: None,
        level,
        quality,
        enabled: state != DISABLED_TOKEN,
        count,
        corruption,
    })
}

fn prefixed_value(lines: &[&str], prefix: &str) -> Option<String> {
    lines.iter().find_map(|line| {
        let rest = line.strip_prefix(prefix)?.trim();
        (!rest.is_empty()).then(|| rest.to_owned())
    })
}

fn parse_text_group(text: &str) -> SkillGroupPaste {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let weapon_sets = prefixed_value(&lines, "Weapon Set:")
        .as_deref()
        .map_or(SkillWeaponSets::ALL, weapon_sets_from_label);
    let gems = lines
        .iter()
        .filter_map(|line| parse_gem_line(line))
        .collect();
    SkillGroupPaste {
        label: prefixed_value(&lines, "Label:"),
        slot: prefixed_value(&lines, "Slot:"),
        enabled: true,
        include_in_full_dps: false,
        weapon_sets,
        gems,
    }
}

/// Parses clipboard text (either `SkillGroupPaste` JSON or upstream `CopySocketGroup` text).
/// Returns `None` when the text does not name any valid gem.
#[must_use]
pub fn parse_skill_group_text(text: &str) -> Option<SkillGroupPaste> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut paste = parse_json_group(trimmed).unwrap_or_else(|| parse_text_group(trimmed));
    paste.gems.retain(|gem| !gem.name_spec.trim().is_empty());
    (!paste.gems.is_empty()).then_some(paste)
}

#[cfg(test)]
mod tests {
    use pob_build::{GemCorruption, GroupWeaponSets};
    use pob_core::build_xml::{SkillCount, SkillWeaponSets};

    use super::{format_skill_group, parse_skill_group_text};
    use crate::views::skill_views::{GemView, SkillGroupView};

    fn sample_gem(name: &str) -> GemView {
        GemView {
            name_spec: name.to_owned(),
            level: Some(20),
            quality: Some(20),
            enabled: true,
            count: SkillCount::ONE,
            is_support: false,
            skill_id: None,
            color: Some("int".to_owned()),
            vaal_skills: Vec::new(),
            corruption: None,
            is_granted: false,
            err_msg: None,
        }
    }

    fn sample_group() -> SkillGroupView {
        crate::views::skill_views::test_skill_group(
            Some("Body Armour"),
            Some("Main"),
            vec![sample_gem("Arc")],
        )
    }

    #[test]
    fn round_trips_poe1_and_poe2_clipboard_format() {
        let mut group = sample_group();
        let mut support = sample_gem("Spell Echo");
        support.enabled = false;
        support.quality = Some(0);
        support.count = SkillCount::from(2);
        support.corruption = Some(GemCorruption::LevelUp);
        group.gems.push(support);
        group.weapon_sets = Some(GroupWeaponSets {
            sets: SkillWeaponSets {
                set1: true,
                set2: false,
                set3: true,
            },
            count: 3,
            valid: [true, true, true],
            fixed: None,
        });

        let text = format_skill_group(&group);
        assert!(text.contains("Label: Main\r\n"));
        assert!(text.contains("Slot: Body Armour\r\n"));
        assert!(text.contains("Weapon Set: Sets 1, 3\r\n"));
        assert!(text.contains("Arc 20/20  1\r\n"));
        assert!(text.contains("Spell Echo 20/0 DISABLED 2 C+1\r\n"));

        let parsed = parse_skill_group_text(&text);
        assert!(parsed.is_some());
        let Some(parsed) = parsed else {
            return;
        };
        assert_eq!(parsed.label.as_deref(), Some("Main"));
        assert_eq!(parsed.slot.as_deref(), Some("Body Armour"));
        assert_eq!(
            parsed.weapon_sets,
            SkillWeaponSets {
                set1: true,
                set2: false,
                set3: true,
            }
        );
        assert_eq!(parsed.gems.len(), 2);
        assert_eq!(parsed.gems[0].name_spec, "Arc");
        assert!(parsed.gems[0].enabled);
        assert_eq!(parsed.gems[1].name_spec, "Spell Echo");
        assert!(!parsed.gems[1].enabled);
        assert_eq!(parsed.gems[1].count, SkillCount::from(2));
        assert_eq!(parsed.gems[1].corruption, GemCorruption::LevelUp);
    }

    #[test]
    fn copy_and_paste_keep_fractional_counts() {
        let mut group = sample_group();
        group.gems[0].count = SkillCount::new(1.5).unwrap_or_default();
        let text = format_skill_group(&group);
        assert!(text.contains("Arc 20/20  1.5\r\n"), "{text}");
        let counts = |text: &str| {
            parse_skill_group_text(text).map(|group| {
                group
                    .gems
                    .iter()
                    .map(|gem| gem.count.get())
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(counts(&text), Some(vec![1.5]));
        assert_eq!(counts("Spark 20/0  2.25C\r\n"), Some(vec![2.25]));
        assert_eq!(counts("Spark 20/0  0.5\r\n"), Some(vec![0.5]));
        assert_eq!(counts("Spark 20/0  0\r\n"), Some(vec![0.0]));
        assert_eq!(
            counts(r#"{"gems":[{"name_spec":"Spark","count":2.5}]}"#),
            Some(vec![2.5])
        );
        assert_eq!(
            counts(r#"{"gems":[{"name_spec":"Spark","count":0.5},{"name_spec":"Arc","count":0}]}"#),
            Some(vec![0.5, 0.0])
        );
        assert_eq!(
            counts(r#"{"gems":[{"name_spec":"Spark"},{"name_spec":"Arc","count":-1}]}"#),
            Some(vec![1.0, 1.0])
        );
    }

    #[test]
    fn keeps_hyphenated_gem_names() {
        let text = "Slot: Weapon\r\nIce-Tipped Arrows 20/0  1\r\nSelf-Destruct 1/0 DISABLED 1\r\n";
        let gems = parse_skill_group_text(text).map(|group| group.gems);
        let names: Vec<&str> = gems
            .iter()
            .flatten()
            .map(|gem| gem.name_spec.as_str())
            .collect();
        assert_eq!(names, ["Ice-Tipped Arrows", "Self-Destruct"]);
        let enabled: Vec<bool> = gems.iter().flatten().map(|gem| gem.enabled).collect();
        assert_eq!(enabled, [true, false]);
    }

    #[test]
    fn parses_json_and_rejects_non_skill_payloads() {
        let json = r#"{"label":"Boss","slot":"Helmet","enabled":false,"include_in_full_dps":true,"weapon_sets":"Set 2","gems":[{"name_spec":"Fireball","level":0,"quality":23,"count":0,"corruption":"level_down"}]}"#;
        let parsed = parse_skill_group_text(json);
        assert!(parsed.is_some());
        let Some(parsed) = parsed else {
            return;
        };
        assert!(!parsed.enabled);
        assert!(parsed.include_in_full_dps);
        assert_eq!(parsed.weapon_sets, SkillWeaponSets::only(2));
        assert_eq!(parsed.gems[0].level, 1);
        assert_eq!(parsed.gems[0].count, SkillCount::from(0));
        assert_eq!(parsed.gems[0].corruption, GemCorruption::LevelDown);

        assert!(parse_skill_group_text("https://pobb.in/abc").is_none());
        assert!(parse_skill_group_text("Rarity: Rare\nHubris Circlet").is_none());
        assert!(parse_skill_group_text("").is_none());
    }
}
