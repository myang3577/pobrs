//! Game-file tables, `Art/UIImages1.txt` lookups, and `.csd` stat descriptions for the `PoE` 2
//! passive skill tree exporter.

use std::collections::HashMap;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use super::super::super::NodeOverlay;
use super::super::graph::nonempty;
use crate::assets::game_files::UiImages;
use crate::extract::tables::{
    col_int, col_key, col_key_list, col_str, col_uint, index_by_key, index_by_str, read_table,
};
use crate::extract::{
    FormatterLookups, StatDescriptorTable, StatRange, describe_stats, load_item_class_names,
};

const PASSIVE_CSD_PATH: &str = "Data/StatDescriptions/passive_skill_stat_descriptions.csd";

/// Loaded game tables and lookup indexes needed to build the `PoE` 2 passive skill tree.
pub(super) struct TreeTables {
    pub(super) passive_skill_trees: DatTable,
    pub(super) passive_skills: DatTable,
    pub(super) characters: DatTable,
    pub(super) ascendancy: DatTable,
    pub(super) quest_rewards: DatTable,
    pub(super) frame_art: DatTable,
    pub(super) ui_art: DatTable,
    pub(super) variants: DatTable,
    pub(super) class_overrides: DatTable,
    pub(super) ascendancy_overrides: DatTable,
    pub(super) blight_recipes: DatTable,
    pub(super) blight_items: DatTable,
    pub(super) mastery_groups: DatTable,
    pub(super) mastery_art: DatTable,
    pub(super) skill_gems: DatTable,
    pub(super) base_items: DatTable,
    pub(super) stats: DatTable,
    pub(super) ui_images: UiImages,
    descriptors: StatDescriptorTable,
    formatters: FormatterLookups,

    /// `PassiveSkillNodeId` -> row index in `passive_skills`.
    pub(super) passive_by_node_id: HashMap<u32, usize>,
    /// `VariantType` key -> first `passive_skills` row index with that `VariantType`.
    pub(super) passive_by_variant_type: HashMap<usize, usize>,
    /// `Characters` key -> row indices in `ascendancy` (table order).
    pub(super) ascendancies_by_class: HashMap<usize, Vec<usize>>,
    /// `PassiveSkills` key -> row index in `quest_rewards`.
    pub(super) quest_reward_by_passive: HashMap<usize, usize>,
    /// `PassiveSkillTreeNodeFrameArt.Id` -> row index in `frame_art`.
    pub(super) frame_art_by_id: HashMap<String, usize>,
    /// `VariantType` key -> row indices in `variants` (table order).
    pub(super) variants_by_type: HashMap<usize, Vec<usize>>,
    /// `PassiveSkills` key (`Variant`) -> first row index in `variants`.
    pub(super) variant_by_passive: HashMap<usize, usize>,
    /// `OriginalNode` (`PassiveSkills` key) -> all row indices in `class_overrides` (table order).
    pub(super) class_overrides_by_original: HashMap<usize, Vec<usize>>,
    /// `OriginalNode` (`PassiveSkills` key) -> first row index in `ascendancy_overrides`.
    pub(super) ascendancy_override_by_original: HashMap<usize, usize>,
    /// `PassiveSkills` key -> `BlightCraftingRecipes` row index (via `BlightCraftingResults`).
    pub(super) recipe_by_passive: HashMap<usize, usize>,
}

