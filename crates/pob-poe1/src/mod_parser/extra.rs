//! Whole-line modifiers for evasion, overcapped resistance scaling, gem levels, and effect scaling.

use std::collections::BTreeMap;

use pob_core::mod_db::{Mod, ModTag, ModType, ModValue, PerStatTag};

use super::scan::Captures;

type Build = fn(&Captures) -> Vec<Mod>;

fn num(caps: &Captures) -> f64 {
    caps.nums.first().copied().unwrap_or_default()
}

/// Armour scales with the overcapped resistance (`PerStat` of `<Element>ResistOverCap`).
fn armour_per_overcap(stat: &str) -> Vec<Mod> {
    let tag = PerStatTag {
        stat: stat.to_owned(),
        base: 0.0,
        ..PerStatTag::default()
    };
    vec![Mod::number("Armour", ModType::Inc, 1.0).with_tag(ModTag::PerStat(tag))]
}

/// `GemProperty` list entry that raises the level of matching gems.
fn gem_level(keyword: &str, value: f64) -> Mod {
    let entry = BTreeMap::from([
        ("keyword".to_owned(), ModValue::Text(keyword.to_owned())),
        ("key".to_owned(), ModValue::Text("level".to_owned())),
        ("value".to_owned(), ModValue::Number(value)),
    ]);
    Mod::new("GemProperty", ModType::List, ModValue::ListEntry(entry))
}

/// Template and builder pairs. A template must match the whole normalized line.
pub(super) static EXTRA: &[(&str, Build)] = &[
    ("hits can't be evaded", |_| {
        vec![Mod::flag("CannotBeEvaded")]
    }),
    ("armour is increased by overcapped fire resistance", |_| {
        armour_per_overcap("FireResistOverCap")
    }),
    ("armour is increased by overcapped cold resistance", |_| {
        armour_per_overcap("ColdResistOverCap")
    }),
    (
        "armour is increased by overcapped lightning resistance",
        |_| armour_per_overcap("LightningResistOverCap"),
    ),
    ("$ to level of all skill gems", |c| {
        vec![gem_level("all", num(c))]
    }),
    ("$ to level of all @ skill gems", |c| {
        let keyword = c.texts.first().map_or("all", String::as_str);
        vec![gem_level(keyword, num(c))]
    }),
    ("$ to level of all @ skills", |c| {
        let keyword = c.texts.first().map_or("all", String::as_str);
        vec![gem_level(keyword, num(c))]
    }),
    (
        "auras from your skills have #% increased effect on you",
        |c| vec![Mod::number("AuraEffectOnSelf", ModType::Inc, num(c))],
    ),
    ("flasks applied to you have #% increased effect", |c| {
        vec![Mod::number("FlaskEffect", ModType::Inc, num(c))]
    }),
];
