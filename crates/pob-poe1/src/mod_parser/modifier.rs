//! Constructors for the modifiers of the special lines.

use std::collections::BTreeMap;

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModTag, ModType, ModValue};

use super::tag::Tags;

pub(super) fn base(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Base, value)
}

pub(super) fn inc(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Inc, value)
}

pub(super) fn more(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::More, value)
}

pub(super) fn over(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Override, value)
}

pub(super) fn max(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Max, value)
}

pub(super) fn min(name: &str, value: f64) -> Mod {
    Mod::number(name, ModType::Min, value)
}

pub(super) fn flag(name: &str) -> Mod {
    Mod::flag(name)
}

/// A `LIST` modifier with a table value.
pub(super) fn list(name: &str, fields: &[(&str, ModValue)]) -> Mod {
    let fields = fields.iter().cloned();
    let entry = fields.map(|(key, value)| (key.to_owned(), value)).collect();
    Mod::new(name, ModType::List, ModValue::ListEntry(entry))
}

/// A `LIST` modifier with a text value.
pub(super) fn text_list(name: &str, text: &str) -> Mod {
    Mod::new(name, ModType::List, ModValue::from(text))
}

pub(super) fn skill_data(key: &str, value: ModValue) -> Mod {
    list(
        "SkillData",
        &[("key", ModValue::from(key)), ("value", value)],
    )
}

pub(super) fn jewel_data(key: &str, value: ModValue) -> Mod {
    list(
        "JewelData",
        &[("key", ModValue::from(key)), ("value", value)],
    )
}

/// A `LIST` modifier that holds another modifier. The inner modifier is stored as JSON, with its
/// value beside it so that scaling reaches it.
pub(crate) fn wrap_aura_mod(
    inner: Mod,
    name: &str,
    only_allies: bool,
    outer_tags: Vec<ModTag>,
) -> Mod {
    let mut entry = BTreeMap::from([
        (
            "mod".to_owned(),
            ModValue::Text(serde_json::to_string(&inner).unwrap_or_default()),
        ),
        ("value".to_owned(), inner.value),
    ]);
    if only_allies {
        entry.insert("only_allies".to_owned(), ModValue::Bool(true));
    }
    let mut m = Mod::new(name, ModType::List, ModValue::ListEntry(entry));
    m.tags = outer_tags;
    m
}

pub(super) fn wrapped(name: &str, inner: Mod) -> Mod {
    wrap_aura_mod(inner, name, false, Vec::new())
}

pub(super) fn enemy(inner: Mod) -> Mod {
    wrapped("EnemyModifier", inner)
}

pub(super) fn minion(inner: Mod) -> Mod {
    wrapped("MinionModifier", inner)
}

/// Applies to the skills that the tags of the outer modifier accept.
pub(super) fn skill_mod(inner: Mod) -> Mod {
    wrapped("ExtraSkillMod", inner)
}

/// Applies to the player and allies.
pub(super) fn aura(inner: Mod) -> Mod {
    wrapped("ExtraAura", inner)
}

pub(super) fn ally_aura(inner: Mod) -> Mod {
    wrap_aura_mod(inner, "ExtraAura", true, Vec::new())
}

/// Flags and tags that a table entry adds to a modifier.
pub(super) trait ModFields: Sized {
    fn flags(self, flags: ModFlags) -> Self;
    fn keywords(self, keywords: KeywordFlags) -> Self;
    fn tag(self, tags: impl Tags) -> Self;
}

impl ModFields for Mod {
    fn flags(mut self, flags: ModFlags) -> Self {
        self.flags = flags;
        self
    }

    fn keywords(mut self, keywords: KeywordFlags) -> Self {
        self.keyword_flags = keywords;
        self
    }

    fn tag(mut self, tags: impl Tags) -> Self {
        self.tags.extend(tags.into_tags());
        self
    }
}
