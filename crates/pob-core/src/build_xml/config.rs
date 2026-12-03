//! Reader for `<Config>` sets.

use roxmltree::Node;

use super::BuildXmlError;
use super::attrs::{elements, finite, parse_or, required, text};
use super::{ConfigInput, ConfigSet};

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
    if sets.is_empty() && !(legacy.inputs.is_empty() && legacy.placeholders.is_empty()) {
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
    };
    for entry in elements(node) {
        match entry.tag_name().name() {
            "Input" => set.inputs.extend(read_input(entry)?),
            "Placeholder" => set.placeholders.extend(read_input(entry)?),
            _ => {}
        }
    }
    Ok(set)
}

/// Reads an `<Input>` or `<Placeholder>`. Upstream checks `number`, `string`, then `boolean`.
///
/// An element with none of these attributes is ignored, as upstream does after it shows an error.
fn read_input(node: Node<'_, '_>) -> Result<Option<ConfigInput>, BuildXmlError> {
    if !["number", "string", "boolean"]
        .iter()
        .any(|name| node.has_attribute(*name))
    {
        return Ok(None);
    }
    let name: String = required(node, "name")?;
    let input = if let Some(value) = node.attribute("number") {
        ConfigInput::Number {
            name,
            value: finite(node, "number", value)?,
        }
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
