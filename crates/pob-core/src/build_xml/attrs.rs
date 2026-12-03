//! Attribute and text helpers shared by the build XML readers.

use std::str::FromStr;

use roxmltree::Node;

use super::BuildXmlError;

/// Returns the element children of `node`.
pub(super) fn elements<'a, 'i>(node: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children().filter(Node::is_element)
}

/// Returns the first child element named `name`.
pub(super) fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    elements(node).find(|n| n.has_tag_name(name))
}

/// Returns the concatenated text of the direct text children of `node`.
pub(super) fn own_text(node: Node<'_, '_>) -> String {
    node.children().filter_map(|n| n.text()).collect()
}

/// Returns an owned copy of an attribute.
pub(super) fn text(node: Node<'_, '_>, name: &str) -> Option<String> {
    node.attribute(name).map(str::to_owned)
}

/// Builds an error for a missing required attribute.
pub(super) fn missing(node: Node<'_, '_>, attribute: &'static str) -> BuildXmlError {
    BuildXmlError::MissingAttribute {
        element: node.tag_name().name().to_owned(),
        attribute,
    }
}

/// Builds an error for an attribute value that does not parse.
pub(super) fn invalid(node: Node<'_, '_>, attribute: &'static str, value: &str) -> BuildXmlError {
    BuildXmlError::InvalidValue {
        element: node.tag_name().name().to_owned(),
        attribute,
        value: value.to_owned(),
    }
}

/// Parses an optional attribute. Treats empty values and Lua `nil` as absent.
pub(super) fn parse<T: FromStr>(
    node: Node<'_, '_>,
    name: &'static str,
) -> Result<Option<T>, BuildXmlError> {
    let Some(value) = node.attribute(name) else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed == "nil" {
        return Ok(None);
    }
    trimmed
        .parse()
        .map(Some)
        .map_err(|_| invalid(node, name, value))
}

/// Parses a finite `f64`. `NaN` and infinities are invalid values.
pub(super) fn finite(
    node: Node<'_, '_>,
    name: &'static str,
    value: &str,
) -> Result<f64, BuildXmlError> {
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| invalid(node, name, value))
}

/// Parses a required finite `f64` attribute.
pub(super) fn required_finite(
    node: Node<'_, '_>,
    name: &'static str,
) -> Result<f64, BuildXmlError> {
    let value = node.attribute(name).ok_or_else(|| missing(node, name))?;
    finite(node, name, value)
}

/// Parses an optional attribute and uses `default` when it is absent.
pub(super) fn parse_or<T: FromStr>(
    node: Node<'_, '_>,
    name: &'static str,
    default: T,
) -> Result<T, BuildXmlError> {
    Ok(parse(node, name)?.unwrap_or(default))
}

/// Parses a required attribute.
pub(super) fn required<T: FromStr>(
    node: Node<'_, '_>,
    name: &'static str,
) -> Result<T, BuildXmlError> {
    parse(node, name)?.ok_or_else(|| missing(node, name))
}

/// Reads a boolean attribute. As in upstream `PoB`, only the text `true` is true.
pub(super) fn flag(node: Node<'_, '_>, name: &str, default: bool) -> bool {
    node.attribute(name)
        .map_or(default, |value| value == "true")
}

/// Parses a comma-separated list of node IDs. An absent attribute is an empty list.
pub(super) fn id_list(node: Node<'_, '_>, name: &'static str) -> Result<Vec<u32>, BuildXmlError> {
    let Some(value) = node.attribute(name) else {
        return Ok(Vec::new());
    };
    value
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().map_err(|_| invalid(node, name, part)))
        .collect()
}
