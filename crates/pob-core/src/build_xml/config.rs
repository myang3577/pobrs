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
    } else if let Some(attr) = node.attribute_node("string") {
        ConfigInput::Text {
            name,
            value: preserve_attr_newlines(node, attr),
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

/// Reads an attribute while preserving raw literal line breaks written by `PoB`'s Lua XML writer.
///
/// XML 1.0 §3.3.3 normalizes literal `\n`/`\r` inside attribute values to spaces, which collapses
/// multi-line legacy `customMods` and quest strings. When the raw slice contains no line break,
/// `roxmltree`'s decoded value is returned directly.
fn preserve_attr_newlines(node: Node<'_, '_>, attr: roxmltree::Attribute<'_, '_>) -> String {
    let raw = node
        .document()
        .input_text()
        .get(attr.range_value())
        .unwrap_or_default();
    if !raw.contains(['\n', '\r']) {
        return attr.value().to_owned();
    }
    unescape_xml_attr(raw)
}

fn unescape_xml_attr(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            out.push('\n');
        } else if ch == '&' {
            decode_entity(&mut chars, &mut out);
        } else {
            out.push(ch);
        }
    }
    out
}

fn decode_entity(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, out: &mut String) {
    let mut ent = String::new();
    let mut closed = false;
    for next in chars.by_ref() {
        if next == ';' {
            closed = true;
            break;
        }
        ent.push(next);
    }
    if !closed {
        out.push('&');
        out.push_str(&ent);
        return;
    }
    let decoded = match ent.as_str() {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        s => decode_char_ref(s),
    };
    if let Some(ch) = decoded {
        out.push(ch);
    } else {
        out.push('&');
        out.push_str(&ent);
        out.push(';');
    }
}

fn decode_char_ref(ent: &str) -> Option<char> {
    let rest = ent.strip_prefix('#')?;
    let code = if let Some(hex) = rest.strip_prefix('x').or_else(|| rest.strip_prefix('X')) {
        u32::from_str_radix(hex, 16).ok()?
    } else {
        rest.parse::<u32>().ok()?
    };
    char::from_u32(code)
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
