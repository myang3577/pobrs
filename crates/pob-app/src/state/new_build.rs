//! Creation of a clean build.

use pob_core::Game;
use pob_core::build_xml::{
    BuildDocument, BuildMeta, ConfigSet, GemOptions, ItemSet, SkillSet, TreeSpec, Unmodelled,
};
use pob_data_gen::default_tree_version;

use super::AppState;
use crate::{AppError, BuildSummary, GameBundle};

/// Starting class and its tree class ID when the game data is not loaded.
const fn default_class(game: Game) -> (&'static str, u32) {
    match game {
        Game::Poe1 => ("Marauder", 1),
        Game::Poe2 => ("Warrior", 6),
    }
}

/// Upstream `liveTargetVersion` of each game.
const fn target_version(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "3_0",
        Game::Poe2 => "0_1",
    }
}

fn blank_build(game: Game, bundle: Option<&GameBundle>) -> BuildDocument {
    let (class_name, fallback_id) = default_class(game);
    let tree_version = bundle.map_or_else(
        || default_tree_version(game).to_owned(),
        |bundle| bundle.tree.tree_version.clone(),
    );
    let class = bundle.and_then(|bundle| {
        bundle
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
            target_version: Some(target_version(game).to_owned()),
            class_name: Some(class_name.to_owned()),
            ascend_class_name: None,
            main_socket_group: 1,
            bandit: None,
            pantheon_major_god: None,
            pantheon_minor_god: None,
            character_level_auto_mode: true,
            view_mode: None,
            spectres: Vec::new(),
            beast_companions: Vec::new(),
            results: pob_core::build_xml::CalculatedResults::default(),
            timeless: pob_core::build_xml::TimelessFinderState::default(),
            unmodelled: Unmodelled::default(),
        },
        active_spec: 1,
        specs: vec![spec],
        active_skill_set: 1,
        skill_sets: vec![SkillSet {
            id: 1,
            title: None,
            groups: Vec::new(),
            unmodelled: Unmodelled::default(),
        }],
        gem_options: GemOptions::default(),
        active_item_set: 1,
        items: Vec::new(),
        item_sets: vec![ItemSet {
            id: 1,
            title: None,
            use_second_weapon_set: false,
            slots: Vec::new(),
            character_runes: Vec::new(),
            unmodelled: Unmodelled::default(),
        }],
        active_config_set: 1,
        config_sets: vec![ConfigSet {
            id: 1,
            title: None,
            inputs: Vec::new(),
            placeholders: Vec::new(),
            custom_modifier_blocks: Vec::new(),
            unmodelled: Unmodelled::default(),
        }],
        notes: None,
        party: pob_core::build_xml::PartySection::default(),
        calcs: pob_core::build_xml::CalcsTabState::default(),
        tree_view: pob_core::build_xml::TreeViewState::default(),
        show_item_stat_differences: true,
        unmodelled: Unmodelled::default(),
    }
}

impl AppState {
    /// Replaces the active build with a clean level 1 build and switches to `game`.
    ///
    /// `PoE` 1 starts as a Marauder, `PoE` 2 as a Warrior. The build has only the
    /// class start node allocated, when game data is loaded, and no skills, items, or config
    /// inputs. It uses the default tree version of the loaded game
    /// data.
    ///
    /// # Errors
    ///
    /// Returns an error if the build cannot be created. It does not fail today.
    pub fn new_build(&mut self, game: Game) -> Result<(), AppError> {
        let doc = blank_build(game, self.bundle(game));
        let summary = BuildSummary::from_document(&doc);
        self.replace_build(doc, summary);
        Ok(())
    }

    /// Re-initializes the active build when it is still the untouched default blank build created
    /// before game data for `game` was loaded, so it picks up the loaded tree version and class
    /// start node.
    pub fn refresh_blank_build(&mut self, game: Game) {
        if self.bundle(game).is_none() || self.is_dirty() || self.build_name.is_some() {
            return;
        }
        let is_unloaded_blank = self
            .active_build()
            .is_some_and(|doc| *doc == blank_build(game, None));
        if is_unloaded_blank {
            let _ = self.new_build(game);
        }
    }
}
