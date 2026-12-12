//! The modifier lines of an export, as `modLib.formatSourceMod` writes them.

use pob_core::Game;
use pob_core::build_xml::{format_source_mod, format_tag, lua_tostring};
use pob_core::mod_db::{Mod, ModValue};
use serde_json::Value;

use crate::calc::buffs::gems::GlobalEffectMeta;

/// The text of a tag field value, as `modLib.formatTag` writes it.
fn value_text(value: &Value) -> String {
    match value {
        Value::Null => "nil".to_owned(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.as_f64().map_or_else(|| n.to_string(), lua_tostring),
        Value::String(text) => text.clone(),
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(value_text).collect();
            format!("{{{}}}", items.join(","))
        }
        Value::Object(fields) => {
            let fields = fields
                .iter()
                .map(|(name, value)| (name.clone(), value_text(value)))
                .collect();
            let text = format_tag("", fields);
            let text = text.strip_prefix("type=/").unwrap_or_default();
            format!("{{{text}}}")
        }
    }
}

/// The text of the `GlobalEffect` tag of `meta`, with the `warcryPowerBonus` that upstream sets
/// on the tag of a warcry.
pub(super) fn global_effect_text(meta: &GlobalEffectMeta, power_bonus: Option<f64>) -> String {
    let mut fields: Vec<(String, String)> = meta
        .fields
        .iter()
        .map(|(name, value)| (name.clone(), value_text(value)))
        .collect();
    if fields.is_empty() {
        fields.push(("effectType".to_owned(), meta.effect_type.clone()));
        if let Some(name) = &meta.effect_name {
            fields.push(("effectName".to_owned(), name.clone()));
        }
    }
    if let Some(bonus) = power_bonus {
        fields.retain(|(name, _)| name != "warcryPowerBonus");
        fields.push(("warcryPowerBonus".to_owned(), lua_tostring(bonus)));
    }
    format_tag("GlobalEffect", fields)
}

/// The line of a modifier of a buff. `meta` is its `GlobalEffect` tag.
pub(super) fn buff_line(m: &Mod, meta: &GlobalEffectMeta, power_bonus: Option<f64>) -> String {
    let mut m = m.clone();
    if let Some(value) = meta.flag_value {
        m.value = ModValue::Number(value);
    }
    format_source_mod(&m, Game::Poe1, Some(&global_effect_text(meta, power_bonus)))
}

/// The line of a modifier without a `GlobalEffect` tag of its own.
pub(super) fn plain_line(m: &Mod) -> String {
    format_source_mod(m, Game::Poe1, None)
}
