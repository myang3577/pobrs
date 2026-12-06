//! Whole-line specials that grant a support gem to the skills socketed in an item slot.

use std::collections::BTreeMap;

use pob_core::mod_db::{Mod, ModTag, ModType, ModValue, SocketedInTag};

use super::super::scan::Captures;
use super::super::special::num;
use super::capitalized_words;

type Build = fn(&Captures) -> Vec<Mod>;

/// Slot name as upstream writes it (`extraSupport` in `ModParser.lua`): hand slots map to
/// weapon slots and other names are title-cased.
fn slot_name(slot: &str) -> String {
    match slot {
        "main hand" | "main hand weapon" => "Weapon 1".to_owned(),
        "off hand" | "off hand weapon" => "Weapon 2".to_owned(),
        _ => capitalized_words(slot).collect::<Vec<_>>().join(" "),
    }
}

fn skills_socketed_in_slot(caps: &Captures) -> Vec<Mod> {
    let (Some(slot), Some(name)) = (caps.texts.first(), caps.texts.get(1)) else {
        return Vec::new();
    };
    let entry = BTreeMap::from([
        ("name".to_owned(), ModValue::Text(name.trim().to_owned())),
        ("level".to_owned(), ModValue::Number(num(caps))),
        ("applies_to_granted_skills".to_owned(), ModValue::Bool(true)),
    ]);
    let tag = SocketedInTag {
        slot_name: Some(slot_name(slot.trim())),
        ..SocketedInTag::default()
    };
    vec![
        Mod::new("ExtraSupport", ModType::List, ModValue::ListEntry(entry))
            .with_tag(ModTag::SocketedIn(tag)),
    ]
}

fn no_supports_skill_mod(name: &str) -> Mod {
    let entry = BTreeMap::from([
        (
            "skillName".to_owned(),
            ModValue::Text(name.trim().to_ascii_lowercase()),
        ),
        ("noSupports".to_owned(), ModValue::Bool(true)),
    ]);
    Mod::new("ExtraSkill", ModType::List, ModValue::ListEntry(entry))
}

fn first_skill(caps: &Captures) -> Option<&str> {
    caps.texts
        .first()
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Words that occur in attack modifier clauses but in no skill name, such as
/// `Attacks have 25% chance to Maim on Hit`.
const NON_SKILL_WORDS: [&str; 10] = [
    "chance", "deal", "gain", "grant", "grants", "has", "have", "inflict", "this", "with",
];

/// Upstream `triggerExtraSkill` accepts only known skill names (`ModParser.lua:2078`). The
/// parser has no skill list, so it rejects captures that cannot be a skill name.
fn is_skill_name(name: &str) -> bool {
    !name.contains(|c: char| c.is_ascii_digit() || c == '%')
        && !name
            .split_whitespace()
            .any(|word| NON_SKILL_WORDS.contains(&word))
}

/// Triggered/curse-on-hit skills that cannot be supported (`ModParser.lua:3437-3474`).
fn no_supports_extra_skill(caps: &Captures) -> Vec<Mod> {
    // `Trigger Level N <Skill> on ...` accepts supports (`ModParser.lua:3404-3429`).
    first_skill(caps)
        .filter(|name| is_skill_name(name))
        .map_or_default(|name| vec![no_supports_skill_mod(name)])
}

fn curse_on_hit_level(caps: &Captures) -> Vec<Mod> {
    first_skill(caps).map_or_default(|name| vec![no_supports_skill_mod(name)])
}

fn curse_on_hit_with_effect(caps: &Captures, sign: f64, num_idx: usize) -> Vec<Mod> {
    let Some(name) = first_skill(caps) else {
        return Vec::new();
    };
    let effect = caps.nums.get(num_idx).copied().unwrap_or(0.0) * sign;
    let skill_name = capitalized_words(name).collect::<Vec<_>>().join(" ");
    vec![
        no_supports_skill_mod(name),
        Mod::number("CurseEffect", ModType::Inc, effect)
            .with_tag(ModTag::skill_name(&[&skill_name])),
    ]
}

fn curse_on_hit_inc(caps: &Captures) -> Vec<Mod> {
    curse_on_hit_with_effect(caps, 1.0, 0)
}

fn curse_on_hit_red(caps: &Captures) -> Vec<Mod> {
    curse_on_hit_with_effect(caps, -1.0, 0)
}

fn chance_curse_on_hit_inc(caps: &Captures) -> Vec<Mod> {
    curse_on_hit_with_effect(caps, 1.0, 1)
}

pub(in crate::mod_parser) static SUPPORT_SPECIALS: &[(&str, Build)] = &[
    (
        "skills socketed in your * are supported by level # *",
        skills_socketed_in_slot,
    ),
    (
        "curse enemies with * on hit if # @ items are equipped",
        curse_on_hit_level,
    ),
    (
        "curse enemies with * on @, with #% increased effect",
        curse_on_hit_inc,
    ),
    (
        "curse enemies with * on @, with #% reduced effect",
        curse_on_hit_red,
    ),
    (
        "#% chance to curse non-cursed enemies with * on @, with #% increased effect",
        chance_curse_on_hit_inc,
    ),
    (
        "#% chance to curse enemies with * on @, with #% increased effect",
        chance_curse_on_hit_inc,
    ),
    (
        "#% chance to curse non-cursed enemies with * on @",
        curse_on_hit_level,
    ),
    ("#% chance to curse enemies with * on @", curse_on_hit_level),
    (
        "curse enemies with level # * on @, which can apply to hexproof enemies",
        curse_on_hit_level,
    ),
    ("curse enemies with level # * on @", curse_on_hit_level),
    ("curse enemies with * on @", curse_on_hit_level),
    ("cast * on @", no_supports_extra_skill),
    ("casts * on @", no_supports_extra_skill),
    ("attack with * on @", no_supports_extra_skill),
    ("attacks with * on @", no_supports_extra_skill),
    ("attack * on @", no_supports_extra_skill),
    ("attacks * on @", no_supports_extra_skill),
    ("cast * when hit", no_supports_extra_skill),
    ("casts * when hit", no_supports_extra_skill),
    ("attack with * when hit", no_supports_extra_skill),
    ("attacks with * when hit", no_supports_extra_skill),
    ("attack * when hit", no_supports_extra_skill),
    ("attacks * when hit", no_supports_extra_skill),
    (
        "cast * when your skills or minions kill",
        no_supports_extra_skill,
    ),
    (
        "casts * when your skills or minions kill",
        no_supports_extra_skill,
    ),
    (
        "attack with * when you take a critical strike",
        no_supports_extra_skill,
    ),
    (
        "attacks with * when you take a critical strike",
        no_supports_extra_skill,
    ),
    (
        "attack * when you take a critical strike",
        no_supports_extra_skill,
    ),
    (
        "attacks * when you take a critical strike",
        no_supports_extra_skill,
    ),
    ("trigger * on critical strike", no_supports_extra_skill),
    ("trigger * on @", no_supports_extra_skill),
    ("triggers * on @", no_supports_extra_skill),
    ("trigger * when hit", no_supports_extra_skill),
    ("triggers * when hit", no_supports_extra_skill),
    (
        "trigger * when your skills or minions kill",
        no_supports_extra_skill,
    ),
    (
        "triggers * when your skills or minions kill",
        no_supports_extra_skill,
    ),
    (
        "trigger * when you take a critical strike",
        no_supports_extra_skill,
    ),
    (
        "triggers * when you take a critical strike",
        no_supports_extra_skill,
    ),
];
