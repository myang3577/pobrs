//! Per-passive sprite collection (icons, quest frames, mastery active effects, anoint oils,
//! class/ascendancy overrides, and variant badges) for `PoE 2` tree art export.

use std::collections::BTreeMap;

use pob_game_files::{DatRow, DatTable};

use super::TreeSheetKind;
use super::collect::Collector;
use crate::assets::game_files::{key, keys, text};
use crate::extract::tables::col_bool;

/// Fishing nodes whose `[DNT]` names upstream keeps (`passivetree.lua:747`).
const ALLOWED_DNT_NAMES: &[&str] = &[
    "[DNT] Kite Fisher",
    "[DNT] Troller",
    "[DNT] Spearfisher",
    "[DNT] Angler",
    "[DNT] Whaler",
];

impl Collector<'_> {
    pub(super) fn collect_passives(
        &mut self,
        replacements: &BTreeMap<usize, usize>,
    ) -> Result<(), String> {
        for group in &self.tables.psg.groups {
            for passive in &group.passives {
                self.collect_psg_passive(passive.id, replacements)?;
            }
        }
        Ok(())
    }

    fn collect_psg_passive(
        &mut self,
        passive_id: u32,
        replacements: &BTreeMap<usize, usize>,
    ) -> Result<(), String> {
        let Some(row) = self.tables.passive_row(passive_id) else {
            return Ok(());
        };
        if !keep_passive(row)? {
            return Ok(());
        }
        let asc_key = key(row, "Ascendancy")?;
        if let Some(asc_idx) = asc_key
            && !self.is_enabled_ascendancy(asc_idx)?
        {
            return Ok(());
        }
        self.collect_passive_art(row, asc_key, replacements)
    }

    fn is_enabled_ascendancy(&self, asc_idx: usize) -> Result<bool, String> {
        let Some(asc_row) = self.tables.ascendancy.row(asc_idx) else {
            return Ok(false);
        };
        Ok(!text(asc_row, "Name")?.starts_with("[DNT") && !col_bool(asc_row, "isDisabled")?)
    }

    fn collect_passive_art(
        &mut self,
        row: DatRow<'_>,
        asc_key: Option<usize>,
        replacements: &BTreeMap<usize, usize>,
    ) -> Result<(), String> {
        let is_quest = self
            .tables
            .quest_reward_by_passive
            .contains_key(&row.index());

        if !col_bool(row, "IsOnlyImage")? {
            self.collect_node_icon_and_frame(row, asc_key, is_quest, replacements)?;
        }
        self.collect_mastery_effect(row)?;
        self.collect_anoint_oils(row)?;
        self.collect_passive_overrides(row)?;
        self.collect_passive_variants(row, is_quest)
    }

    fn collect_node_icon_and_frame(
        &mut self,
        row: DatRow<'_>,
        asc_key: Option<usize>,
        is_quest: bool,
        replacements: &BTreeMap<usize, usize>,
    ) -> Result<(), String> {
        self.push_passive_icon(row)?;
        if col_bool(row, "JewelSocket")?
            && let Some(asc_idx) = asc_key
        {
            self.push_ascendancy_jewel_frame(asc_idx)?;
            if let Some(&rep_idx) = replacements.get(&asc_idx) {
                self.push_ascendancy_jewel_frame(rep_idx)?;
            }
        }
        if let Some(frame_key) = self.node_frame_key(row, is_quest)? {
            self.push_frame_art(frame_key, None)?;
        }
        Ok(())
    }

    fn node_frame_key(&self, row: DatRow<'_>, is_quest: bool) -> Result<Option<usize>, String> {
        if !is_quest {
            return key(row, "FrameArt");
        }
        let art_id = if key(row, "VariantType")?.is_some() {
            "BonusMultiChoice"
        } else {
            "Bonus"
        };
        Ok(self.tables.frame_art_by_id.get(art_id).copied())
    }

    fn push_passive_icon(&mut self, row: DatRow<'_>) -> Result<(), String> {
        let icon = text(row, "Icon")?;
        if !icon.is_empty() {
            self.push_direct(TreeSheetKind::Skills, icon.clone(), icon);
            return Ok(());
        }
        let Some(&reward_idx) = self.tables.quest_reward_by_passive.get(&row.index()) else {
            return Ok(());
        };
        let Some(reward_row) = self.tables.quest_rewards.row(reward_idx) else {
            return Ok(());
        };
        let ui_name = text(reward_row, "Icon")?;
        if !ui_name.is_empty() {
            self.push_ui(TreeSheetKind::Skills, None, &ui_name)?;
        }
        Ok(())
    }

    fn push_ascendancy_jewel_frame(&mut self, asc_idx: usize) -> Result<(), String> {
        let Some(asc_row) = self.tables.ascendancy.row(asc_idx) else {
            return Ok(());
        };
        let Some(ui_row) = key(asc_row, "UIArt")?.and_then(|k| self.tables.ui_art.row(k)) else {
            return Ok(());
        };
        if let Some(jewel_frame) = key(ui_row, "JewelFrame")? {
            self.push_frame_art(jewel_frame, None)?;
        }
        Ok(())
    }

    fn collect_mastery_effect(&mut self, row: DatRow<'_>) -> Result<(), String> {
        let Some(group_row) =
            key(row, "MasteryGroup")?.and_then(|k| self.tables.mastery_groups.row(k))
        else {
            return Ok(());
        };
        let Some(art_row) =
            key(group_row, "MasteryArt")?.and_then(|k| self.tables.mastery_art.row(k))
        else {
            return Ok(());
        };
        let effect = text(art_row, "Effect")?;
        if !effect.is_empty() {
            self.push_ui(
                TreeSheetKind::MasteryActiveEffect,
                Some(effect.clone()),
                &effect,
            )?;
        }
        Ok(())
    }

    fn collect_anoint_oils(&mut self, row: DatRow<'_>) -> Result<(), String> {
        let Some(&recipe_idx) = self.tables.recipe_by_passive.get(&row.index()) else {
            return Ok(());
        };
        let Some(recipe_row) = self.tables.blight_recipes.row(recipe_idx) else {
            return Ok(());
        };
        for item_key in keys(recipe_row, "Recipe")? {
            self.push_oil_item(item_key)?;
        }
        Ok(())
    }

    fn push_oil_item(&mut self, item_key: usize) -> Result<(), String> {
        let Some(item_row) = self.tables.blight_items.row(item_key) else {
            return Ok(());
        };
        let Some(base_row) = key(item_row, "Oil")?.and_then(|k| self.tables.base_items.row(k))
        else {
            return Ok(());
        };
        let Some(vis_row) =
            key(base_row, "ItemVisualIdentityKey")?.and_then(|k| self.tables.item_visuals.row(k))
        else {
            return Ok(());
        };
        self.push_direct(
            TreeSheetKind::Oils,
            text(item_row, "NameShort")?,
            text(vis_row, "DDSFile")?,
        );
        Ok(())
    }

    fn collect_passive_overrides(&mut self, row: DatRow<'_>) -> Result<(), String> {
        if let Some(indices) = self.tables.class_overrides_by_original.get(&row.index()) {
            for &idx in indices {
                self.push_switched_icon(&self.tables.class_overrides, idx)?;
            }
        }
        if let Some(&idx) = self
            .tables
            .ascendancy_override_by_original
            .get(&row.index())
        {
            self.push_switched_icon(&self.tables.ascendancy_overrides, idx)?;
        }
        Ok(())
    }

    fn collect_passive_variants(&mut self, row: DatRow<'_>, is_quest: bool) -> Result<(), String> {
        if col_bool(row, "Attribute")? {
            return Ok(());
        }
        let Some(variant_type) = key(row, "VariantType")? else {
            return Ok(());
        };
        let Some(variant_indices) = self.tables.variants_by_type.get(&variant_type) else {
            return Ok(());
        };
        for (pos, &variant_idx) in variant_indices.iter().enumerate() {
            self.push_variant_icon(variant_idx)?;
            if is_quest {
                let number = pos + 1;
                self.push_ui(
                    TreeSheetKind::GroupBackground,
                    Some(format!("GoldenNumber{number}")),
                    &format!("Art/2DArt/UIImages/Common/GoldenNumber{number}"),
                )?;
            }
        }
        Ok(())
    }

    fn push_variant_icon(&mut self, variant_idx: usize) -> Result<(), String> {
        let Some(variant_row) = self.tables.variants.row(variant_idx) else {
            return Ok(());
        };
        let Some(target_row) =
            key(variant_row, "Variant")?.and_then(|k| self.tables.passive_skills.row(k))
        else {
            return Ok(());
        };
        self.push_passive_icon(target_row)
    }

    fn push_switched_icon(&mut self, table: &DatTable, idx: usize) -> Result<(), String> {
        let Some(override_row) = table.row(idx) else {
            return Ok(());
        };
        let Some(switched_row) =
            key(override_row, "SwitchedNode")?.and_then(|k| self.tables.passive_skills.row(k))
        else {
            return Ok(());
        };
        let icon = text(switched_row, "Icon")?;
        self.push_direct(TreeSheetKind::Skills, icon.clone(), icon);
        Ok(())
    }
}

fn keep_passive(row: DatRow<'_>) -> Result<bool, String> {
    let name = text(row, "Name")?;
    if name.is_empty() {
        return Ok(false);
    }
    Ok(!name.starts_with("[DNT") || ALLOWED_DNT_NAMES.contains(&name.as_str()))
}
