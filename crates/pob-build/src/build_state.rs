//! State of the active build and its game data.

use std::sync::{Arc, Mutex, PoisonError};

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::Poe1Engine;
use pob_poe2::Poe2Engine;

mod base_items;
mod character_choices;
mod config;
mod edit;
mod eval_cache;
mod gems;
mod header;
mod history;
mod items;
mod jewels;
mod new_build;
mod party;
mod passive;
mod session_status;
mod sets;

pub use base_items::{
    BaseItemOption, RareItemOption, RuneOption, RuneSlotOption, UniqueItemOption,
};
pub use character_choices::is_bandit;
use config::ModBrowserCache;
pub use config::{
    ConfigChoiceView, ConfigHeadingView, ConfigOptionView, ConfigSectionView, CustomModifierInput,
    ModBrowserEntry, check_custom_mod_lines,
};
pub(crate) use edit::active_skill_set_ref;
use eval_cache::EvalCache;
use gems::GemRankingCache;
#[cfg(test)]
pub(crate) use gems::edits_tests::spell_skill;
pub(crate) use gems::find_choice_group;
pub use gems::{
    ActiveSkillOption, GemCorruption, GemLineStyle, GemOption, GemPaste, GemPick, GemRankEntry,
    GemRankStat, GemRankingBatch, GemRankingResult, GemRankingSnapshot, GemTextColor, GemTextSpan,
    GemTooltip, GemTooltipLine, GemUpdate, GroupSockets, GroupSource, ItemSockets,
    MonsterLevelBase, MonsterLibrary, MonsterLibraryCatalog, MonsterOption, OptimizeSockets,
    PatchField, SkillChoicesUpdate, SkillEditPreview, SkillGroupPaste, SkillGroupUpdate,
    SupportGain, SupportGainSnapshot, gem_error, gem_is_support, gem_ranking_workers, gem_skill,
    gem_spec_base_id, gem_spec_color, group_active_skill_options, group_display_label,
    group_sockets, group_source, is_granted_gem, optimize_sockets_states, vaal_gem_skills,
};
use history::History;
pub(crate) use items::active_item_set_ref;
pub use items::trade;
pub use items::{
    AddImplicitRequest, AffixGroupOption, AffixQuery, AffixSlotPatch, AffixTierOption,
    AltVariantControl, AnointPatch, ApplyAffixRequest, CardCharacter, CatalystOption,
    CharacterRuneOption, CharacterRuneSlot, ClusterNotablePlace, ClusterNotablePosition,
    ClusterPatch, ClusterSkillOption, ClusterState, ComparedItem, CorruptItemRequest,
    CorruptModOption, CorruptMode, CorruptRollRangeEdit, CorruptRollRangeLine,
    CorruptSourceOptions, CrucibleNode, CrucibleOption, DEFAULT_AFFIX_GROUP_LIMIT, DISPLAY_ITEM_ID,
    DisplayItem, EnchantmentSkillGroup, EnchantmentSourceEntry, EquippedSlot, FoulbornMod,
    FoulbornPatch, ImplicitGroupOption, ImplicitModOption, ImplicitSourceId, ImplicitSourceOptions,
    ItemAffixPool, ItemAffixPreviews, ItemAffixSlot, ItemChange, ItemComparison,
    ItemComparisonSnapshot, ItemControlsMeta, ItemCorruptOptions, ItemCraftPatch, ItemCraftState,
    ItemEnchantmentCatalog, ItemImplicitOptions, ItemRanking, ItemRankingSnapshot, ItemReader,
    ItemRollableMod, RankingPlace, SocketLimits, TaggedModLine, VariantSlot, character_rune_slots,
    charm_slot_warning, compatible_build_item_slots, compatible_item_slots, equip_slots,
    equipment_slots, first_equipped_slots, is_toggleable_consumable_slot, item_controls_meta,
    item_craft_state, item_craft_state_with_data,
};
pub use jewels::{
    ApplyTimelessSeedRequest, TimelessConquerorOption, TimelessFallbackSnapshot,
    TimelessFallbackWeightsRequest, TimelessFinderCatalog, TimelessJewelTypeOption,
    TimelessMatchedNode, TimelessModFilter, TimelessModOption, TimelessNodeOption,
    TimelessSeedApplied, TimelessSeedMatch, TimelessSeedSearchRequest, TimelessSeedSearchResult,
    TimelessSeedSearchSnapshot, TimelessSocketOption, is_jewel_text,
};
pub use passive::{
    AnointRankEntry, AnointRankResult, AnointRankingBatch, AnointRankingSnapshot, AscendancyOption,
    ClassChange, ClassOption, ClassPick, ClusterNotablePower, NodePowerEntry, NodePowerRequest,
    NodePowerResult, NodePowerSnapshot, PassiveAttribute, PowerMetric, PowerStat, accepts_tattoos,
    anoint_notable_matches, anoint_ranking_workers, anoint_search, class_options,
    cluster_subgraphs, drop_disconnected_nodes, find_class, is_attribute_node, node_power_workers,
    node_tattoos, rank_anoints, selected_class,
};
use passive::{AnointRankingCache, NodePowerCache};
pub(crate) use passive::{
    convert_legacy_cluster_ids, decode_legacy_url, is_start_node, settle_loaded_choices,
};
pub use session_status::SessionStatus;
pub use sets::{
    ComparePowerCategories, ComparePowerCategory, ComparePowerReport, ComparePowerRow,
    ComparePowerSnapshot, ComparedBuildList, ComparedItemPlace, LoadoutEdit, LoadoutSelection,
    NamedLoadout, SetKind, SpecRefund, SpecSwitch, TreeSpecRow, TreeSpecTooltip, TreeVersionOption,
    TreeVersions, loadout_spec_info, named_loadouts, older_tree_version, set_display_title,
    tree_versions,
};
pub use sets::{PlannerImport, SharedItemSet};
pub(crate) use sets::{is_json, is_planner_build, planner_build};