impl TreeTables {
    pub(super) fn load(files: &GameFiles, schema: &SpecSchema) -> Result<Self, String> {
        let passive_skill_trees = read_table(files, schema, Game::Poe2, "PassiveSkillTrees")?;
        let passive_skills = read_table(files, schema, Game::Poe2, "PassiveSkills")?;
        let characters = read_table(files, schema, Game::Poe2, "Characters")?;
        let ascendancy = read_table(files, schema, Game::Poe2, "Ascendancy")?;
        let quest_rewards =
            read_table(files, schema, Game::Poe2, "PassiveSkillQuestStaticRewards")?;
        let frame_art = read_table(files, schema, Game::Poe2, "PassiveSkillTreeNodeFrameArt")?;
        let ui_art = read_table(files, schema, Game::Poe2, "PassiveSkillTreeUIArt")?;
        let variants = read_table(files, schema, Game::Poe2, "PassiveSkillVariants")?;
        let class_overrides = read_table(files, schema, Game::Poe2, "ClassPassiveSkillOverrides")?;
        let ascendancy_overrides =
            read_table(files, schema, Game::Poe2, "AscendancyPassiveSkillOverrides")?;
        let blight_results = read_table(files, schema, Game::Poe2, "BlightCraftingResults")?;
        let blight_recipes = read_table(files, schema, Game::Poe2, "BlightCraftingRecipes")?;
        let blight_items = read_table(files, schema, Game::Poe2, "BlightCraftingItems")?;
        let mastery_groups = read_table(files, schema, Game::Poe2, "PassiveSkillMasteryGroups")?;
        let mastery_art = read_table(files, schema, Game::Poe2, "PassiveSkillTreeMasteryArt")?;
        let skill_gems = read_table(files, schema, Game::Poe2, "SkillGems")?;
        let base_items = read_table(files, schema, Game::Poe2, "BaseItemTypes")?;
        let stats = read_table(files, schema, Game::Poe2, "Stats")?;

        let ui_images = UiImages::read(files)?;
        let descriptors = StatDescriptorTable::load_files(files, Game::Poe2, &[PASSIVE_CSD_PATH])?;
        let formatters =
            FormatterLookups::with_item_classes(load_item_class_names(files, schema, Game::Poe2)?);

        let mut passive_by_node_id = HashMap::with_capacity(passive_skills.row_count());
        let mut passive_by_variant_type = HashMap::new();
        for row in passive_skills.rows() {
            let node_id = col_uint(row, "PassiveSkillNodeId")?;
            passive_by_node_id.entry(node_id).or_insert(row.index());
            if let Some(vtype) = col_key(row, "VariantType")? {
                passive_by_variant_type.entry(vtype).or_insert(row.index());
            }
        }

        let ascendancies_by_class = group_by_key(&ascendancy, "Class")?;
        let quest_reward_by_passive = index_by_key(&quest_rewards, "PassiveSkill")?;
        let frame_art_by_id = index_by_str(&frame_art, "Id")?;
        let variants_by_type = group_by_key(&variants, "Type")?;
        let variant_by_passive = index_by_key(&variants, "Variant")?;
        let class_overrides_by_original = group_by_key(&class_overrides, "OriginalNode")?;
        let ascendancy_override_by_original = index_by_key(&ascendancy_overrides, "OriginalNode")?;

        let recipe_by_result = index_by_key(&blight_recipes, "BlightCraftingResultsKey")?;
        let mut recipe_by_passive = HashMap::new();
        for row in blight_results.rows() {
            if let Some(passive_key) = col_key(row, "PassiveSkillsKey")?
                && let Some(&recipe_idx) = recipe_by_result.get(&row.index())
            {
                recipe_by_passive.entry(passive_key).or_insert(recipe_idx);
            }
        }

        Ok(Self {
            passive_skill_trees,
            passive_skills,
            characters,
            ascendancy,
            quest_rewards,
            frame_art,
            ui_art,
            variants,
            class_overrides,
            ascendancy_overrides,
            blight_recipes,
            blight_items,
            mastery_groups,
            mastery_art,
            skill_gems,
            base_items,
            stats,
            ui_images,
            descriptors,
            formatters,
            passive_by_node_id,
            passive_by_variant_type,
            ascendancies_by_class,
            quest_reward_by_passive,
            frame_art_by_id,
            variants_by_type,
            variant_by_passive,
            class_overrides_by_original,
            ascendancy_override_by_original,
            recipe_by_passive,
        })
    }

    pub(super) fn default_psg_path(&self) -> Result<String, String> {
        for row in self.passive_skill_trees.rows() {
            if col_str(row, "Id")? == "Default" {
                let graph = col_str(row, "PassiveSkillGraph")?;
                return Ok(format!("{graph}.psg"));
            }
        }
        Err("PassiveSkillTrees has no 'Default' row".to_owned())
    }

    pub(super) fn passive_row(&self, node_id: u32) -> Option<DatRow<'_>> {
        let &idx = self.passive_by_node_id.get(&node_id)?;
        self.passive_skills.row(idx)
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

fn group_by_key(table: &DatTable, column: &str) -> Result<HashMap<usize, Vec<usize>>, String> {
    let mut map: HashMap<usize, Vec<usize>> = HashMap::new();
    for row in table.rows() {
        if let Some(key) = col_key(row, column)? {
            map.entry(key).or_default().push(row.index());
        }
    }
    Ok(map)
}
