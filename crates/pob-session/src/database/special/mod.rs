//! The modifiers that are not in the affix pools of a base: the enchantments, the Crucible
//! modifiers, and the Synthesis implicits.

mod crucible;
mod enchantments;
pub(super) mod synthesis;

use pob_build::GameData;
use pob_data_gen::game_data::BaseItemDef;

use super::{DetailSection, SectionBody};

/// Modifiers with the same origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModifierList {
    /// The origin, for example `Eternal Labyrinth`. `None` when the section names it.
    pub title: Option<String>,
    /// The modifiers.
    pub rows: Vec<ModifierRow>,
}

/// A modifier with its tiers, or the enchantments of a skill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModifierRow {
    /// The lines of the best tier, or the name of the skill.
    pub label: String,
    /// Whether the label is the name of a skill, and not a modifier.
    pub is_skill: bool,
    /// How much the row holds, for example `5 tiers`. Empty without tiers.
    pub detail: String,
    /// The tiers, the best first. Empty when the label says all.
    pub tiers: Vec<ModifierTier>,
}

/// The lines of a tier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModifierTier {
    /// The name, for example `Tier 5`.
    pub name: String,
    /// The lines.
    pub lines: Vec<String>,
}

impl ModifierRow {
    /// A modifier without tiers.
    const fn plain(label: String) -> Self {
        Self {
            label,
            is_skill: false,
            detail: String::new(),
            tiers: Vec::new(),
        }
    }

    /// The modifier with `tiers`, the best first.
    fn tiered(tiers: Vec<ModifierTier>) -> Self {
        let best = tiers.first().map_or(&[][..], |tier| &tier.lines);
        Self {
            label: best.join(" / "),
            is_skill: false,
            detail: counted(tiers.len(), "tier"),
            tiers,
        }
    }

    /// The text that a search finds.
    fn text(self) -> impl Iterator<Item = String> {
        let lines = self.tiers.into_iter().flat_map(|tier| tier.lines);
        std::iter::once(self.label).chain(lines)
    }
}

/// `count` with its noun.
fn counted(count: usize, noun: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{plural}")
}

/// The sections of the items of `base`, the legacy ones last.
pub(super) fn sections(game_data: &GameData, base: &BaseItemDef) -> Vec<DetailSection> {
    enchantments::section(game_data, base)
        .into_iter()
        .chain(crucible::section(game_data, base))
        .collect()
}

/// The modifiers of `base` that a search finds.
#[derive(Default)]
pub(super) struct SearchText {
    /// The modifiers that new items can get.
    pub(super) current: Vec<String>,
    /// The modifiers of old items.
    pub(super) legacy: Vec<String>,
}

/// The text of the modifiers of [`sections`].
pub(super) fn search_text(game_data: &GameData, base: &BaseItemDef) -> SearchText {
    let mut text = SearchText::default();
    for section in sections(game_data, base) {
        let SectionBody::Modifiers {
            lists, is_legacy, ..
        } = section.body
        else {
            continue;
        };
        let rows = lists.into_iter().flat_map(|list| list.rows);
        let lines = rows.flat_map(ModifierRow::text);
        if is_legacy {
            text.legacy.extend(lines);
        } else {
            text.current.extend(lines);
        }
    }
    text
}
