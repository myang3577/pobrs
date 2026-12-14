//! The notes of the author that a build keeps for the build planner on gems and item slots, and
//! the setting of generated item text. The model does not read them, so they are in the
//! unmodelled XML data. Node notes are `TreeSpec::node_notes`.

use pob_core::build_xml::{BuildDocument, GemSpec, SlotAssignment, Unmodelled, XmlElement};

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
pub(crate) fn gem_note(gem: &GemSpec) -> Option<&str> {
    attribute(&gem.unmodelled, "note")
}

/// The note of an item slot (`note`).
pub(super) fn slot_note(slot: &SlotAssignment) -> Option<&str> {
    attribute(&slot.unmodelled, "note")
}

/// Sets the note of a gem. `None` removes it.
pub(super) fn set_gem_note(gem: &mut GemSpec, note: Option<String>) {
    set_attribute(&mut gem.unmodelled.attributes, "note", note);
}

/// Sets the note of an item slot. `None` removes it.
pub(super) fn set_slot_note(slot: &mut SlotAssignment, note: Option<String>) {
    set_attribute(&mut slot.unmodelled.attributes, "note", note);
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
