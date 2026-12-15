//! Corrupt Item (`PoE` 1) and Corrupted Item (`PoE` 2) dialog queries, previews, and edits.
//!
//! Mirrors upstream `ItemsTabClass:CorruptDisplayItem` (`PoE` 1 `ItemsTab.lua:3293-3686`,
//! `PoE` 2 `ItemsTab.lua:3078-3377`).

mod apply;
mod options;
mod roll_ranges;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::game_data::{AffixType, GameDataBundle};
use serde::{Deserialize, Serialize};

use super::{apply_item_edit, build_mod_previews, resolve_base_and_tags};
use crate::state::items::craft::affix::ItemAffixPreviews;
use crate::state::items::craft::invalid;
use crate::state::items::craft::text::CraftText;
use crate::{AppError, AppState};

pub(super) const SOURCE_CORRUPTED: &str = "Corrupted";
pub(super) const SOURCE_SCOURGE: &str = "Scourge";
pub(super) const SOURCE_GLIMPSE: &str = "Glimpse of Chaos";

/// Which tab of the Corrupt dialog is being applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CorruptMode {
    /// Apply corrupted implicits (`PoE` 1) or corruption enchantments (`PoE` 2).
    Implicits,
    /// Apply corrupted roll range multipliers (`0.78..=1.22`) to explicit modifiers.
    RollRanges,
}

/// One selectable corruption or Scourge modifier option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorruptModOption {
    /// Affix ID in `GameDataBundle::item_affixes`.
    pub id: String,
    /// Mutual-exclusion modifier group.
    pub group: String,
    /// Affix type (`corrupted`, `scourge_upside`, `scourge_downside`).
    pub affix_type: AffixType,
    /// Display label (`lines.join("/")`).
    pub label: String,
    /// Modifier text lines.
    pub lines: Vec<String>,
    /// Required item level.
    pub level: u16,
}

/// Options for one source in the Corrupt dialog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorruptSourceOptions {
    /// Upstream source name (`"Corrupted"`, `"Scourge"`, or `"Glimpse of Chaos"`).
    pub source: String,
    /// Number of implicit/enchant drop-down slots shown for this source.
    pub slot_count: usize,
    /// Primary modifiers (or `ScourgeUpside` for `"Scourge"`).
    pub mods: Vec<CorruptModOption>,
    /// Secondary modifiers (`ScourgeDownside` for `"Scourge"`, empty otherwise).
    pub downside_mods: Vec<CorruptModOption>,
    /// True when `Implicit Modifiers Cannot Be Changed` prevents changing implicits for this
    /// source.
    pub implicits_locked: bool,
}

/// One scalable active explicit modifier line for the Roll Ranges tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorruptRollRangeLine {
    /// Zero-based index among the item's parsed explicit modifier lines.
    pub explicit_index: usize,
    /// Current corrupted range multiplier in `[0.78, 1.22]`.
    pub current: f64,
    /// Formatted line for each 0.01 step from `0.78` (index 0) to `1.22` (index 44).
    pub labels: Vec<String>,
}

/// One roll range update in a [`CorruptItemRequest`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorruptRollRangeEdit {
    /// Zero-based explicit modifier index matching [`CorruptRollRangeLine::explicit_index`].
    pub explicit_index: usize,
    /// New corrupted range multiplier in `[0.78, 1.22]`.
    pub value: f64,
}

/// Request to corrupt an item from the Corrupt Item / Corrupted Item dialog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorruptItemRequest {
    /// Whether to apply implicits/enchants or corrupted roll ranges.
    pub mode: CorruptMode,
    /// Source name (`"Corrupted"`, `"Scourge"`, or `"Glimpse of Chaos"`), used in `Implicits`
    /// mode.
    #[serde(default)]
    pub source: Option<String>,
    /// Selected affix IDs in slot order (empty strings are skipped), used in `Implicits` mode.
    #[serde(default)]
    pub affix_ids: Vec<String>,
    /// Corrupted roll range edits, used in `RollRanges` mode.
    #[serde(default)]
    pub roll_ranges: Vec<CorruptRollRangeEdit>,
}

/// Complete option data for the Corrupt Item / Corrupted Item dialog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemCorruptOptions {
    /// Whether the Roll Ranges tab is shown (`UNIQUE` or `RELIC`).
    pub can_roll_ranges: bool,
    /// Initially selected source name.
    pub default_source: String,
    /// Available sources in upstream dropdown order.
    pub sources: Vec<CorruptSourceOptions>,
    /// Scalable active explicit lines for Roll Ranges (`UNIQUE` or `RELIC`).
    pub roll_ranges: Vec<CorruptRollRangeLine>,
}

