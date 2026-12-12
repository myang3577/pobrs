//! The `<Party>` element (upstream `PartyTab:Save`).

use pob_core::build_xml::{PartyBox, PartySection};

use crate::element::Element;

/// Writes the boxes that have text, the buffs that the build exports, and the settings of the tab.
pub(super) fn party_element(party: &PartySection) -> Element {
    let boxes = PartyBox::ALL
        .into_iter()
        .filter(|&b| !party.text(b).is_empty())
        .map(|b| {
            Element::new("ImportedBuffs")
                .attr("name", b.xml_name())
                .text(party.text(b))
        });
    let exported = party.exported.iter().map(|(b, text)| {
        Element::new("ExportedBuffs")
            .attr("name", b.xml_name())
            .text(text)
    });
    Element::new("Party")
        .attr("destination", party.destination.label())
        .attr("append", party.append)
        .attr("ShowAdvanceTools", party.show_advanced_tools)
        .children(boxes)
        .children(exported)
        .unmodelled(&party.unmodelled)
}
