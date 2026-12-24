//! Creation of a clean build.

use pob_core::Game;
use pob_core::build_xml::{
    BuildDocument, BuildMeta, ConfigSet, GemOptions, ItemSet, SkillSet, TreeSpec, Unmodeled,
};
use pob_data_gen::default_tree_version;

use super::BuildState;
use crate::import::live_target_version;
use crate::{BuildError, BuildSummary, GameData};

/// Starting class and its tree class ID when the game data is not loaded.
const fn default_class(game: Game) -> (&'static str, u32) {
    match game {
        Game::Poe1 => ("Marauder", 1),
        Game::Poe2 => ("Warrior", 6),
    }
}

pub(in crate::build_state) fn blank_build(
    game: Game,
    game_data: Option<&GameData>,
) -> BuildDocument {
    let (class_name, fallback_id) = default_class(game);
    let tree_version = game_data.map_or_else(
        || default_tree_version(game).to_owned(),
        |game_data| game_data.tree.tree_version.clone(),
    );
    let class = game_data.and_then(|game_data| {
        game_data
            .tree
            .classes
            .iter()
            .find(|class| class.name == class_name)
    });
    let class_id = class.map_or(fallback_id, |class| class.id);
    let spec = TreeSpec {
        // The class start roots the tree. Without it no path or connected node exists.
        nodes: class
            .and_then(|class| class.start_node)
            .into_iter()
            .collect(),
        tree_version: Some(tree_version),
        class_id: Some(class_id),
        ascend_class_id: Some(0),
        class_internal_id: (game == Game::Poe2).then_some(class_id),
        ..TreeSpec::default()
    };
    BuildDocument {
        game,
        meta: BuildMeta {
            level: 1,
            target_version: Some(live_target_version(game).to_owned()),
            class_name: Some(class_name.to_owned()),
            ascend_class_name: None,
            main_socket_group: 1,
            bandit: None,
            pantheon_major_god: None,
            pantheon_minor_god: None,
            character_level_auto_mode: true,
            view_mode: None,
            specters: Vec::new(),
            beast_companions: Vec::new(),
            results: pob_core::build_xml::CalculatedResults::default(),
            timeless: pob_core::build_xml::TimelessFinderState::default(),
            unmodeled: Unmodeled::default(),
        },
        active_spec: 1,
        specs: vec![spec],
        active_skill_set: 1,
        skill_sets: vec![SkillSet {
            id: 1,
            title: None,
            groups: Vec::new(),
            unmodeled: Unmodeled::default(),
        }],
        gem_options: GemOptions::default(),
        active_item_set: 1,
        items: Vec::new(),
        item_sets: vec![ItemSet {
            id: 1,
            title: None,
            weapon_set: 1,
            slots: Vec::new(),
            character_runes: Vec::new(),
            unmodeled: Unmodeled::default(),
        }],
        active_config_set: 1,
        config_sets: vec![ConfigSet {
            id: 1,
            title: None,
            inputs: Vec::new(),
            placeholders: Vec::new(),
            custom_modifier_blocks: Vec::new(),
            unmodeled: Unmodeled::default(),
        }],
        notes: None,
        party: pob_core::build_xml::PartySection::default(),
        calcs: pob_core::build_xml::CalcsTabState::default(),
        tree_view: pob_core::build_xml::TreeViewState::default(),
        unmodeled: Unmodeled::default(),
    }
}

impl BuildState {
    /// Replaces the open build of `game` with a clean level 1 build and switches to `game`.
    ///
    /// `PoE` 1 starts as a Marauder, `PoE` 2 as a Warrior. The build has only the
    /// class start node allocated, when game data is loaded, and no skills, items, or config
    /// inputs. It uses the default tree version of the loaded game
    /// data.
    ///
    /// # Errors
    ///
    /// Returns an error if the build cannot be created. It does not fail today.
    pub fn new_build(&mut self, game: Game) -> Result<(), BuildError> {
        let doc = blank_build(game, self.game_data(game));
        let summary = BuildSummary::from_document(&doc);
        self.replace_build(doc, summary, false);
        Ok(())
    }

    /// Creates the open build of `game` again when it is still the untouched blank build from
    /// before the game data of `game` was loaded, so it picks up the loaded tree version and class
    /// start node. The active game stays.
    pub fn refresh_blank_build(&mut self, game: Game) {
        self.with_open_build(game, |state| {
            if state.game_data(game).is_none()
                || state.is_dirty()
                || state.open.build_name.is_some()
            {
                return;
            }
            let is_unloaded_blank = state
                .active_build()
                .is_some_and(|doc| *doc == blank_build(game, None));
            if is_unloaded_blank {
                let _ = state.new_build(game);
            }
        });
    }
}
