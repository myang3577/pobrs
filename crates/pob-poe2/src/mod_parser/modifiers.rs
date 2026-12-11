//! Short constructors of modifiers for the parser tables.

use std::collections::BTreeMap;

use pob_core::mod_db::{Mod, ModTag, ModType, ModValue};

pub(super) fn base(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Base, value)
}

pub(super) fn inc(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Inc, value)
}

pub(super) fn more(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::More, value)
}

/// A modifier that replaces the value of `name`.
pub(super) fn set(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Override, value)
}

pub(super) fn max(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Max, value)
}

pub(super) fn flag(name: &str) -> Mod {
    Mod::flag(name)
}

pub(super) fn list(name: &str, value: ModValue) -> Mod {
    Mod::new(name, ModType::List, value)
}

pub(super) fn entry(fields: &[(&str, ModValue)]) -> ModValue {
    let fields = fields.iter().cloned();
    ModValue::ListEntry(
        fields
            .map(|(key, value)| (key.to_owned(), value))
            .collect::<BTreeMap<_, _>>(),
    )
}

/// The value of a list entry that holds a modifier: its JSON text.
pub(super) fn nested(inner: &Mod) -> ModValue {
    ModValue::Text(serde_json::to_string(inner).unwrap_or_default())
}

fn wrapped(name: &str, inner: &Mod) -> Mod {
    list(name, entry(&[("mod", nested(inner))]))
}

/// A modifier of the minions.
pub(super) fn minion(inner: Mod) -> Mod {
    wrapped("MinionModifier", &inner)
}

/// A modifier of the enemy.
pub(super) fn enemy(inner: Mod) -> Mod {
    wrapped("EnemyModifier", &inner)
}

/// A modifier of the player and the allies.
pub(super) fn aura(inner: Mod) -> Mod {
    wrapped("ExtraAura", &inner)
}

/// A modifier of the allies.
pub(super) fn allies_aura(inner: Mod) -> Mod {
    let fields = [("mod", nested(&inner)), ("onlyAllies", true.into())];
    list("ExtraAura", entry(&fields))
}

/// A modifier of the skills that the tags of the result select.
pub(super) fn skill_mod(inner: Mod) -> Mod {
    wrapped("ExtraSkillMod", &inner)
}

/// A modifier of the own auras.
pub(super) fn own_aura_mod(inner: Mod) -> Mod {
    wrapped("ExtraAuraEffect", &inner)
}

fn data_entry(name: &str, key: &str, value: ModValue) -> Mod {
    list(name, entry(&[("key", key.into()), ("value", value)]))
}

pub(super) fn skill_data(key: &str, value: ModValue) -> Mod {
    data_entry("SkillData", key, value)
}

pub(super) fn jewel_data(key: &str, value: ModValue) -> Mod {
    data_entry("JewelData", key, value)
}

/// `text` with its first letter in upper case.
pub(super) fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_default(|first| first.to_uppercase().chain(chars).collect())
}

/// The words of `text` in upper camel case and without spaces.
pub(super) fn pascal_case(text: &str) -> String {
    text.split_whitespace().map(capitalize).collect()
}

/// The modifiers of enemies that explode (`explodeFunc` upstream).
pub(super) fn explode(
    chance: f64,
    amount: &str,
    kind: &str,
    tags: Vec<ModTag>,
) -> Option<Vec<Mod>> {
    let percent = match amount {
        "tenth" => 10.0,
        "quarter" => 25.0,
        number => number.parse().ok()?,
    };
    let fields = [
        ("type", ModValue::Text(capitalize(kind))),
        ("value", chance.into()),
        ("amount", percent.into()),
        ("keyOfScaledMod", "value".into()),
    ];
    let mut explosion = list("ExplodeMod", entry(&fields));
    explosion.tags = tags;
    Some(vec![explosion, flag("CanExplode")])
}

/// The rate at which the player leeches `resource` (`parseLeechRateMod` upstream).
pub(super) fn leech_rate(resource: &str, mod_type: ModType, value: f64) -> Option<Vec<Mod>> {
    if !matches!(resource, "life" | "mana" | "energy shield") {
        return None;
    }
    let name = format!("{}LeechRate", pascal_case(resource));
    Some(vec![Mod::number(&name, mod_type, value)])
}
