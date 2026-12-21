//! Game-file tables, `Art/UIImages1.txt` lookups, and `.csd` stat descriptions for the `PoE` 2
//! passive skill tree exporter.

use std::collections::HashMap;
use std::ops::Deref;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use super::super::super::NodeOverlay;
use super::super::graph::nonempty;
use super::core_tables::Poe2TreeCoreTables;
use crate::assets::game_files::UiImages;
use crate::extract::tables::{col_int, col_key, col_key_list, col_str, index_by_key, read_table};
use crate::extract::{
    FormatterLookups, StatDescriptorTable, StatRange, describe_stats, load_item_class_names,
};

const PASSIVE_CSD_PATH: &str = "Data/StatDescriptions/passive_skill_stat_descriptions.csd";

/// Loaded game tables and lookup indexes needed to build the `PoE` 2 passive skill tree.
pub(super) struct TreeTables {
    core: Poe2TreeCoreTables,
    pub(super) skill_gems: DatTable,
    pub(super) stats: DatTable,
    pub(super) ui_images: UiImages,
    descriptors: StatDescriptorTable,
    formatters: FormatterLookups,

    /// `VariantType` key -> first `passive_skills` row index with that `VariantType`.
    pub(super) passive_by_variant_type: HashMap<usize, usize>,
    /// `PassiveSkills` key (`Variant`) -> first row index in `variants`.
    pub(super) variant_by_passive: HashMap<usize, usize>,
}

impl Deref for TreeTables {
    type Target = Poe2TreeCoreTables;

    fn deref(&self) -> &Self::Target {
        &self.core
    }
}

impl TreeTables {
    pub(super) fn load(files: &GameFiles, schema: &SpecSchema) -> Result<Self, String> {
        let core = Poe2TreeCoreTables::load(files, schema)?;
        let skill_gems = read_table(files, schema, Game::Poe2, "SkillGems")?;
        let stats = read_table(files, schema, Game::Poe2, "Stats")?;

        let ui_images = UiImages::read(files)?;
        let descriptors = StatDescriptorTable::load_files(files, Game::Poe2, &[PASSIVE_CSD_PATH])?;
        let formatters =
            FormatterLookups::with_item_classes(load_item_class_names(files, schema, Game::Poe2)?);

        let passive_by_variant_type = index_by_key(&core.passive_skills, "VariantType")?;
        let variant_by_passive = index_by_key(&core.variants, "Variant")?;

        Ok(Self {
            core,
            skill_gems,
            stats,
            ui_images,
            descriptors,
            formatters,
            passive_by_variant_type,
            variant_by_passive,
        })
    }

    /// Lowercased `Art/UIImages1.txt` texture path for `name`, matching upstream `parseUIImages`.
    pub(super) fn ui_image_path(&self, name: &str) -> Option<String> {
        self.ui_images
            .get(name)
            .map(|image| image.texture.to_lowercase())
    }

    /// Icon path of `passive_row`: its `Icon` column, else the UI image of its quest reward row
    /// (`passivetree.lua:135-141`).
    pub(super) fn passive_icon(&self, passive_row: DatRow<'_>) -> Result<Option<String>, String> {
        let direct = col_str(passive_row, "Icon")?;
        if !direct.is_empty() {
            return Ok(Some(direct));
        }
        let Some(&reward_idx) = self.quest_reward_by_passive.get(&passive_row.index()) else {
            return Ok(None);
        };
        let Some(reward_row) = self.quest_rewards.row(reward_idx) else {
            return Ok(None);
        };
        let reward_icon = col_str(reward_row, "Icon")?;
        Ok(nonempty(self.ui_image_path(&reward_icon)))
    }

