//! Reader for `<Config>` sets.

use super::reader::Reader;
use super::unmodelled::{Unmodelled, part_key};
use super::{BuildDocument, BuildXmlError, ConfigInput, ConfigSet, CustomModifierBlock};

impl ConfigSet {
    /// The custom modifier text of the set, by the source of its modifiers: `Custom:<title>` for
    /// each block of [`ConfigSet::effective_custom_mods`], or `Custom` for the legacy `customMods`
    /// input (`ConfigTab:BuildModList`).
    #[must_use]
    pub fn custom_mod_sources(&self) -> Vec<(String, String)> {
        let Some(text) = self.effective_custom_mods() else {
            return Vec::new();
        };
        let blocks: Vec<(String, String)> = self
            .custom_modifier_blocks
            .iter()
            .filter(|block| block.enabled && !block.text.is_empty())
            .map(|block| (format!("Custom:{}", block.title), block.text.clone()))
            .collect();
        if !blocks.is_empty() {
            blocks
        } else if text.is_empty() {
            Vec::new()
        } else {
            vec![("Custom".to_owned(), text)]
        }
    }
}

/// Config section values: active config set ID and config sets.
pub(super) type ConfigSection = (u32, Vec<ConfigSet>);

impl BuildDocument {
    /// Returns the active config set, or else the first one.
    #[must_use]
    pub fn active_config(&self) -> Option<&ConfigSet> {
        self.config_sets
            .iter()
            .find(|set| set.id == self.active_config_set)
            .or_else(|| self.config_sets.first())
    }
}

/// Reads a `<Config>` element.
///
/// Legacy files put `<Input>` elements directly under `<Config>`. They become config set 1.
pub(super) fn read_config(config: &mut Reader<'_, '_>) -> Result<ConfigSection, BuildXmlError> {
    let active = config.parse_or("activeConfigSet", 1)?;
    let mut sets = Vec::new();
    for mut set in config.children("ConfigSet") {
        let id = set.parse_or("id", 1)?;
        let mut read = read_set(&mut set, id)?;
        let parts = std::mem::take(&mut read.unmodelled.parts);
        read.unmodelled = Unmodelled {
            parts,
            ..set.unmodelled()?
        };
        sets.push(read);
    }
    if sets.is_empty() {
        let legacy = read_set(config, 1)?;
        if !(legacy.inputs.is_empty()
            && legacy.placeholders.is_empty()
            && legacy.custom_modifier_blocks.is_empty())
        {
            sets.push(legacy);
        }
    }
    Ok((active, sets))
}

/// Reads the title and values of a set. Its `unmodelled` has only the parts of the values.
fn read_set(node: &mut Reader<'_, '_>, id: u32) -> Result<ConfigSet, BuildXmlError> {
    let mut unmodelled = Unmodelled::default();
    let title = node.text("title");
    let inputs = read_values(
        node,
        "Input",
        &["number", "string", "boolean"],
        &mut unmodelled,
    )?;
    let placeholders = read_values(node, "Placeholder", &["number", "string"], &mut unmodelled)?;
    let mut custom_modifier_blocks = Vec::new();
    for mut block in node.children("CustomModifierBlock") {
        custom_modifier_blocks.push(CustomModifierBlock {
            title: block.attribute("title").unwrap_or("Default").to_owned(),
            enabled: block.flag("enabled", true),
            text: block.own_text(),
            unmodelled: block.unmodelled()?,
        });
    }
    Ok(ConfigSet {
        id,
        title,
        inputs,
        placeholders,
        custom_modifier_blocks,
        unmodelled,
    })
}

/// Reads the elements named `element` that have one of the attributes `value_types`.
///
/// An element with none of these attributes is not a value, as in upstream.
fn read_values(
    set: &mut Reader<'_, '_>,
    element: &str,
    value_types: &[&str],
    unmodelled: &mut Unmodelled,
) -> Result<Vec<ConfigInput>, BuildXmlError> {
    let mut values = Vec::new();
    let is_value = |node: roxmltree::Node<'_, '_>| {
        node.has_tag_name(element) && value_types.iter().any(|name| node.has_attribute(*name))
    };
    for mut node in set.children_where(is_value) {
        if let Some(value) = read_value(&mut node)? {
            unmodelled.add_part(part_key(element, value.name()), node.unmodelled()?);
            values.push(value);
        }
    }
    Ok(values)
}

/// Reads an `<Input>` or `<Placeholder>`. Upstream checks `number`, `string`, then `boolean`.
///
/// A `number` that is not a number (such as `nil`) is ignored, as upstream `tonumber` gives nil.
/// An explicit `NaN` or infinity is still an error.
fn read_value(node: &mut Reader<'_, '_>) -> Result<Option<ConfigInput>, BuildXmlError> {
    let name: String = node.required("name")?;
    let number = node.attribute("number");
    let string = node.raw_text("string");
    let boolean = node.attribute("boolean");
    let value = match (number, string) {
        (Some(number), _) => {
            let Some(value) = number_value(node, number)? else {
                return Ok(None);
            };
            ConfigInput::Number { name, value }
        }
        (None, Some(value)) => ConfigInput::Text { name, value },
        (None, None) => ConfigInput::Bool {
            name,
            value: boolean == Some("true"),
        },
    };
    Ok(Some(value))
}

/// Parses a `number` attribute. Returns `None` for text that is not a number.
fn number_value(node: &Reader<'_, '_>, value: &str) -> Result<Option<f64>, BuildXmlError> {
    if value.trim().parse::<f64>().is_err() {
        return Ok(None);
    }
    node.finite("number", value).map(Some)
}

#[cfg(test)]
mod tests {
    use crate::build_xml::BuildDocument;

    #[test]
    fn preserves_literal_newlines_and_entities_in_input_strings()
    -> Result<(), Box<dyn std::error::Error>> {
        let xml = "<PathOfBuilding2><Build level=\"90\"/><Config activeConfigSet=\"1\">\
                   <ConfigSet id=\"1\">\
                   <Input name=\"customMods\" string=\"/comment line\r\n+10 &amp; &#10;+20 to Strength\"/>\
                   </ConfigSet></Config></PathOfBuilding2>";
        let doc = BuildDocument::parse(xml)?;
        assert_eq!(
            doc.config_sets[0].effective_custom_mods().as_deref(),
            Some("/comment line\n+10 & \n+20 to Strength")
        );
        Ok(())
    }
}
