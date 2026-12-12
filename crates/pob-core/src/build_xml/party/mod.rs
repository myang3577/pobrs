//! The `<Party>` section: the buffs of the other members of a party (upstream `PartyTab.lua`).
//!
//! The section keeps the text of each box. [`PartyBuffs::parse`] reads the effects from the text,
//! as upstream `PartyTab:ParseBuffs` does.

mod allies;
mod buffs;
mod export;
mod export_support;
mod formatted;
mod import;
mod labels;
mod member;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use self::allies::{AllyBuff, AllyEffects};
pub use self::buffs::{BuffGroup, BuffList, PartyBuff};
pub use self::export::{
    ExportedBuff, PartyExports, exports_enemy_mod, exports_enemy_mod_name, format_source_mod,
    format_tag, lua_tostring,
};
pub use self::formatted::{FormattedMod, FormattedValue, TagValue};
pub use self::import::{PartyImportError, import_party_buffs};
pub use self::member::PartyMember;
use super::reader::Reader;
use super::{BuildXmlError, Unmodelled};

/// A text box of the Party tab, in the order of upstream `PartyTab:Save`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PartyBox {
    /// Flags and stats of the party members (`PartyMemberStats`).
    PartyMemberStats,
    /// Auras (`Aura`).
    Aura,
    /// Curses (`Curse`).
    Curse,
    /// Warcries (`Warcry Skills`).
    Warcry,
    /// Link skills (`Link Skills`).
    Link,
    /// Conditions on the enemy (`EnemyConditions`).
    EnemyConditions,
    /// Modifiers on the enemy (`EnemyMods`).
    EnemyMods,
}

impl PartyBox {
    /// All boxes in file order, which is also the order of `<ExportedBuffs>`.
    pub const ALL: [Self; 7] = [
        Self::PartyMemberStats,
        Self::Aura,
        Self::Curse,
        Self::Warcry,
        Self::Link,
        Self::EnemyConditions,
        Self::EnemyMods,
    ];

    /// The `name` attribute of `<ImportedBuffs>` and `<ExportedBuffs>`.
    #[must_use]
    pub const fn xml_name(self) -> &'static str {
        match self {
            Self::PartyMemberStats => "PartyMemberStats",
            Self::Aura => "Aura",
            Self::Curse => "Curse",
            Self::Warcry => "Warcry Skills",
            Self::Link => "Link Skills",
            Self::EnemyConditions => "EnemyConditions",
            Self::EnemyMods => "EnemyMods",
        }
    }

    /// The box of an `<ImportedBuffs>` or `<ExportedBuffs>` name.
    #[must_use]
    pub fn from_xml_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.xml_name() == name)
    }

    const fn index(self) -> usize {
        self as usize
    }
}

/// Where an import goes, and which boxes "Clear" empties (upstream `partyDestinations`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PartyDestination {
    /// All boxes.
    #[default]
    All,
    /// One box.
    Box(PartyBox),
}

impl PartyDestination {
    /// All destinations in the order of the upstream list.
    #[must_use]
    pub fn all() -> [Self; 8] {
        let mut all = [Self::All; 8];
        for (slot, b) in all[1..].iter_mut().zip(PartyBox::ALL) {
            *slot = Self::Box(b);
        }
        all
    }

    /// The upstream label, which the `destination` attribute stores.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Box(PartyBox::PartyMemberStats) => "Party Member Stats",
            Self::Box(b) => b.xml_name(),
        }
    }

    /// The destination of a label. `None` for an unknown label.
    #[must_use]
    pub fn from_label(label: &str) -> Option<Self> {
        Self::all().into_iter().find(|d| d.label() == label)
    }

    /// Whether the destination includes `b`.
    #[must_use]
    pub fn includes(self, b: PartyBox) -> bool {
        self == Self::All || self == Self::Box(b)
    }
}

/// The `<Party>` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartySection {
    /// Text of each box, in [`PartyBox`] order. An empty text is an absent box.
    pub boxes: [String; 7],
    /// Destination of an import (`destination`).
    pub destination: PartyDestination,
    /// Whether an import appends to the boxes instead of replacing them (`append`).
    pub append: bool,
    /// Whether the tab shows the text of the boxes (`ShowAdvanceTools`).
    pub show_advanced_tools: bool,
    /// Whether the effects of the boxes apply. "Disable Party Effects" clears it, and "Rebuild
    /// All" sets it. Upstream keeps this state in memory only, so a load sets it.
    pub effects_enabled: bool,
    /// The text of each box that the build exports, in [`PartyBox`] order. The calculation sets
    /// it for a save, which writes `<ExportedBuffs>`. A load drops `<ExportedBuffs>`.
    pub exported: Vec<(PartyBox, String)>,
    /// XML data of the element that the model does not read.
    #[serde(default, skip_serializing_if = "Unmodelled::is_empty")]
    pub unmodelled: Unmodelled,
}

