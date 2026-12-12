//! Modifier templates of the modifier lines of the Party tab (upstream
//! `modLib.parseFormattedSourceMod`).

use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::build_xml::{FormattedMod, FormattedValue, TagValue};
use pob_core::mod_db::{KeywordFlags, ModFlags};
use serde_json::Value;

use super::{StatModTemplate, StatTag};

fn tag_value(value: &TagValue) -> Value {
    match value {
        TagValue::True => Value::Bool(true),
        TagValue::Number(n) => Value::from(*n),
        // Lua uses a text that is a number as the number in arithmetic.
        TagValue::Text(text) => text
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .map_or_else(|| Value::String(text.clone()), Value::from),
    }
}

fn stat_tag(tag: &BTreeMap<String, TagValue>) -> Option<StatTag> {
    let tag_type = tag.get("type")?.as_text()?.to_owned();
    let fields = tag
        .iter()
        .filter(|(name, _)| name.as_str() != "type")
        .map(|(name, value)| (name.clone(), tag_value(value)))
        .collect();
    Some(StatTag { tag_type, fields })
}

/// A modifier line of the Party tab of `game`.
#[derive(Debug, Clone)]
pub struct FormattedTemplate {
    /// The template. Its `flags` are 0: see `mod_flags`.
    pub template: StatModTemplate,
    /// The mod flags. Upstream reads one flag name only, so a list of names gives none.
    pub mod_flags: ModFlags,
    /// Whether a tag is `unscalable`, which `ModStore:ScaleAddMod` does not scale.
    pub unscalable: bool,
}

impl FormattedTemplate {
    /// The template of a modifier line. `FLAG` modifiers are `true`, as upstream reads any value
    /// as true.
    #[must_use]
    pub fn new(m: &FormattedMod, game: Game) -> Self {
        let value = match m.value {
            _ if m.mod_type == "FLAG" => Value::Bool(true),
            FormattedValue::True => Value::Bool(true),
            FormattedValue::Number(n) => Value::from(n),
        };
        let keyword_flags = KeywordFlags::from_upstream_name(&m.keyword_flags)
            .map_or(0, |flags| u32::try_from(flags.bits()).unwrap_or(0));
        Self {
            template: StatModTemplate {
                name: m.name.clone(),
                mod_type: m.mod_type.clone(),
                value,
                flags: 0,
                keyword_flags,
                tags: m.tags.iter().filter_map(stat_tag).collect(),
            },
            mod_flags: ModFlags::from_upstream_name(game, &m.flags).unwrap_or(ModFlags::NONE),
            unscalable: m.tags.iter().any(|tag| tag.contains_key("unscalable")),
        }
    }
}
