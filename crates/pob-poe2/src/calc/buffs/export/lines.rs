//! Modifier lines of the exported buffs, as `modLib.formatSourceMod` writes them.

use pob_core::Game;
use pob_core::build_xml::{format_source_mod, format_tag, lua_tostring};
use pob_core::mod_db::{Mod, ModTag};
use pob_data_gen::constants::StatTag;
use serde_json::Value;

/// A modifier of an exported buff. `tags` is the text of the tags of the data; without it, the
/// line writes the typed tags of the modifier.
#[derive(Debug, Clone)]
pub(super) struct ExportMod {
    pub(super) m: Mod,
    pub(super) tags: Option<String>,
}

impl ExportMod {
    /// A modifier whose typed tags are those of upstream, such as a modifier of a list.
    pub(super) const fn typed(m: Mod) -> Self {
        Self { m, tags: None }
    }

    /// The line of the modifier.
    pub(super) fn line(&self) -> String {
        let Some(tags) = &self.tags else {
            return format_source_mod(&self.m, Game::Poe2, None);
        };
        // The text of the data tags takes the place of one `GlobalEffect` tag.
        let mut m = self.m.clone();
        m.tags = vec![ModTag::GlobalEffect {
            effect_type: String::new(),
            effect_name: String::new(),
        }];
        format_source_mod(&m, Game::Poe2, Some(tags))
    }
}

/// The text of the tags of the data, as `modLib.formatTags` writes them.
pub(super) fn tags_text(tags: &[StatTag]) -> String {
    if tags.is_empty() {
        return "-".to_owned();
    }
    tags.iter().map(tag_text).collect::<Vec<_>>().join(",")
}

fn tag_text(tag: &StatTag) -> String {
    let fields = tag
        .fields
        .iter()
        .map(|(name, value)| (name.clone(), json_text(value)))
        .collect();
    format_tag(&tag.tag_type, fields)
}

/// `modLib.formatTag` of a value: a list is `{a,b}`.
fn json_text(value: &Value) -> String {
    match value {
        Value::Number(n) => n.as_f64().map_or_else(|| n.to_string(), lua_tostring),
        Value::Bool(b) => b.to_string(),
        Value::String(text) => text.clone(),
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(json_text).collect();
            format!("{{{}}}", items.join(","))
        }
        Value::Object(_) | Value::Null => String::new(),
    }
}
