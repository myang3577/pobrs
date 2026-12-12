//! The Party tab of the build view (upstream `PartyTab.lua`).

use pob_core::build_xml::{BuildDocument, PartyBox, PartyBuffs, PartyDestination};
use serde::Serialize;

/// A text box of the Party tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PartyBoxView {
    /// Name of the box in the build file, such as `Warcry Skills`. Edits name the box with it.
    pub name: String,
    /// Label of the box.
    pub label: String,
    /// Text of the box.
    pub text: String,
    /// Lines of the short view, which the tab shows without "Show Advanced Info".
    pub summary: Vec<String>,
}

/// The Party tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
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

const fn label(b: PartyBox) -> &'static str {
    match b {
        PartyBox::PartyMemberStats => "Party Member Stats",
        PartyBox::Aura => "Auras",
        PartyBox::Curse => "Curses",
        PartyBox::Warcry => "Warcry Skills",
        PartyBox::Link => "Link Skills",
        PartyBox::EnemyConditions => "Enemy Conditions",
        PartyBox::EnemyMods => "Enemy Modifiers",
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
                label: label(b).to_owned(),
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
