//! The notes of the author that a build keeps for the build planner: on passive nodes, gems, and
//! item slots. The model does not read them, so they are in the unmodelled XML data.

use pob_core::build_xml::{GemSpec, SlotAssignment, TreeSpec, Unmodelled, XmlContent};

fn attribute<'a>(unmodelled: &'a Unmodelled, name: &str) -> Option<&'a str> {
    unmodelled
        .attributes
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
        .filter(|value| !value.is_empty())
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
