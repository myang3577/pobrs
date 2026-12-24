//! The choices of the Enchant Item, Corrupt Item, and Add Implicit dialogs of upstream
//! `ItemsTab`, and their sort by the change of a stat.
//!
//! Each dialog asks for the item text after each candidate modifier ([`ItemAffixPreviews`]); the
//! text of the chosen candidate shows as a card, and "Sort by" ranks the candidates by the change
//! of a stat of the texts.

pub mod corrupt;
pub mod enchant;
pub mod implicit;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::hash::BuildHasher;

use pob_build::{ItemAffixPreviews, ItemCraftState};

use super::crafting::anoint::{anoint_button_count, anoint_button_label};

/// A button of the row of item dialogs of the display item (upstream `ItemsTab.lua` controls
/// `enchantButton`, `enchantButton2`, `anointButton`, `anointButton2`, `corruptButton`, and
/// `addImplicitButton`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemDialogButton {
    /// "Change enchantment..." (slot 0) or "Change enchantment 2..." (slot 1).
    Enchant(usize),
    /// "Anoint..." (slot 0) or "Anoint 2..." (slot 1, and so on).
    Anoint(usize),
    /// "Corrupt...".
    Corrupt,
    /// "Add implicit...".
    AddImplicit,
}

impl ItemDialogButton {
    /// The label of the button.
    #[must_use]
    pub fn label(self) -> String {
        match self {
            Self::Enchant(0) => "Change enchantment...".to_owned(),
            Self::Enchant(_) => "Change enchantment 2...".to_owned(),
            Self::Anoint(slot) => anoint_button_label(slot),
            Self::Corrupt => "Corrupt...".to_owned(),
            Self::AddImplicit => "Add implicit...".to_owned(),
        }
    }

    /// Whether the dialog of the button needs the game data.
    #[must_use]
    pub const fn needs_game_data(self) -> bool {
        !matches!(self, Self::Anoint(_))
    }
}

/// The dialog buttons of an item in `state`, in upstream order. The second enchantment button
/// shows once the item has an enchantment, and a later anoint button once the item has the
/// anoints before it.
#[must_use]
pub fn dialog_buttons(state: &ItemCraftState) -> Vec<ItemDialogButton> {
    let enchanted = state.mods.iter().any(|line| line.tag == "enchant");
    let mut buttons = Vec::new();
    if state.enchant_slots > 0 {
        buttons.push(ItemDialogButton::Enchant(0));
    }
    if state.enchant_slots > 1 && enchanted {
        buttons.push(ItemDialogButton::Enchant(1));
    }
    buttons.extend(
        (0..anoint_button_count(state.anoint_slots, state.anoints.len()))
            .map(ItemDialogButton::Anoint),
    );
    if state.can_corrupt {
        buttons.push(ItemDialogButton::Corrupt);
    }
    if state.can_add_implicit {
        buttons.push(ItemDialogButton::AddImplicit);
    }
    buttons
}

/// The item text after each candidate, by the key of the candidate.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModPreviews {
    /// The slot that compares the texts.
    pub slot: Option<String>,
    texts: HashMap<String, Option<String>>,
}

impl ModPreviews {
    /// The previews of `keys`: `previews.texts` holds the text of each key, in key order.
    #[must_use]
    pub fn new(keys: &[String], previews: ItemAffixPreviews) -> Self {
        let mut texts = previews.texts.into_iter();
        Self {
            slot: previews.slot,
            texts: keys
                .iter()
                .map(|key| (key.clone(), texts.next().flatten()))
                .collect(),
        }
    }

    /// The item text after candidate `key`.
    #[must_use]
    pub fn text(&self, key: &str) -> Option<&str> {
        self.texts.get(key)?.as_deref()
    }

    /// The texts of `keys` that have one, without repeats, in key order.
    #[must_use]
    pub fn texts_of(&self, keys: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for text in keys.iter().filter_map(|key| self.text(key)) {
            if !out.iter().any(|seen| seen == text) {
                out.push(text.to_owned());
            }
        }
        out
    }

    /// The change of the sort stat after candidate `key`. A candidate without a text or a change
    /// sorts last.
    #[must_use]
    pub fn score<S: BuildHasher>(
        &self,
        key: &str,
        changes: &HashMap<String, Option<f64>, S>,
    ) -> f64 {
        self.text(key)
            .and_then(|text| changes.get(text).copied().flatten())
            .unwrap_or(f64::NEG_INFINITY)
    }
}

/// Sorts `items` by descending `score`, keeping the order of equal scores.
pub fn sort_by_score<T>(items: &mut [T], score: impl Fn(&T) -> f64) {
    items.sort_by(|left, right| score(right).total_cmp(&score(left)));
}
