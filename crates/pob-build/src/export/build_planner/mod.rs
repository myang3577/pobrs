//! The file of the in-game build planner of `PoE` 2 (`.build`): one passive tree, skill set, and
//! item set of a build as JSON (`Modules/BuildExportPoE2.lua`).

mod content;
#[cfg(test)]
mod content_tests;
#[cfg(test)]
pub(crate) use self::notes::slot_note;
#[cfg(test)]
pub(crate) use content_tests::game_data as planner_test_data;
mod edits;
#[cfg(test)]
mod edits_tests;
mod json;
mod loadouts;
mod notes;
mod paths;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_poe2::calc::skill_groups_listed;
use serde_json::{Map, Value};

pub(crate) use self::content::planner_slot_name;
pub use self::edits::{PlannerNote, PlannerNoteTarget};
pub use self::loadouts::{
    BuildPlannerFile, BuildPlannerLoadout, build_planner_loadout_files, build_planner_loadouts,
};
pub use self::notes::build_planner_generated_item_text;
pub(crate) use self::notes::{gem_note, set_gem_note, set_slot_note};
pub use self::paths::{
    build_planner_default_dir, build_planner_display_path, build_planner_loadout_path,
    build_planner_path,
};
use crate::{BuildError, BuildState, GameData};

/// The texts of a build planner file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildPlannerText {
    /// Name of the build.
    pub name: String,
    /// Name of the author.
    pub author: String,
    /// Description of the build.
    pub description: String,
    /// Whether an item slot without a note gets the name and the modifiers of its item.
    pub generated_item_text: bool,
}

/// The sets of a build planner file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildPlannerSets {
    /// 1-based position of the passive tree spec.
    pub tree_spec: u32,
    /// Skill set ID.
    pub skill_set: u32,
    /// Item set ID.
    pub item_set: u32,
}

/// Returns the build planner file of `sets` of a `PoE` 2 build (`BuildExportPoE2.Export`). A set
/// that the build does not have gives no entries.
///
/// # Errors
///
/// Returns [`BuildError::InvalidInput`] for a `PoE` 1 build, and an error when the tree of the
/// spec is missing from the game data.
pub fn build_planner_file(
    doc: &BuildDocument,
    game_data: &GameData,
    text: &BuildPlannerText,
    sets: BuildPlannerSets,
) -> Result<String, BuildError> {
    if doc.game != Game::Poe2 || game_data.game != Game::Poe2 {
        return Err(BuildError::InvalidInput(
            "only Path of Exile 2 builds have a build planner file".to_owned(),
        ));
    }
    let spec = usize::try_from(sets.tree_spec)
        .ok()
        .and_then(|position| position.checked_sub(1))
        .and_then(|index| doc.specs.get(index));
    let skill_set = doc.skill_sets.iter().find(|set| set.id == sets.skill_set);
    let item_set = doc.item_sets.iter().find(|set| set.id == sets.item_set);

    let mut root = Map::new();
    let name = if text.name.is_empty() {
        "Unnamed"
    } else {
        &text.name
    };
    root.insert("name".to_owned(), Value::from(name));
    root.insert("author".to_owned(), Value::from(text.author.as_str()));
    root.insert(
        "description".to_owned(),
        Value::from(text.description.as_str()),
    );
    let mut passives = Vec::new();
    if let Some(spec) = spec {
        let tree = game_data.tree_for_version(spec.tree_version.as_deref())?;
        if let Some(ascendancy) = content::ascendancy(tree, spec) {
            root.insert("ascendancy".to_owned(), Value::from(ascendancy));
        }
        passives = content::passives(tree, spec);
    }
    root.insert("passives".to_owned(), Value::Array(passives));
    let mut skills = Vec::new();
    if let Some(set) = skill_set {
        let listed = is_active_skill_set(doc, set.id).then(|| skill_groups_listed(doc));
        skills = content::skills(&game_data.data, set, listed.as_deref());
    }
    root.insert("skills".to_owned(), Value::Array(skills));
    let slots = item_set.and_then(|set| {
        let parser = game_data.poe2_parser().ok()?;
        Some(content::inventory_slots(
            doc,
            &game_data.data,
            parser,
            set,
            text.generated_item_text,
        ))
    });
    root.insert(
        "inventory_slots".to_owned(),
        Value::Array(slots.unwrap_or_default()),
    );
    Ok(json::to_text(Value::Object(root)))
}

/// Whether `id` is the skill set that the calculation uses. An unknown active ID selects the first
/// set.
fn is_active_skill_set(doc: &BuildDocument, id: u32) -> bool {
    let active = doc
        .skill_sets
        .iter()
        .find(|set| set.id == doc.active_skill_set);
    active
        .or_else(|| doc.skill_sets.first())
        .is_some_and(|set| set.id == id)
}

impl BuildState {
    /// The build planner file of `sets` of the active build. See [`build_planner_file`].
    ///
    /// # Errors
    ///
    /// Returns an error when no build is active, the data of its game is not loaded, or
    /// [`build_planner_file`] fails.
    pub fn build_planner_file(
        &self,
        text: &BuildPlannerText,
        sets: BuildPlannerSets,
    ) -> Result<String, BuildError> {
        let (doc, game_data) = self.build_planner_inputs()?;
        build_planner_file(doc, game_data, text, sets)
    }

    /// The build planner file of each loadout of the active build. See
    /// [`build_planner_loadout_files`].
    ///
    /// # Errors
    ///
    /// Returns an error when no build is active, the data of its game is not loaded, or
    /// [`build_planner_loadout_files`] fails.
    pub fn build_planner_loadout_files(
        &self,
        text: &BuildPlannerText,
        base_path: &str,
    ) -> Result<Vec<BuildPlannerFile>, BuildError> {
        let (doc, game_data) = self.build_planner_inputs()?;
        build_planner_loadout_files(doc, game_data, text, base_path)
    }

    fn build_planner_inputs(&self) -> Result<(&BuildDocument, &GameData), BuildError> {
        let doc = self.active_build().ok_or(BuildError::NoActiveBuild)?;
        let game_data = self
            .game_data(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        Ok((doc, game_data))
    }
}
