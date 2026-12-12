//! The `<Party>` element (upstream `PartyTab:Save`).

use pob_core::build_xml::{PartyBox, PartySection};

use crate::element::Element;

/// Writes the nonempty boxes, tab settings, and any original exported buff data.
pub(super) fn party_element(party: &PartySection) -> Element {
    let boxes = PartyBox::ALL
        .into_iter()
        .filter(|&b| !party.text(b).is_empty())
        .map(|b| {
            Element::new("ImportedBuffs")
                .attr("name", b.xml_name())
                .text(party.text(b))
        });
    Element::new("Party")
        .attr("destination", party.destination.label())
        .attr("append", party.append)
        .attr("ShowAdvanceTools", party.show_advanced_tools)
        .children(boxes)
        .unmodelled(&party.unmodelled)
}
