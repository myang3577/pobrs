//! Reader for `<Config>` sets.

use roxmltree::Node;

use super::BuildXmlError;
use super::attrs::{elements, invalid, missing, parse_or, required, text};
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
            "Input" => set.inputs.push(read_input(entry)?),
            "Placeholder" => set.placeholders.push(read_input(entry)?),
            _ => {}
        }
    }
    Ok(set)
}

/// Reads an `<Input>` or `<Placeholder>`. Upstream checks `number`, `string`, then `boolean`.
fn read_input(node: Node<'_, '_>) -> Result<ConfigInput, BuildXmlError> {
    let name: String = required(node, "name")?;
    if let Some(value) = node.attribute("number") {
        let value = value
            .trim()
            .parse()
            .map_err(|_| invalid(node, "number", value))?;
        Ok(ConfigInput::Number { name, value })
    } else if let Some(value) = node.attribute("string") {
        Ok(ConfigInput::Text {
            name,
            value: value.to_owned(),
        })
    } else if let Some(value) = node.attribute("boolean") {
        Ok(ConfigInput::Bool {
            name,
            value: value == "true",
        })
    } else {
        Err(missing(node, "number, string, or boolean"))
    }
}
