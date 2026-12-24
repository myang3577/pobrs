//! The Party tab of the build view (upstream `PartyTab.lua`).

use pob_core::build_xml::{BuildDocument, PartyBox, PartyBuffs, PartyDestination};

/// A text box of the Party tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyBoxView {
    /// Name of the box in the build file, such as `Warcry Skills`. Edits name the box with it.
    pub name: String,
    /// Label of the box.
    pub label: String,
    /// Text of the box.
    pub text: String,
    /// Lines of the short view, which the tab shows without "Show and edit the details".
    pub summary: Vec<String>,
}

/// The Party tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyView {
    /// Boxes in the order of upstream.
    pub boxes: Vec<PartyBoxView>,
    /// Destination of an import and of "Clear".
    pub destination: String,
    /// All destinations.
    pub destinations: Vec<String>,
    /// Whether an import appends to the boxes.
    pub append: bool,
    /// Whether the tab shows the text of the boxes.
    pub show_advanced_tools: bool,
    /// Whether the effects of the boxes apply.
    pub effects_enabled: bool,
}

/// The label of a box on the Party tab.
#[must_use]
pub const fn box_label(b: PartyBox) -> &'static str {
    match b {
        PartyBox::PartyMemberStats => "Party member stats",
        PartyBox::Aura => "Auras",
        PartyBox::Curse => "Curses",
        PartyBox::Warcry => "Warcries",
        PartyBox::Link => "Links",
        PartyBox::EnemyConditions => "Enemy conditions",
        PartyBox::EnemyMods => "Enemy modifiers",
    }
}

/// The Party tab of a build.
pub(crate) fn party_view(doc: &BuildDocument) -> PartyView {
    let party = &doc.party;
    let buffs = PartyBuffs::parse(party);
    let enemy_mods = party.text(PartyBox::EnemyMods);
    PartyView {
        boxes: PartyBox::ALL
            .into_iter()
            .map(|b| PartyBoxView {
                name: b.xml_name().to_owned(),
                label: box_label(b).to_owned(),
                text: party.text(b).to_owned(),
                summary: buffs.summary(b, enemy_mods),
            })
            .collect(),
        destination: party.destination.label().to_owned(),
        destinations: PartyDestination::all()
            .iter()
            .map(|d| d.label().to_owned())
            .collect(),
        append: party.append,
        show_advanced_tools: party.show_advanced_tools,
        effects_enabled: party.effects_enabled,
    }
}
