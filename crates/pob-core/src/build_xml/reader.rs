//! Reader of one build XML element. It records what the model reads, so that the rest is kept.

use std::collections::HashSet;
use std::str::FromStr;

use roxmltree::{Node, NodeId};

use super::unmodelled::{self, Unmodelled};
use super::{BuildXmlError, attribute_text};

/// A build XML element and the attributes and children that the model read from it.
pub(super) struct Reader<'a, 'i> {
    node: Node<'a, 'i>,
    read_attributes: Vec<&'static str>,
    read_children: HashSet<NodeId>,
}

impl<'a, 'i> Reader<'a, 'i> {
    pub(super) fn new(node: Node<'a, 'i>) -> Self {
        Self {
            node,
            read_attributes: Vec::new(),
            read_children: HashSet::new(),
        }
    }

    /// Returns the element name.
    pub(super) fn name(&self) -> &'a str {
        self.node.tag_name().name()
    }

    /// Returns the attributes and child elements that were not read.
    pub(super) fn unmodelled(self) -> Result<Unmodelled, BuildXmlError> {
        let rest = self
            .node
            .children()
            .filter(|child| !self.read_children.contains(&child.id()));
        Ok(Unmodelled {
            attributes: unmodelled::attributes(self.node, &self.read_attributes),
            children: unmodelled::elements(self.name(), rest)?,
            ..Unmodelled::default()
        })
    }

    /// Reads the first child element named `name`.
    pub(super) fn child(&mut self, name: &str) -> Option<Self> {
        let node = self.node.children().find(|n| n.has_tag_name(name))?;
        self.read_children.insert(node.id());
        Some(Self::new(node))
    }

    /// Reads all child elements named `name`.
    pub(super) fn children(&mut self, name: &str) -> Vec<Self> {
        self.children_where(|node| node.has_tag_name(name))
    }

    /// Reads all child elements that `accept` accepts.
    pub(super) fn children_where(&mut self, accept: impl Fn(Node<'a, 'i>) -> bool) -> Vec<Self> {
        let nodes: Vec<_> = self
            .node
            .children()
            .filter(|node| node.is_element() && accept(*node))
            .collect();
        self.read_children.extend(nodes.iter().map(Node::id));
        nodes.into_iter().map(Self::new).collect()
    }

    /// Returns the concatenated text of the direct text children.
    pub(super) fn own_text(&self) -> String {
        self.node
            .children()
            .filter(Node::is_text)
            .filter_map(|n| n.text())
            .collect()
    }

    /// Reads an attribute.
    pub(super) fn attribute(&mut self, name: &'static str) -> Option<&'a str> {
        self.read_attributes.push(name);
        self.node.attribute(name)
    }

    /// Reads an owned copy of an attribute.
    pub(super) fn text(&mut self, name: &'static str) -> Option<String> {
        self.attribute(name).map(str::to_owned)
    }

    /// Reads an attribute with its raw line breaks and tabs.
    pub(super) fn raw_text(&mut self, name: &'static str) -> Option<String> {
        self.read_attributes.push(name);
        let attr = self.node.attribute_node(name)?;
        Some(attribute_text(self.node, attr))
    }

    /// Reads a boolean attribute. As in upstream `PoB`, only the text `true` is true.
    pub(super) fn flag(&mut self, name: &'static str, default: bool) -> bool {
        self.attribute(name)
            .map_or(default, |value| value == "true")
    }

    /// Reads an optional attribute. Treats empty values and Lua `nil` as absent.
    pub(super) fn parse<T: FromStr>(
        &mut self,
        name: &'static str,
    ) -> Result<Option<T>, BuildXmlError> {
        let Some(value) = self.attribute(name) else {
            return Ok(None);
        };
        let trimmed = value.trim();
        if trimmed.is_empty() || trimmed == "nil" {
            return Ok(None);
        }
        trimmed
            .parse()
            .map(Some)
            .map_err(|_| self.invalid(name, value))
    }

    /// Reads an optional attribute and uses `default` when it is absent.
    pub(super) fn parse_or<T: FromStr>(
        &mut self,
        name: &'static str,
        default: T,
    ) -> Result<T, BuildXmlError> {
        Ok(self.parse(name)?.unwrap_or(default))
    }

    /// Reads a required attribute.
    pub(super) fn required<T: FromStr>(&mut self, name: &'static str) -> Result<T, BuildXmlError> {
        self.parse(name)?.ok_or_else(|| self.missing(name))
    }

    /// Reads a required finite `f64` attribute.
    pub(super) fn required_finite(&mut self, name: &'static str) -> Result<f64, BuildXmlError> {
        let value = self.attribute(name).ok_or_else(|| self.missing(name))?;
        self.finite(name, value)
    }

    /// Parses a finite `f64`. `NaN` and infinities are invalid values.
    pub(super) fn finite(&self, name: &'static str, value: &str) -> Result<f64, BuildXmlError> {
        value
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| self.invalid(name, value))
    }

    /// Reads a comma-separated list of node IDs. An absent attribute is an empty list.
    pub(super) fn id_list(&mut self, name: &'static str) -> Result<Vec<u32>, BuildXmlError> {
        let Some(value) = self.attribute(name) else {
            return Ok(Vec::new());
        };
        value
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(|part| part.parse().map_err(|_| self.invalid(name, part)))
            .collect()
    }

    /// Builds an error for an attribute value that does not parse.
    pub(super) fn invalid(&self, attribute: &'static str, value: &str) -> BuildXmlError {
        BuildXmlError::InvalidValue {
            element: self.name().to_owned(),
            attribute,
            value: value.to_owned(),
        }
    }

    /// Builds an error for a missing required attribute.
    fn missing(&self, attribute: &'static str) -> BuildXmlError {
        BuildXmlError::MissingAttribute {
            element: self.name().to_owned(),
            attribute,
        }
    }
}
