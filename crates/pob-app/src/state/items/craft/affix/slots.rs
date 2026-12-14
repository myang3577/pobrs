//! The affix slots of a crafted item: the "Prefix:" and "Suffix:" drop-downs of upstream
//! `ItemsTab` with their "Roll:" sliders (`ItemsTabClass:UpdateAffixControls`).

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::{AffixType, GameDataBundle, ItemAffixDef};
use serde::{Deserialize, Serialize};

use super::apply::affix_line_prefix;
use super::identity::{crafted_slots_per_type, with_affix_identity};
use super::matching::{MatchedAffix, affix_group_key, analyze_existing_mods, line_roll};
use super::pool::{effective_item_tags, rollable_affix_candidates};
use crate::state::items::controls::rewrite::format_range_value;
use crate::state::items::craft::identity::resolve_item_base;
use crate::state::items::craft::invalid;
use crate::state::items::craft::source::{is_craft_table, item_sources};
use crate::state::items::craft::text::CraftText;
use crate::state::items::display::{edited_item_mut, edited_item_ref};
use crate::{AppError, AppState};

/// The roll of an affix whose lines keep their ranges, as upstream `main.defaultItemAffixQuality`.
const DEFAULT_ROLL: f64 = 0.5;

/// An affix slot of a crafted item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemAffixSlot {
    /// `prefix` or `suffix`.
    pub affix_type: AffixType,
    /// The affix tier in the slot. `None` for an empty slot.
    pub affix_id: Option<String>,
    /// The roll of the affix in its tier, from 0 to 1.
    pub range: f64,
}

/// A new affix for a slot of a crafted item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AffixSlotPatch {
    /// Index in `ItemCraftState::affix_slots`.
    pub slot: usize,
    /// The new affix tier. `None` empties the slot.
    pub affix_id: Option<String>,
    /// The roll of the new affix in its tier, from 0 to 1.
    pub range: f64,
}

/// The affixes of a crafted item, slot by slot: the prefixes, then the suffixes.
struct CraftedAffixes<'a> {
    slots: Vec<(AffixType, Option<MatchedAffix<'a>>)>,
    candidates: Vec<&'a ItemAffixDef>,
    /// The current text position of each modifier line that the matching read.
    starts: Vec<usize>,
}

impl CraftedAffixes<'_> {
    /// The text positions of the lines of the affix in `slot`.
    fn positions(&self, slot: &MatchedAffix<'_>) -> Vec<usize> {
        slot.lines
            .iter()
            .filter_map(|&line| self.starts.get(line).copied())
            .collect()
    }
}

impl CraftText {
    /// The affix slots of a crafted magic or rare item, as upstream fills them from `Prefix:` and
    /// `Suffix:` lines. `None` for other items.
    fn crafted_affixes<'a>(
        &self,
        game: Game,
        data: &'a GameDataBundle,
    ) -> Option<CraftedAffixes<'a>> {
        let craft = &self.properties;
        if !self.crafted || !matches!(craft.rarity.as_str(), "MAGIC" | "RARE") {
            return None;
        }
        let text = self.current_text();
        let base = resolve_item_base(game, &text, &craft.base_name, data)?;
        let sources = item_sources(game, base, craft);
        let tags = effective_item_tags(game, base, craft, &text, data);
        let candidates = rollable_affix_candidates(data, base, &sources, &tags);
        let (lines, starts): (Vec<_>, Vec<_>) = self.affix_match_entries().into_iter().unzip();
        let (prefixes, suffixes): (Vec<_>, Vec<_>) = analyze_existing_mods(&lines, &candidates)
            .affixes
            .into_iter()
            .filter(|matched| is_craft_table(game, matched.affix.source))
            .partition(|matched| matched.affix.affix_type == AffixType::Prefix);
        let per_type = crafted_slots_per_type(game, &craft.rarity, base, craft.corrupted);
        let slots = [(AffixType::Prefix, prefixes), (AffixType::Suffix, suffixes)]
            .into_iter()
            .flat_map(|(affix_type, matched)| {
                let mut matched = matched.into_iter().map(Some);
                (0..per_type).map(move |_| (affix_type, matched.next().flatten()))
            })
            .collect();
        Some(CraftedAffixes {
            slots,
            candidates,
            starts,
        })
    }

    /// The affix slots of the item for the editor. Empty for an item that is not crafted.
    pub(in crate::state::items::craft) fn affix_slots(
        &self,
        game: Game,
        data: Option<&GameDataBundle>,
    ) -> Vec<ItemAffixSlot> {
        let Some(crafted) = data.and_then(|data| self.crafted_affixes(game, data)) else {
            return Vec::new();
        };
        crafted
            .slots
            .iter()
            .map(|(affix_type, matched)| ItemAffixSlot {
                affix_type: *affix_type,
                affix_id: matched.as_ref().map(|matched| matched.affix.id.clone()),
                range: matched
                    .as_ref()
                    .and_then(|matched| self.affix_roll(matched, &crafted.positions(matched)))
                    .unwrap_or(DEFAULT_ROLL),
            })
            .collect()
    }

    /// The roll of the first ranged line of `matched`, whose lines are at `positions`.
    fn affix_roll(&self, matched: &MatchedAffix<'_>, positions: &[usize]) -> Option<f64> {
        matched
            .affix
            .lines
            .iter()
            .zip(positions)
            .find_map(|(line, &position)| line_roll(self.text_at(position), line))
    }
}