fn corrupted_item(
    doc: &BuildDocument,
    data: &GameDataBundle,
    raw: &RawItem,
    request: &CorruptItemRequest,
) -> Result<RawItem, AppError> {
    let mut editor = CraftText::new(doc.game, raw, Some(data));
    if !editor.properties.can_corrupt {
        return Err(invalid("this item cannot be corrupted"));
    }
    let (base, tags) = resolve_base_and_tags(doc.game, raw, &editor, data)?;
    editor.ensure_corrupted();
    match request.mode {
        CorruptMode::Implicits => {
            let source_name = request.source.as_deref().unwrap_or(SOURCE_CORRUPTED);
            let opts = options::corrupt_options_for_item(doc, data, raw)?;
            let source_opt = opts
                .sources
                .iter()
                .find(|entry| entry.source == source_name)
                .ok_or_else(|| invalid(format!("unknown corruption source '{source_name}'")))?;
            let selected = apply::resolve_selected_corrupt_mods(
                doc.game,
                data,
                base,
                &tags,
                source_name,
                source_opt.slot_count,
                &request.affix_ids,
            )?;
            match doc.game {
                Game::Poe1 => apply::apply_poe1_corrupt_implicits(
                    &mut editor,
                    source_name,
                    &selected,
                    source_opt.implicits_locked,
                )?,
                Game::Poe2 => apply::apply_poe2_corrupt_enchants(&mut editor, &selected),
            }
        }
        CorruptMode::RollRanges => {
            if !matches!(editor.properties.rarity.as_str(), "UNIQUE" | "RELIC") {
                return Err(invalid("corrupted roll ranges require a unique item"));
            }
            roll_ranges::apply_roll_range_edits(
                doc.game,
                data,
                raw,
                &mut editor,
                &request.roll_ranges,
            )?;
        }
    }
    Ok(editor.finish(doc.game, raw, Some(data)))
}

impl AppState {
    /// Returns the corruption sources, modifier options, and scalable explicit roll ranges for
    /// `item_id`.
    ///
    /// # Errors
    ///
    /// Fails if no build or game data is loaded, or `item_id` or its base is unknown.
    pub fn item_corrupt_options(&self, item_id: u32) -> Result<ItemCorruptOptions, AppError> {
        let (doc, data, raw) = self.item_and_data(item_id)?;
        options::corrupt_options_for_item(doc, data, raw)
    }

    /// Applies the Corrupt Item (`PoE` 1) or Corrupted Item (`PoE` 2) edit to `item_id` and
    /// records one undo step.
    ///
    /// # Errors
    ///
    /// Fails if no build or game data is loaded, the item cannot be corrupted, or the request
    /// contains invalid modifiers or roll ranges.
    pub fn corrupt_item(
        &mut self,
        item_id: u32,
        request: &CorruptItemRequest,
    ) -> Result<(), AppError> {
        apply_item_edit(self, item_id, |doc, data, raw| {
            corrupted_item(doc, data, raw, request)
        })
    }

    /// Returns the item text after applying each single corruption modifier of `affix_ids` from
    /// `source`, for sorting by stat impact and hover comparison tooltips.
    ///
    /// # Errors
    ///
    /// Fails if no build or game data is loaded, or `item_id` is unknown.
    pub fn corrupt_mod_previews(
        &self,
        item_id: u32,
        source: &str,
        affix_ids: &[String],
    ) -> Result<ItemAffixPreviews, AppError> {
        build_mod_previews(self, item_id, affix_ids, |doc, data, raw, id| {
            let is_downside = data
                .affix_by_id(id)
                .is_some_and(|affix| affix.affix_type == AffixType::ScourgeDownside);
            let ids = if is_downside {
                vec![String::new(), String::new(), id.clone()]
            } else {
                vec![id.clone()]
            };
            let request = CorruptItemRequest {
                mode: CorruptMode::Implicits,
                source: Some(source.to_owned()),
                affix_ids: ids,
                roll_ranges: Vec::new(),
            };
            corrupted_item(doc, data, raw, &request)
                .ok()
                .map(|item| item.text)
        })
    }

    /// Returns the full item text resulting from applying `request`, for live preview of the
    /// Corrupt dialog's `Corrupt` / `Corrupted` button.
    ///
    /// # Errors
    ///
    /// Fails if no build or game data is loaded, or the request is invalid for `item_id`.
    pub fn corrupt_item_preview(
        &self,
        item_id: u32,
        request: &CorruptItemRequest,
    ) -> Result<String, AppError> {
        let (doc, data, raw) = self.item_and_data(item_id)?;
        Ok(corrupted_item(doc, data, raw, request)?.text)
    }
}
