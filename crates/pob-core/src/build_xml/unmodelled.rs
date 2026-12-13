//! XML data of a build that the typed model does not read. A save writes it back.

use std::collections::{BTreeMap, HashSet};

use roxmltree::Node;
use serde::{Deserialize, Serialize};

use super::tree::weapon_set_number;
use super::{BuildDocument, BuildXmlError, ConfigInput, MinionChoiceNames, attribute_text};

/// Calculated results that are not kept as unmodelled data, as `(parent, element)` names.
///
/// They are stale after an edit, and upstream `PoB` does not read them when it loads a build. A
/// save writes them from the calculation (see [`super::CalculatedResults`] and
/// [`super::PartyExports`]).
pub const CALCULATED_RESULTS: &[(&str, &str)] = &[
    ("Build", "PlayerStat"),
    ("Build", "MinionStat"),
    ("Build", "FullDPSSkill"),
    ("Build", "Buffs"),
    ("Party", "ExportedBuffs"),
];

/// Maximum nesting of unmodelled elements. It protects the stack against a hostile file.
const MAX_DEPTH: usize = 64;

/// The attributes and child elements of one build element that the model does not read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unmodelled {
    /// Attributes in file order.
    pub attributes: Vec<(String, String)>,
    /// Child elements in file order.
    pub children: Vec<XmlElement>,
    /// Unmodelled data of the modelled child elements that have no model type of their own. The
    /// key is the element name, or [`part_key`] when the parent can have more than one.
    pub parts: BTreeMap<String, Self>,
}

/// An XML element that the model does not read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct XmlElement {
    /// Element name.
    pub name: String,
    /// Attributes in file order.
    pub attributes: Vec<(String, String)>,
    /// Text and child elements in file order. Blank text is kept only when it is the only
    /// content.
    pub content: Vec<XmlContent>,
}

/// Content of an [`XmlElement`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum XmlContent {
    /// A child element.
    Element(XmlElement),
    /// Text, without escapes.
    Text(String),
}

/// Key in [`Unmodelled::parts`] of one of several child elements named `name`.
#[must_use]
pub fn part_key(name: &str, id: impl std::fmt::Display) -> String {
    format!("{name} {id}")
}

impl Unmodelled {
    /// Returns whether there is no data.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.attributes.is_empty() && self.children.is_empty() && self.parts.is_empty()
    }

    /// Adds the data of a child element. It ignores empty data.
    pub(super) fn add_part(&mut self, key: impl Into<String>, part: Self) {
        if !part.is_empty() {
            self.parts.insert(key.into(), part);
        }
    }

    /// Keeps the parts named `name` only when `keep` accepts the rest of their key.
    fn retain_parts(&mut self, name: &str, keep: impl Fn(&str) -> bool) {
        self.parts.retain(|key, _| {
            key.split_once(' ')
                .is_none_or(|(part, id)| part != name || keep(id))
        });
    }
}

impl BuildDocument {
    /// Removes the unmodelled data of jewel sockets, node notes, weapon sets, mod ranges, stat
    /// sets, and config values that the build no longer has, so a later element with the same key
    /// does not get it.
    pub fn discard_orphaned_unmodelled(&mut self) {
        for spec in &mut self.specs {
            let weapon_sets = &spec.weapon_sets;
            spec.unmodelled.parts.retain(|name, _| {
                weapon_set_number(name).is_none_or(|number| weapon_sets.contains_key(&number))
            });
            let sockets = &spec.sockets;
            if let Some(part) = spec.unmodelled.parts.get_mut("Sockets") {
                part.retain_parts("Socket", |id| {
                    id.parse().is_ok_and(|id: u32| sockets.contains_key(&id))
                });
            }
            let notes = &spec.node_notes;
            if let Some(part) = spec.unmodelled.parts.get_mut("Notes") {
                part.retain_parts("Note", |id| {
                    id.parse().is_ok_and(|id: u32| notes.contains_key(&id))
                });
            }
        }
        for gem in self
            .skill_sets
            .iter_mut()
            .flat_map(|set| &mut set.groups)
            .flat_map(|group| &mut group.gems)
        {
            for (element, indexes) in [
                ("StatSetIndex", &gem.stat_set_indexes),
                ("StatSetCalcsIndex", &gem.calcs.stat_set_indexes),
            ] {
                gem.unmodelled
                    .retain_parts(element, |effect| indexes.contains_key(effect));
            }
            for (names, choice) in [
                (MinionChoiceNames::MAIN, &gem.minion),
                (MinionChoiceNames::CALCS, &gem.calcs.minion),
            ] {
                gem.unmodelled.retain_parts(names.stat_sets, |effect| {
                    choice.stat_sets.contains_key(effect)
                });
            }
        }
        for item in &mut self.items {
            let ranges: HashSet<String> = item
                .mod_ranges
                .iter()
                .map(|range| range.id.to_string())
                .collect();
            item.unmodelled
                .retain_parts("ModRange", |id| ranges.contains(id));
        }
        for set in &mut self.config_sets {
            for (element, values) in [("Input", &set.inputs), ("Placeholder", &set.placeholders)] {
                let names: HashSet<&str> = values.iter().map(ConfigInput::name).collect();
                set.unmodelled
                    .retain_parts(element, |name| names.contains(name));
            }
        }
    }
}

/// Reads the attributes of `node` that `skip` does not name.
pub(super) fn attributes(node: Node<'_, '_>, skip: &[&str]) -> Vec<(String, String)> {
    node.attributes()
        .filter(|attr| attr.namespace().is_none() && !skip.contains(&attr.name()))
        .map(|attr| (attr.name().to_owned(), attribute_text(node, attr)))
        .collect()
}

/// Reads `nodes`, the children of an element named `parent`, without the calculated results.
pub(super) fn elements<'a, 'i: 'a>(
    parent: &str,
    nodes: impl Iterator<Item = Node<'a, 'i>>,
) -> Result<Vec<XmlElement>, BuildXmlError> {
    nodes
        .filter(|node| node.is_element() && !is_calculated_result(parent, *node))
        .map(|node| element(node, 1))
        .collect()
}

fn is_calculated_result(parent: &str, node: Node<'_, '_>) -> bool {
    CALCULATED_RESULTS.contains(&(parent, node.tag_name().name()))
}

fn element(node: Node<'_, '_>, depth: usize) -> Result<XmlElement, BuildXmlError> {
    if depth > MAX_DEPTH {
        return Err(BuildXmlError::TooDeep);
    }
    let name = node.tag_name().name();
    let only_text = node.children().all(|child| child.is_text());
    let mut content = Vec::new();
    for child in node.children() {
        if child.is_element() {
            if !is_calculated_result(name, child) {
                content.push(XmlContent::Element(element(child, depth + 1)?));
            }
        } else if let Some(text) = child.text().filter(|_| child.is_text())
            && (only_text || !text.trim().is_empty())
        {
            content.push(XmlContent::Text(text.to_owned()));
        }
    }
    Ok(XmlElement {
        name: name.to_owned(),
        attributes: attributes(node, &[]),
        content,
    })
}