/// `raw` with the affix of `patch` in its slot (upstream affix drop-down and "Roll:" slider).
fn item_with_affix_slot(
    game: Game,
    data: &GameDataBundle,
    raw: &RawItem,
    patch: &AffixSlotPatch,
) -> Result<RawItem, AppError> {
    if !patch.range.is_finite() || !(0.0..=1.0).contains(&patch.range) {
        return Err(invalid(format!(
            "affix roll {} must be between 0 and 1",
            patch.range
        )));
    }
    let mut editor = CraftText::new(game, raw, Some(data));
    let crafted = editor
        .crafted_affixes(game, data)
        .ok_or_else(|| invalid("only a crafted magic or rare item has affix slots"))?;
    let (affix_type, current) = crafted
        .slots
        .get(patch.slot)
        .ok_or_else(|| invalid(format!("the item has no affix slot {}", patch.slot)))?;
    let affix = patch
        .affix_id
        .as_deref()
        .map(|id| slot_affix(&crafted, patch.slot, *affix_type, id))
        .transpose()?;
    let positions = current
        .as_ref()
        .map_or_else(Vec::new, |matched| crafted.positions(matched));
    let old_sources = editor.sources_at(&positions);
    if let Some(affix) = affix {
        let flag = if current.as_ref().is_some_and(|matched| matched.fractured) {
            "{fractured}"
        } else {
            ""
        };
        let prefix = affix_line_prefix(affix, flag);
        let range = format_range_value(patch.range);
        let lines = affix
            .lines
            .iter()
            .map(|line| format!("{prefix}{{range:{range}}}{line}"));
        // The new affix takes the place of the old one, so the other slots keep their order.
        editor.insert_explicit_lines(positions.iter().min().copied(), lines);
    }
    for lines in &old_sources {
        editor.remove_source(lines);
    }
    Ok(with_affix_identity(
        game,
        editor.finish(game, raw, Some(data)),
        data,
    ))
}

/// The affix `id` for `slot`: a tier of the affix tables of the item, of the slot type, whose group
/// no other slot has.
fn slot_affix<'a>(
    crafted: &CraftedAffixes<'a>,
    slot: usize,
    affix_type: AffixType,
    id: &str,
) -> Result<&'a ItemAffixDef, AppError> {
    let affix = crafted
        .candidates
        .iter()
        .copied()
        .find(|affix| affix.id == id && affix.affix_type == affix_type)
        .ok_or_else(|| invalid(format!("affix '{id}' cannot be in this slot")))?;
    let group = affix_group_key(affix);
    let taken = crafted
        .slots
        .iter()
        .enumerate()
        .filter(|&(index, _)| index != slot)
        .filter_map(|(_, (_, matched))| matched.as_ref())
        .any(|matched| affix_group_key(matched.affix) == group);
    if taken {
        return Err(invalid(format!(
            "another affix slot has an affix of group '{group}'"
        )));
    }
    Ok(affix)
}

impl AppState {
    /// Puts an affix in a slot of a crafted item, or empties the slot, in one undo step.
    ///
    /// # Errors
    ///
    /// Fails if no build or game data is loaded, `item_id` is unknown, the item is not a crafted
    /// magic or rare item, or the slot, the affix, or the roll is not valid.
    pub fn set_item_affix_slot(
        &mut self,
        item_id: u32,
        patch: &AffixSlotPatch,
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            let game = state.active_build_ref()?.game;
            let data = &state
                .bundle(game)
                .ok_or(AppError::BundleNotLoaded(game))?
                .data;
            let updated =
                item_with_affix_slot(game, data, edited_item_ref(state, item_id)?, patch)?;
            *edited_item_mut(state, item_id)? = updated;
            Ok(())
        })
    }
}