    /// Resolves a `PassiveSkillTreeNodeFrameArt` row to a [`NodeOverlay`] via `Art/UIImages1.txt`.
    pub(super) fn frame_overlay(
        &self,
        frame_art_key: usize,
    ) -> Result<Option<NodeOverlay>, String> {
        let Some(art_row) = self.frame_art.row(frame_art_key) else {
            return Ok(None);
        };
        let normal = col_str(art_row, "Normal")?;
        let active = col_str(art_row, "Active")?;
        let can_allocate = col_str(art_row, "CanAllocate")?;
        let (Some(unalloc), Some(alloc), Some(path)) = (
            self.ui_image_path(&normal),
            self.ui_image_path(&active),
            self.ui_image_path(&can_allocate),
        ) else {
            return Err(format!(
                "missing UI image for frame art row {}",
                art_row.index()
            ));
        };
        Ok(Some(NodeOverlay {
            alloc,
            path,
            unalloc,
        }))
    }

    /// Formats the `Stats` + `Stat1..StatN` columns of a `PassiveSkills` row through
    /// `passive_skill_stat_descriptions.csd`.
    pub(super) fn describe_passive_stats(&self, row: DatRow<'_>) -> Result<Vec<String>, String> {
        let keys = col_key_list(row, "Stats")?;
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let mut ranges = HashMap::with_capacity(keys.len());
        for (pos, key) in keys.into_iter().enumerate() {
            let Some(stat) = self.stats.row(key) else {
                continue;
            };
            let val = f64::from(col_int(row, &format!("Stat{}", pos + 1))?);
            ranges.insert(col_str(stat, "Id")?, StatRange { min: val, max: val });
        }
        Ok(describe_stats(&self.descriptors, &ranges, &self.formatters).lines)
    }

    /// `"Grants Skill: <Name>"` lines for a `PassiveSkills` row's `GrantedSkill` column
    /// (`passivetree.lua:891-895`, `1084-1091`).
    pub(super) fn granted_skill_lines(&self, row: DatRow<'_>) -> Result<Vec<String>, String> {
        let Some(gem_key) = col_key(row, "GrantedSkill")? else {
            return Ok(Vec::new());
        };
        let Some(gem_row) = self.skill_gems.row(gem_key) else {
            return Ok(Vec::new());
        };
        let effects = col_key_list(gem_row, "GemEffects")?;
        let Some(base_key) = col_key(gem_row, "BaseItemType")? else {
            return Ok(Vec::new());
        };
        let Some(base_row) = self.base_items.row(base_key) else {
            return Ok(Vec::new());
        };
        let skill_name = col_str(base_row, "Name")?;
        Ok(vec![format!("Grants Skill: {skill_name}"); effects.len()])
    }

    /// `MasteryGroup.MasteryArt.Effect` of a `PassiveSkills` row, if set.
    pub(super) fn mastery_effect_image(&self, row: DatRow<'_>) -> Result<Option<String>, String> {
        let Some(group_key) = col_key(row, "MasteryGroup")? else {
            return Ok(None);
        };
        let Some(group_row) = self.mastery_groups.row(group_key) else {
            return Ok(None);
        };
        let Some(art_key) = col_key(group_row, "MasteryArt")? else {
            return Ok(None);
        };
        let Some(art_row) = self.mastery_art.row(art_key) else {
            return Ok(None);
        };
        Ok(nonempty(Some(col_str(art_row, "Effect")?)))
    }

    /// Anoint recipe short emotion names (`BlightCraftingItems.NameShort`) for a `PassiveSkills`
    /// row (`passivetree.lua:925-942`).
    pub(super) fn anoint_recipe(&self, row_index: usize) -> Result<Vec<String>, String> {
        let Some(&recipe_idx) = self.recipe_by_passive.get(&row_index) else {
            return Ok(Vec::new());
        };
        let Some(recipe_row) = self.blight_recipes.row(recipe_idx) else {
            return Ok(Vec::new());
        };
        let mut names = Vec::new();
        for item_key in col_key_list(recipe_row, "Recipe")? {
            if let Some(item_row) = self.blight_items.row(item_key) {
                names.push(col_str(item_row, "NameShort")?);
            }
        }
        Ok(names)
    }
}
