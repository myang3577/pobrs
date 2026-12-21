//! Shared `PoE` 2 passive skill tree `.datc64` tables and indexes used by both the tree data
//! exporter and the game-file tree art exporter.

use std::collections::HashMap;

use pob_core::Game;
use pob_game_files::{DatRow, DatTable, GameFiles, SpecSchema};

use crate::extract::tables::{
    col_key, col_str, col_uint, group_by_key, index_by_key, index_by_str, read_table,
};

/// Core `PoE` 2 passive skill tree tables and lookup indexes shared between tree JSON export and
/// tree sprite-sheet export.
pub(crate) struct Poe2TreeCoreTables {
    pub(crate) passive_skill_trees: DatTable,
    pub(crate) passive_skills: DatTable,
    pub(crate) characters: DatTable,
    pub(crate) ascendancy: DatTable,
    pub(crate) quest_rewards: DatTable,
    pub(crate) frame_art: DatTable,
    pub(crate) ui_art: DatTable,
    pub(crate) variants: DatTable,
    pub(crate) class_overrides: DatTable,
    pub(crate) ascendancy_overrides: DatTable,
    pub(crate) blight_recipes: DatTable,
    pub(crate) blight_items: DatTable,
    pub(crate) mastery_groups: DatTable,
    pub(crate) mastery_art: DatTable,
    pub(crate) base_items: DatTable,

    pub(crate) passive_by_node_id: HashMap<u32, usize>,
    pub(crate) ascendancies_by_class: HashMap<usize, Vec<usize>>,
    pub(crate) quest_reward_by_passive: HashMap<usize, usize>,
    pub(crate) frame_art_by_id: HashMap<String, usize>,
    pub(crate) variants_by_type: HashMap<usize, Vec<usize>>,
    pub(crate) class_overrides_by_original: HashMap<usize, Vec<usize>>,
    pub(crate) ascendancy_override_by_original: HashMap<usize, usize>,
    pub(crate) recipe_by_passive: HashMap<usize, usize>,
}

impl Poe2TreeCoreTables {
    pub(crate) fn load(files: &GameFiles, schema: &SpecSchema) -> Result<Self, String> {
        let read = |name| read_table(files, schema, Game::Poe2, name);
        let passive_skill_trees = read("PassiveSkillTrees")?;
        let passive_skills = read("PassiveSkills")?;
        let characters = read("Characters")?;
        let ascendancy = read("Ascendancy")?;
        let quest_rewards = read("PassiveSkillQuestStaticRewards")?;
        let frame_art = read("PassiveSkillTreeNodeFrameArt")?;
        let ui_art = read("PassiveSkillTreeUIArt")?;
        let variants = read("PassiveSkillVariants")?;
        let class_overrides = read("ClassPassiveSkillOverrides")?;
        let ascendancy_overrides = read("AscendancyPassiveSkillOverrides")?;
        let blight_results = read("BlightCraftingResults")?;
        let blight_recipes = read("BlightCraftingRecipes")?;
        let blight_items = read("BlightCraftingItems")?;
        let mastery_groups = read("PassiveSkillMasteryGroups")?;
        let mastery_art = read("PassiveSkillTreeMasteryArt")?;
        let base_items = read("BaseItemTypes")?;

        let passive_by_node_id = index_passives_by_node_id(&passive_skills)?;
        let ascendancies_by_class = group_by_key(&ascendancy, "Class")?;
        let quest_reward_by_passive = index_by_key(&quest_rewards, "PassiveSkill")?;
        let frame_art_by_id = index_by_str(&frame_art, "Id")?;
        let variants_by_type = group_by_key(&variants, "Type")?;
        let class_overrides_by_original = group_by_key(&class_overrides, "OriginalNode")?;
        let ascendancy_override_by_original = index_by_key(&ascendancy_overrides, "OriginalNode")?;
        let recipe_by_passive = index_recipes_by_passive(&blight_results, &blight_recipes)?;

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
            base_items,
            passive_by_node_id,
            ascendancies_by_class,
            quest_reward_by_passive,
            frame_art_by_id,
            variants_by_type,
            class_overrides_by_original,
            ascendancy_override_by_original,
            recipe_by_passive,
        })
    }

    pub(crate) fn default_psg_path(&self) -> Result<String, String> {
        psg_path(&self.passive_skill_trees, "Default")
    }

    pub(crate) fn passive_row(&self, node_id: u32) -> Option<DatRow<'_>> {
        let &idx = self.passive_by_node_id.get(&node_id)?;
        self.passive_skills.row(idx)
    }
}

/// Resolves the `.psg` path of the `PassiveSkillTrees` row with `Id == tree_id`.
pub(crate) fn psg_path(passive_skill_trees: &DatTable, tree_id: &str) -> Result<String, String> {
    for row in passive_skill_trees.rows() {
        if col_str(row, "Id")? == tree_id {
            let graph = col_str(row, "PassiveSkillGraph")?;
            return Ok(format!("{graph}.psg"));
        }
    }
    Err(format!("PassiveSkillTrees has no '{tree_id}' row"))
}

fn index_passives_by_node_id(passive_skills: &DatTable) -> Result<HashMap<u32, usize>, String> {
    let mut map = HashMap::with_capacity(passive_skills.row_count());
    for row in passive_skills.rows() {
        map.entry(col_uint(row, "PassiveSkillNodeId")?)
            .or_insert(row.index());
    }
    Ok(map)
}

fn index_recipes_by_passive(
    blight_results: &DatTable,
    blight_recipes: &DatTable,
) -> Result<HashMap<usize, usize>, String> {
    let recipe_by_result = index_by_key(blight_recipes, "BlightCraftingResultsKey")?;
    let mut map = HashMap::new();
    for row in blight_results.rows() {
        if let Some(passive_key) = col_key(row, "PassiveSkillsKey")?
            && let Some(&recipe_idx) = recipe_by_result.get(&row.index())
        {
            map.entry(passive_key).or_insert(recipe_idx);
        }
    }
    Ok(map)
}