use crate::evaluate::active_spec;
use crate::import::{set_import_link, settle_imported_build, settle_target_version};
use crate::{
    AllocationCounts, BuildError, BuildInput, BuildSummary, GameData, ImportTarget, OldVersion,
    SavedKind, UnifiedCalcOutput, allocation_counts, evaluate_shown_build, import_build_input,
};

/// Result of importing a build.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildImport {
    /// Metadata of the imported build.
    pub summary: BuildSummary,
    /// Calculated stats. `None` when the game data of the build is not loaded.
    pub output: Option<UnifiedCalcOutput>,
    /// What the import could not take from the input.
    pub warnings: Vec<String>,
}

/// Copy of the active build that a save writes outside the state lock.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveSnapshot {
    /// Build XML of the snapshot.
    pub xml: String,
    doc: BuildDocument,
    /// Build replacement count when the snapshot was taken.
    generation: u64,
}

/// Active build, undo history, calculations, and game data for both games.
#[derive(Debug)]
pub struct BuildState {
    active_game: Game,
    poe1: Poe1Engine,
    poe2: Poe2Engine,
    poe1_data: Option<Arc<GameData>>,
    poe2_data: Option<Arc<GameData>>,
    build: Option<(BuildDocument, BuildSummary)>,
    build_name: Option<String>,
    history: History,
    /// Count of active build replacements. A save of a replaced build must not label the new one.
    build_generation: u64,
    /// Count of active build and game data changes. A node power or support ranking result of
    /// an older revision is stale.
    revision: u64,
    /// Count of changes of the active build, also of its notes. An agent edit that saw an older
    /// count is stale.
    edit_count: u64,
    /// Attribute of newly allocated `PoE` 2 attribute nodes.
    path_attribute: PassiveAttribute,
    node_power_cache: NodePowerCache,
    anoint_ranking_cache: AnointRankingCache,
    gem_ranking_cache: GemRankingCache,
    mod_browser_cache: ModBrowserCache,
    /// Last calculation of the active build, keyed by `(build_generation, revision)`. Exports
    /// and hover previews reuse it without cloning or recalculating the unchanged build.
    active_output: Mutex<EvalCache<(u64, u64), Arc<UnifiedCalcOutput>, 1>>,
    /// Cached Calcs tab calculations keyed by `(build_generation, revision, target)` so cell hover
    /// previews and pinned breakdowns do not re-run the calculation engine.
    calcs_calculations:
        Mutex<EvalCache<(u64, u64, crate::CalcsSkillTarget), Arc<crate::evaluate::Calculation>, 1>>,
    /// Builds of the Compare tab. They belong to the active build.
    compared: sets::ComparedBuilds,
    /// The item that the Items tab shows and edits. It belongs to the active build.
    display_item: Option<DisplayItem>,
}