impl Default for PartySection {
    fn default() -> Self {
        Self {
            boxes: Default::default(),
            destination: PartyDestination::All,
            append: false,
            show_advanced_tools: false,
            effects_enabled: true,
            exported: Vec::new(),
            unmodelled: Unmodelled::default(),
        }
    }
}

impl PartySection {
    /// The text of a box.
    #[must_use]
    pub fn text(&self, b: PartyBox) -> &str {
        &self.boxes[b.index()]
    }

    /// Replaces the text of a box.
    pub fn set_text(&mut self, b: PartyBox, text: String) {
        self.boxes[b.index()] = text;
    }

    /// Empties the boxes of the destination (upstream "Clear").
    pub fn clear(&mut self) {
        for b in PartyBox::ALL {
            if self.destination.includes(b) {
                self.boxes[b.index()].clear();
            }
        }
    }

    /// The effects of the boxes, or no effects when they are disabled.
    #[must_use]
    pub fn buffs(&self) -> PartyBuffs {
        if self.effects_enabled {
            PartyBuffs::parse(self)
        } else {
            PartyBuffs::default()
        }
    }

    /// Sets the text of the boxes that `exports` has, for a save.
    pub fn set_exported(&mut self, exports: &PartyExports) {
        self.exported = PartyBox::ALL
            .into_iter()
            .map(|b| (b, exports.text(b)))
            .filter(|(_, text)| !text.is_empty())
            .collect();
    }

    /// Stats shared by party members while party effects are enabled.
    #[must_use]
    pub fn member(&self) -> PartyMember {
        if self.effects_enabled {
            PartyMember::parse(self.text(PartyBox::PartyMemberStats))
        } else {
            PartyMember::default()
        }
    }
}

/// The effects of the party members (upstream `PartyTab.actor` and `PartyTab.enemyModList`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PartyBuffs {
    /// Flags and stats of the party members (`actor.modDB` and `actor.output`).
    pub member: PartyMember,
    /// Auras (`actor.Aura`).
    pub auras: BuffList,
    /// Curses (`actor.Curse`).
    pub curses: BuffList,
    /// Warcries (`actor.Warcry`).
    pub warcries: BuffList,
    /// Link skills (`actor.Link`).
    pub links: BuffList,
    /// Modifiers of the enemy, with the conditions first (`enemyModList`).
    pub enemy_mods: Vec<FormattedMod>,
}

impl PartyBuffs {
    /// Reads the effects of all boxes (upstream "Rebuild All").
    #[must_use]
    pub fn parse(section: &PartySection) -> Self {
        let text = |b| section.text(b);
        let mut enemy_mods = member::enemy_conditions(text(PartyBox::EnemyConditions));
        enemy_mods.extend(member::enemy_mods(text(PartyBox::EnemyMods)));
        Self {
            member: PartyMember::parse(text(PartyBox::PartyMemberStats)),
            auras: BuffList::parse(text(PartyBox::Aura), buffs::BuffKind::Aura),
            curses: BuffList::parse(text(PartyBox::Curse), buffs::BuffKind::Curse),
            warcries: BuffList::parse(text(PartyBox::Warcry), buffs::BuffKind::Warcry),
            links: BuffList::parse(text(PartyBox::Link), buffs::BuffKind::Link),
            enemy_mods,
        }
    }
}

/// Reads `<Party>` (upstream `PartyTab:Load`).
pub(super) fn read_party(node: &mut Reader<'_, '_>) -> PartySection {
    let mut section = PartySection::default();
    for child in node.children("ImportedBuffs") {
        let mut child = child;
        // Upstream ignores an element without a known name. The last element of a name wins.
        if let Some(b) = child.attribute("name").and_then(PartyBox::from_xml_name) {
            lua_trim(&child.own_text()).clone_into(&mut section.boxes[b.index()]);
        }
    }
    section.destination = node
        .attribute("destination")
        .and_then(PartyDestination::from_label)
        .unwrap_or_default();
    section.append = node.flag("append", false);
    section.show_advanced_tools = node.flag("ShowAdvanceTools", false);
    section
}

/// Removes the white space around a text, as the XML reader of upstream does (`%s`).
pub(super) fn lua_trim(text: &str) -> &str {
    text.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c'))
}

/// Reads the `<Party>` section of a root element.
pub(super) fn read_section(root: &mut Reader<'_, '_>) -> Result<PartySection, BuildXmlError> {
    let Some(mut node) = root.child("Party") else {
        return Ok(PartySection::default());
    };
    let mut section = read_party(&mut node);
    section.unmodelled = node.unmodelled()?;
    Ok(section)
}
