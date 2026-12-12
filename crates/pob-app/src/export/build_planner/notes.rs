//! The notes of the author that a build keeps for the build planner: on passive nodes, gems, and
//! item slots, and the setting of generated item text. The model does not read them, so they are
//! in the unmodelled XML data.

use pob_core::build_xml::{
    BuildDocument, GemSpec, SlotAssignment, TreeSpec, Unmodelled, XmlContent, XmlElement,
};

/// The element of the build that keeps the setting of generated item text (`ImportTab.lua`).
const IMPORT: &str = "Import";
const GENERATED_ITEM_TEXT: &str = "useGeneratedItemText";

fn attribute<'a>(unmodelled: &'a Unmodelled, name: &str) -> Option<&'a str> {
    unmodelled
        .attributes
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
        .filter(|value| !value.is_empty())
}

/// Sets the attribute `name`, or removes it when `value` is `None`.
fn set_attribute(attributes: &mut Vec<(String, String)>, name: &str, value: Option<String>) {
    attributes.retain(|(key, _)| key != name);
    if let Some(value) = value {
        attributes.push((name.to_owned(), value));
    }
}

/// The note of a gem (`note`).
pub(super) fn gem_note(gem: &GemSpec) -> Option<&str> {
    attribute(&gem.unmodelled, "note")
}

/// The note of an item slot (`note`).
pub(super) fn slot_note(slot: &SlotAssignment) -> Option<&str> {
    attribute(&slot.unmodelled, "note")
}

/// The note of a passive node: the text of `<Notes><Note nodeId>`, else its `text` attribute
/// (`PassiveSpec.lua:160-170`).
pub(super) fn node_note(spec: &TreeSpec, node_id: u32) -> Option<&str> {
    let notes = spec
        .unmodelled
        .children
        .iter()
        .filter(|e| e.name == "Notes");
    let note = notes
        .flat_map(|notes| &notes.content)
        .filter_map(|content| match content {
            XmlContent::Element(element) if element.name == "Note" => Some(element),
            _ => None,
        })
        .rfind(|note| {
            note.attributes
                .iter()
                .any(|(key, value)| key == "nodeId" && value.parse() == Ok(node_id))
        })?;
    let text = match note.content.first() {
        Some(XmlContent::Text(text)) => Some(text.as_str()),
        _ => note
            .attributes
            .iter()
            .find(|(key, _)| key == "text")
            .map(|(_, value)| value.as_str()),
    };
    text.filter(|text| !text.is_empty())
}

/// Sets the note of a gem. `None` removes it.
pub(super) fn set_gem_note(gem: &mut GemSpec, note: Option<String>) {
    set_attribute(&mut gem.unmodelled.attributes, "note", note);
}

/// Sets the note of an item slot. `None` removes it.
pub(super) fn set_slot_note(slot: &mut SlotAssignment, note: Option<String>) {
    set_attribute(&mut slot.unmodelled.attributes, "note", note);
}

/// Sets the note of a passive node as the text of `<Notes><Note nodeId>`. `None` removes it
/// (`PassiveSpec.lua:368-379`).
pub(super) fn set_node_note(spec: &mut TreeSpec, node_id: u32, note: Option<String>) {
    let children = &mut spec.unmodelled.children;
    let is_node = |content: &XmlContent| {
        matches!(content, XmlContent::Element(element) if element.name == "Note"
            && element.attributes.iter().any(|(key, value)| key == "nodeId" && value.parse() == Ok(node_id)))
    };
    for notes in children.iter_mut().filter(|e| e.name == "Notes") {
        notes.content.retain(|content| !is_node(content));
    }
    children.retain(|e| e.name != "Notes" || !e.content.is_empty());
    let Some(note) = note else {
        return;
    };
    let element = XmlContent::Element(XmlElement {
        name: "Note".to_owned(),
        attributes: vec![("nodeId".to_owned(), node_id.to_string())],
        content: vec![XmlContent::Text(note)],
    });
    match children.iter_mut().find(|e| e.name == "Notes") {
        Some(notes) => notes.content.push(element),
        None => children.push(XmlElement {
            name: "Notes".to_owned(),
            attributes: Vec::new(),
            content: vec![element],
        }),
    }
}

/// Whether an item slot without a note gets generated item text. It is on unless the build
/// turns it off (`ImportTab.lua:565`).
#[must_use]
pub fn build_planner_generated_item_text(doc: &BuildDocument) -> bool {
    let import = doc.unmodelled.children.iter().find(|e| e.name == IMPORT);
    let value = import.and_then(|import| {
        (import.attributes.iter())
            .find(|(key, _)| key == GENERATED_ITEM_TEXT)
            .map(|(_, value)| value.as_str())
    });
    value != Some("false")
}

/// Sets whether an item slot without a note gets generated item text (`ImportTab.lua:583`).
pub(super) fn set_generated_item_text(doc: &mut BuildDocument, on: bool) {
    let children = &mut doc.unmodelled.children;
    let index = children.iter().position(|e| e.name == IMPORT);
    let index = index.unwrap_or_else(|| {
        children.push(XmlElement {
            name: IMPORT.to_owned(),
            attributes: Vec::new(),
            content: Vec::new(),
        });
        children.len() - 1
    });
    let value = Some(on.to_string());
    set_attribute(&mut children[index].attributes, GENERATED_ITEM_TEXT, value);
}