impl Default for BuildState {
    fn default() -> Self {
        Self::new()
    }
}

impl BuildState {
    /// Creates a state with no game data and no build, targeting Path of Exile 1.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            active_game: Game::Poe1,
            poe1: Poe1Engine::new(),
            poe2: Poe2Engine::new(),
            poe1_data: None,
            poe2_data: None,
            build: None,
            build_name: None,
            history: History::new(),
            build_generation: 0,
            revision: 0,
            edit_count: 0,
            path_attribute: PassiveAttribute::Strength,
            node_power_cache: NodePowerCache::new(),
            anoint_ranking_cache: AnointRankingCache::new(),
            gem_ranking_cache: GemRankingCache::new(),
            mod_browser_cache: ModBrowserCache::new(),
            active_output: Mutex::new(EvalCache::new()),
            calcs_calculations: Mutex::new(EvalCache::new()),
            compared: sets::ComparedBuilds::new(),
            display_item: None,
        }
    }

    /// Returns the currently active game.
    #[must_use]
    pub const fn active_game(&self) -> Game {
        self.active_game
    }

    /// Switches the active game. The build and its undo history stay as they are.
    pub fn switch_game(&mut self, game: Game) -> SessionStatus {
        self.active_game = game;
        self.session_status()
    }

    /// Replaces the loaded data for the game. A build of the game gets the socket groups of its
    /// granted skills. A clean build stays clean. Many states can share one loaded `GameData`.
    pub fn load_game_data(&mut self, game_data: impl Into<Arc<GameData>>) {
        let game_data = game_data.into();
        let game = game_data.game;
        match game {
            Game::Poe1 => self.poe1_data = Some(game_data),
            Game::Poe2 => self.poe2_data = Some(game_data),
        }
        if self.active_build().is_some_and(|doc| doc.game == game) {
            self.count_edit();
            let clean = !self.is_dirty();
            self.sync_granted_groups();
            if clean && let Some((doc, _)) = &self.build {
                self.history.mark_clean(doc);
            }
        }
        self.mod_browser_cache.clear_game(game);
        self.invalidate_eval_caches();
    }

    /// Returns the loaded data for a game.
    #[must_use]
    pub fn game_data(&self, game: Game) -> Option<&GameData> {
        match game {
            Game::Poe1 => self.poe1_data.as_deref(),
            Game::Poe2 => self.poe2_data.as_deref(),
        }
    }

    /// Returns a shared handle to the loaded data for a game, for work outside the state lock.
    #[must_use]
    pub fn game_data_shared(&self, game: Game) -> Option<Arc<GameData>> {
        match game {
            Game::Poe1 => self.poe1_data.clone(),
            Game::Poe2 => self.poe2_data.clone(),
        }
    }

    /// Returns the active build.
    #[must_use]
    pub fn active_build(&self) -> Option<&BuildDocument> {
        self.build.as_ref().map(|(doc, _)| doc)
    }

    /// Returns the saved name of the active build, if it was loaded from or saved to the store.
    #[must_use]
    pub fn active_build_name(&self) -> Option<&str> {
        self.build_name.as_deref()
    }

    /// Count of active build replacements.
    #[must_use]
    pub const fn build_generation(&self) -> u64 {
        self.build_generation
    }

    /// Count of active build and game data changes that can change a calculation.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Count of changes of the active build: edits (also of the notes), undo, redo, build
    /// replacements, and game data loads of its game. Unlike [`Self::revision`], a notes edit
    /// increases it.
    #[must_use]
    pub const fn edit_count(&self) -> u64 {
        self.edit_count
    }

    /// Records a change of the active build in [`Self::edit_count`].
    const fn count_edit(&mut self) {
        self.edit_count = self.edit_count.wrapping_add(1);
    }

    /// Returns whether the active build differs from its last clean (saved, loaded, or imported)
    /// state.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.active_build()
            .is_some_and(|doc| !self.history.is_clean(doc))
    }

    /// Records that the active build matches the saved build named `name`.
    pub fn mark_saved(&mut self, name: &str) {
        self.build_name = Some(name.to_owned());
        if let Some((doc, _)) = &self.build {
            self.history.mark_clean(doc);
        }
    }

    /// Copies the active build and its XML for a save outside the state lock.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported.
    pub fn save_snapshot(&self) -> Result<SaveSnapshot, BuildError> {
        let doc = self
            .active_build()
            .cloned()
            .ok_or(BuildError::NoActiveBuild)?;
        Ok(SaveSnapshot {
            xml: self.export_build_xml()?,
            doc,
            generation: self.build_generation,
        })
    }

    /// Records that `snapshot` of the active build was saved as `name`. The active build stays
    /// dirty when it changed after the snapshot.
    ///
    /// Returns `false` and changes nothing when the active build was replaced after the
    /// snapshot.
    pub fn mark_saved_snapshot(&mut self, name: &str, snapshot: &SaveSnapshot) -> bool {
        if snapshot.generation != self.build_generation {
            return false;
        }
        self.build_name = Some(name.to_owned());
        self.history.mark_clean(&snapshot.doc);
        true
    }

    /// Returns the part of the saved path of the active build after `path`. `None` when a change
    /// of the entry at `path` does not change the saved build.
    fn saved_path_after(&self, kind: SavedKind, path: &str) -> Option<String> {
        let rest = self.build_name.as_deref()?.strip_prefix(path)?;
        let is_changed = match kind {
            SavedKind::Build => rest.is_empty(),
            SavedKind::Folder => rest.starts_with('/'),
        };
        is_changed.then(|| rest.to_owned())
    }

    /// Follows the rename of a saved build or folder. The dirty state does not change.
    pub fn rename_saved(&mut self, kind: SavedKind, from: &str, to: &str) {
        if let Some(rest) = self.saved_path_after(kind, from) {
            self.build_name = Some(format!("{to}{rest}"));
        }
    }

    /// Removes the saved name from the active build after its saved build or folder is deleted.
    /// The active build then has no clean state and is dirty.
    pub fn forget_saved(&mut self, kind: SavedKind, path: &str) {
        if self.saved_path_after(kind, path).is_some() {
            self.build_name = None;
            self.history.clear_clean();
        }
    }

    /// Returns passive, ascendancy, and total allocated node counts of the active build and their
    /// budgets. `output` is the calculation of the active build; see [`allocation_counts`].
    /// `None` when no build is open or the game data of the build is not loaded: the tree and the
    /// constants tell which allocated nodes cost a point.
    ///
    /// # Errors
    ///
    /// Returns an error if the passive tree version of the active spec is not loaded.
    pub fn allocation_counts(
        &self,
        output: Option<&UnifiedCalcOutput>,
    ) -> Result<Option<AllocationCounts>, BuildError> {
        let (Some(tree), Ok((doc, game_data))) =
            (self.active_tree()?, self.active_build_and_data())
        else {
            return Ok(None);
        };
        Ok(Some(allocation_counts(
            doc,
            tree,
            &game_data.constants,
            output,
        )))
    }

    /// The active build and the game data of its game.
    fn active_build_and_data(&self) -> Result<(&BuildDocument, &GameData), BuildError> {
        let doc = self.active_build_ref()?;
        let game_data = self
            .game_data(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        Ok((doc, game_data))
    }

    /// Returns the passive tree data of the active spec. `None` when no build is imported or the
    /// game data of the build is not loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if the game data is loaded without the tree version of the active spec.
    pub fn active_tree(&self) -> Result<Option<&PassiveTreeData>, BuildError> {
        let Some(doc) = self.active_build() else {
            return Ok(None);
        };
        let spec_version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
        self.game_data(doc.game)
            .map(|game_data| game_data.tree_for_version(spec_version))
            .transpose()
    }

    /// Imports build XML or a share code, makes it the active build, and switches to its game.
    ///
    /// The build is calculated when the game data of its game is loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if the input cannot be imported or calculated. The active build and game
    /// stay unchanged in that case.
    pub fn import_build(&mut self, input: &str) -> Result<BuildImport, BuildError> {
        let input = self.read_build_input(input)?;
        self.import_document(input)
    }

    /// Reads the text of an import: build XML, a share code, or `PoE` 2 build planner files. A
    /// JSON array of planner files is one build with a loadout for each file.
    ///
    /// # Errors
    ///
    /// Returns an error if the text is not a build, or if it is a planner file and the `PoE` 2 game
    /// data is not loaded.
    pub fn read_build_input(&self, input: &str) -> Result<BuildInput, BuildError> {
        if is_json(input) {
            let data = self
                .game_data(Game::Poe2)
                .ok_or(BuildError::GameDataNotLoaded(Game::Poe2))?;
            return planner_build(input, data);
        }
        Ok(BuildInput {
            doc: import_build_input(input)?,
            warnings: Vec::new(),
        })
    }

    /// Imports like [`Self::import_build`], as upstream opens a build. `import_link` is the build
    /// site link of the input; a save writes it as `importLink`. An import to the active build
    /// keeps its saved name, so that a save replaces its file, and leaves it unsaved. `old` tells
    /// what a build for another game version does.
    ///
    /// # Errors
    ///
    /// Returns an error if the input cannot be imported or calculated, if the target is the
    /// active build and it has no saved file, or [`BuildError::OldGameVersion`] when `old` is
    /// [`OldVersion::Ask`]. The active build stays unchanged in that case.
    pub fn import_build_to(
        &mut self,
        input: &str,
        target: ImportTarget,
        import_link: Option<&str>,
        old: OldVersion,
    ) -> Result<BuildImport, BuildError> {
        let saved_name = match target {
            ImportTarget::Active => Some(self.build_name.clone().ok_or_else(|| {
                BuildError::InvalidInput("the build has no saved file to import to".to_owned())
            })?),
            ImportTarget::New => None,
        };
        let mut input = self.read_build_input(input)?;
        settle_target_version(&mut input.doc, old)?;
        if let Some(link) = import_link {
            set_import_link(&mut input.doc, link);
        }
        let import = self.import_document(input)?;
        if saved_name.is_some() {
            self.build_name = saved_name;
            self.history.clear_clean();
        }
        Ok(import)
    }

    fn import_document(&mut self, input: BuildInput) -> Result<BuildImport, BuildError> {
        let BuildInput { mut doc, warnings } = input;
        let output = self
            .game_data(doc.game)
            .map(|game_data| settle_imported_build(&mut doc, game_data))
            .transpose()?;
        let summary = BuildSummary::from_document(&doc);
        self.replace_build(doc, summary.clone());
        if let Some(output) = &output {
            self.store_active_output(output);
        }
        Ok(BuildImport {
            summary,
            output,
            warnings,
        })
    }

    /// Makes `doc` the clean active build without a saved name or undo history, and switches to
    /// its game.
    fn replace_build(&mut self, doc: BuildDocument, summary: BuildSummary) {
        self.active_game = doc.game;
        self.build_name = None;
        self.history.clear();
        self.history.mark_clean(&doc);
        self.build = Some((doc, summary));
        self.compared.clear();
        self.display_item = None;
        self.path_attribute = PassiveAttribute::default();
        self.build_generation = self.build_generation.wrapping_add(1);
        self.count_edit();
        self.invalidate_eval_caches();
    }

    /// Makes cached and in-flight node power and support ranking results stale after the build
    /// or its data changed.
    fn invalidate_eval_caches(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.node_power_cache.clear();
        self.anoint_ranking_cache.clear();
        self.gem_ranking_cache.clear();
        self.active_output
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.calcs_calculations
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    const fn active_output_key(&self) -> (u64, u64) {
        (self.build_generation, self.revision)
    }

    fn store_active_output_arc(&self, output: Arc<UnifiedCalcOutput>) {
        self.active_output
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .put(self.active_output_key(), &[Some(output)]);
    }

    /// Records `output` as the calculation of the active build in its current state.
    fn store_active_output(&self, output: &UnifiedCalcOutput) {
        self.store_active_output_arc(Arc::new(output.clone()));
    }

    fn cached_active_output_arc(&self) -> Option<Arc<UnifiedCalcOutput>> {
        self.active_output
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&self.active_output_key(), 0)
    }

    /// Returns the stored calculation of the active build when it matches the current state.
    #[must_use]
    pub fn cached_active_output(&self) -> Option<UnifiedCalcOutput> {
        self.cached_active_output_arc()
            .map(|output| (*output).clone())
    }

    /// Calculates the active build. Returns the stored calculation when the build did not change
    /// after it. `None` when the game data of the build is not loaded.
    ///
    /// Do not call it inside an edit: the revision changes only after the edit.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the calculation fails.
    pub fn evaluate_active_build(&self) -> Result<Option<UnifiedCalcOutput>, BuildError> {
        let doc = self.active_build_ref()?;
        let Some(game_data) = self.game_data(doc.game) else {
            return Ok(None);
        };
        self.evaluate_cached_output(doc, game_data)
            .map(|output| Some((*output).clone()))
    }

    fn evaluate_cached_output(
        &self,
        doc: &BuildDocument,
        game_data: &GameData,
    ) -> Result<Arc<UnifiedCalcOutput>, BuildError> {
        if let Some(output) = self.cached_active_output_arc() {
            return Ok(output);
        }
        let output = Arc::new(evaluate_shown_build(doc, game_data)?);
        self.store_active_output_arc(Arc::clone(&output));
        Ok(output)
    }

    /// Calculates the active build for the Calcs tab, caching the calculation per
    /// `(build_generation, revision, target)` so cell hover previews and breakdown lookups reuse
    /// the last calculation without re-running the engine.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, `target` is invalid,
    /// or the calculation fails.
    pub fn calcs_view(
        &self,
        target: &crate::CalcsSkillTarget,
        cell: Option<&str>,
    ) -> Result<crate::CalcsView, BuildError> {
        let doc = self.active_build_ref()?;
        let game_data = self
            .game_data(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        crate::evaluate::check_target(doc, game_data, target)?;
        let key = (self.build_generation, self.revision, target.clone());
        let cached = self
            .calcs_calculations
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key, 0);
        let calculation = if let Some(calculation) = cached {
            calculation
        } else {
            let calculation = Arc::new(crate::evaluate::Calculation::run(doc, game_data, target)?);
            self.calcs_calculations
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .put(key, &[Some(Arc::clone(&calculation))]);
            calculation
        };
        Ok(calculation.view(doc, game_data, target, cell))
    }

    #[cfg(test)]
    pub(crate) fn cached_calcs_arc(
        &self,
        target: &crate::CalcsSkillTarget,
    ) -> Option<Arc<crate::evaluate::Calculation>> {
        let key = (self.build_generation, self.revision, target.clone());
        self.calcs_calculations
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key, 0)
    }

    /// Whether a result of `build_generation` and `revision` belongs to the current build state.
    const fn is_current(&self, build_generation: u64, revision: u64) -> bool {
        build_generation == self.build_generation && revision == self.revision
    }
}
