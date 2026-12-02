//! Reader for `<Config>` sets.

use roxmltree::Node;

use super::BuildXmlError;
use super::attrs::{elements, finite, own_text, parse_or, required, text};
use super::{ConfigInput, ConfigSet, CustomModifierBlock};

/// Reads a `<Config>` element.
///
/// Legacy files put `<Input>` elements directly under `<Config>`. They become config set 1.
pub(super) fn read_config(config: Node<'_, '_>) -> Result<(u32, Vec<ConfigSet>), BuildXmlError> {
    let active = parse_or(config, "activeConfigSet", 1)?;
    let mut sets = elements(config)
        .filter(|n| n.has_tag_name("ConfigSet"))
        .map(|set| read_set(set, parse_or(set, "id", 1)?))
        .collect::<Result<Vec<_>, BuildXmlError>>()?;
    let legacy = read_set(config, 1)?;
    if sets.is_empty()
        && !(legacy.inputs.is_empty()
            && legacy.placeholders.is_empty()
            && legacy.custom_modifier_blocks.is_empty())
    {
        sets.push(legacy);
    }
    Ok((active, sets))
}

fn read_set(node: Node<'_, '_>, id: u32) -> Result<ConfigSet, BuildXmlError> {
    let mut set = ConfigSet {
        id,
        title: text(node, "title"),
        inputs: Vec::new(),
        placeholders: Vec::new(),
        custom_modifier_blocks: Vec::new(),
    };
    for entry in elements(node) {
        match entry.tag_name().name() {
            "Input" => set.inputs.extend(read_input(entry, true)?),
            "Placeholder" => set.placeholders.extend(read_input(entry, false)?),
            "CustomModifierBlock" => set.custom_modifier_blocks.push(CustomModifierBlock {
                title: entry.attribute("title").unwrap_or("Default").to_owned(),
                enabled: entry.attribute("enabled").is_none_or(|v| v == "true"),
                text: own_text(entry),
            }),
            _ => {}
        }
    }
    Ok(set)
}

/// Reads an `<Input>` or `<Placeholder>`. Upstream checks `number`, `string`, then `boolean`.
///
/// An element with none of these attributes is ignored, as upstream does after it shows an error.
/// A `number` that is not a number (such as `nil`) is ignored, as upstream `tonumber` gives nil.
/// An explicit `NaN` or infinity is still an error. A `<Placeholder>` has no `boolean` attribute
/// upstream, so it ignores one.
fn read_input(
    node: Node<'_, '_>,
    allow_boolean: bool,
) -> Result<Option<ConfigInput>, BuildXmlError> {
    let known = ["number", "string", "boolean"]
        .iter()
        .filter(|name| allow_boolean || **name != "boolean")
        .any(|name| node.has_attribute(*name));
    if !known {
        return Ok(None);
    }
    let name: String = required(node, "name")?;
    let input = if let Some(value) = node.attribute("number") {
        let Some(value) = number_value(node, value)? else {
            return Ok(None);
        };
        ConfigInput::Number { name, value }
    } else if let Some(value) = node.attribute("string") {
        ConfigInput::Text {
            name,
            value: value.to_owned(),
        }
    } else {
        ConfigInput::Bool {
            name,
            value: node.attribute("boolean") == Some("true"),
        }
    };
    Ok(Some(input))
}

/// Parses a `number` attribute. Returns `None` for text that is not a number.
fn number_value(node: Node<'_, '_>, value: &str) -> Result<Option<f64>, BuildXmlError> {
    if value.trim().parse::<f64>().is_err() {
        return Ok(None);
    }
    finite(node, "number", value).map(Some)
}
