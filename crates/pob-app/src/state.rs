//! Application state: loaded game bundles, active game, and active build.

use std::sync::{Arc, Mutex, PoisonError};

use pob_core::build_xml::BuildDocument;
use pob_core::{Game, GameInfo};
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::Poe1Engine;
use pob_poe2::Poe2Engine;
use serde::{Deserialize, Serialize};

mod base_items;
mod character_choices;
mod config;
mod edit;
#[cfg(test)]
mod export_tests;
mod gems;
mod header;
#[cfg(test)]
mod header_tests;
mod history;
mod items;
mod jewels;
mod new_build;
mod party;
mod passive;
mod sets;

pub use base_items::{
    BaseItemOption, RareItemOption, RuneOption, RuneSlotOption, UniqueItemOption,
};
use config::ModBrowserCache;
pub use config::{
    ConfigChoiceView, ConfigHeadingView, ConfigOptionView, ConfigSectionView, CustomModifierInput,
    ModBrowserEntry, check_custom_mod_lines,
};
pub(crate) use edit::active_skill_set_ref;
use gems::GemRankingCache;
#[cfg(test)]
pub(crate) use gems::edits_tests::spell_skill;
pub(crate) use gems::find_choice_group;
pub use gems::{
    ActiveSkillOption, GemCorruption, GemLineStyle, GemOption, GemPaste, GemPick, GemRankEntry,
    GemRankStat, GemRankingBatch, GemRankingResult, GemRankingSnapshot, GemTextColor, GemTextSpan,
    GemTooltip, GemTooltipLine, GemUpdate, GroupSockets, GroupSource, ItemSockets,
    MonsterLevelBase, MonsterLibrary, MonsterLibraryCatalog, MonsterOption, OptimiseSockets,
    PatchField, SkillChoicesUpdate, SkillEditPreview, SkillGroupPaste, SkillGroupUpdate, gem_error,
    gem_is_support, gem_ranking_workers, gem_skill, gem_spec_color, group_active_skill_options,
    group_display_label, group_sockets, group_source, is_granted_gem, optimise_sockets_states,
    vaal_gem_skills,
};
use history::History;
pub(crate) use items::active_item_set_ref;
pub use items::{
    AddImplicitRequest, AffixGroupOption, AffixQuery, AffixSlotPatch, AffixTierOption,
    AltVariantControl, AnointPatch, ApplyAffixRequest, CharacterRuneOption, CharacterRuneSlot,
    ClusterNotablePlace, ClusterNotablePosition, ClusterPatch, ClusterSkillOption, ClusterState,
    ComparedItem, CorruptItemRequest, CorruptModOption, CorruptMode, CorruptRollRangeEdit,
    CorruptRollRangeLine, CorruptSourceOptions, CrucibleNode, CrucibleOption,
    DEFAULT_AFFIX_GROUP_LIMIT, DISPLAY_ITEM_ID, DisplayItem, EnchantmentSkillGroup,
    EnchantmentSourceEntry, EquippedSlot, FoulbornMod, FoulbornPatch, ImplicitGroupOption,
    ImplicitModOption, ImplicitSourceId, ImplicitSourceOptions, ItemAffixPool, ItemAffixPreviews,
    ItemAffixSlot, ItemChange, ItemComparison, ItemComparisonSnapshot, ItemControlsMeta,
    ItemCorruptOptions, ItemCraftPatch, ItemCraftState, ItemEnchantmentCatalog,
    ItemImplicitOptions, ItemRankingSnapshot, ItemReader, ItemRollableMod, SocketLimits,
    TaggedModLine, VariantSlot, character_rune_slots, compatible_build_item_slots,
    compatible_item_slots, equip_slots, equipment_slots, first_equipped_slots,
    is_toggleable_consumable_slot, item_controls_meta, item_craft_state,
    item_craft_state_with_data,
};
pub use jewels::{
    ApplyTimelessSeedRequest, TimelessConquerorOption, TimelessFallbackSnapshot,
    TimelessFallbackWeightsRequest, TimelessFinderCatalog, TimelessJewelTypeOption,
    TimelessMatchedNode, TimelessModFilter, TimelessModOption, TimelessNodeOption,
    TimelessSeedApplied, TimelessSeedMatch, TimelessSeedSearchRequest, TimelessSeedSearchResult,
    TimelessSeedSearchSnapshot, TimelessSocketOption, is_jewel_text,
};
pub use passive::{
    AnointRankEntry, AnointRankResult, AnointRankingBatch, AnointRankingSnapshot, ClassChange,
    ClusterNotablePower, NodePowerEntry, NodePowerRequest, NodePowerResult, NodePowerSnapshot,
    PassiveAttribute, PowerMetric, PowerStat, accepts_tattoos, anoint_ranking_workers,
    drop_disconnected_nodes, is_attribute_node, node_power_workers, node_tattoos, rank_anoints,
};
use passive::{AnointRankingCache, NodePowerCache};
pub(crate) use passive::{
    convert_legacy_cluster_ids, decode_legacy_url, is_start_node, settle_loaded_choices,
};
pub use sets::SharedItemSet;
pub use sets::{
    ComparePowerCategories, ComparePowerCategory, ComparePowerReport, ComparePowerRow,
    ComparePowerSnapshot, ComparedBuildList, ComparedItemPlace, LoadoutEdit, LoadoutSelection,
    NamedLoadout, SetKind, SpecRefund, SpecSwitch, TreeSpecRow, TreeSpecTooltip, TreeVersionOption,
    TreeVersions, loadout_spec_info, named_loadouts, older_tree_version, set_display_title,
    tree_versions,
};

use crate::evaluate::active_spec;
use crate::import::{set_import_link, settle_imported_build};
use crate::{
    AllocationCounts, AppError, BuildSummary, GameBundle, ImportTarget, SavedKind,
    UnifiedCalcOutput, allocation_counts, evaluate_shown_build, import_build_input,
};

/// Snapshot of application status exposed to the desktop UI and CLI tools.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppStatus {
    /// Currently selected game.
    pub active_game: Game,
    /// Metadata for the `PoE` 1 engine.
    pub poe1: GameInfo,
    /// Metadata for the `PoE` 2 engine.
    pub poe2: GameInfo,
    /// Games with loaded game data.
    pub loaded_games: Vec<Game>,
    /// Summary of the active build.
    pub active_build: Option<BuildSummary>,
}

/// Result of importing a build.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildImport {
    /// Metadata of the imported build.
    pub summary: BuildSummary,
    /// Calculated stats. `None` when the game data of the build is not loaded.
    pub output: Option<UnifiedCalcOutput>,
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

/// Top-level application state holding both games.
#[derive(Debug)]
pub struct AppState {
    active_game: Game,
    poe1: Poe1Engine,
    poe2: Poe2Engine,
    poe1_bundle: Option<Arc<GameBundle>>,
    poe2_bundle: Option<Arc<GameBundle>>,
    build: Option<(BuildDocument, BuildSummary)>,
    build_name: Option<String>,
    history: History,
    /// Count of active build replacements. A save of a replaced build must not label the new one.
    build_generation: u64,
    /// Count of active build and game data changes. A node power or support ranking result of
    /// an older revision is stale.
    revision: u64,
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

/// Most buckets of an evaluation cache. One bucket holds the results of one key.
const EVAL_CACHE_CAPACITY: usize = 8;

/// Bounded cache of evaluation results by key, least recently used first. A bucket holds one
/// result slot for each of the `N` stats of its key.
#[derive(Debug)]
struct EvalCache<K, R, const N: usize> {
    entries: Vec<(K, [Option<R>; N])>,
}

impl<K: PartialEq, R: Clone, const N: usize> EvalCache<K, R, N> {
    const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns the cached result in `slot` and makes its bucket the most recently used.
    fn get(&mut self, key: &K, slot: usize) -> Option<R> {
        let position = self.entries.iter().position(|(known, slots)| {
            known == key && slots.get(slot).is_some_and(Option::is_some)
        })?;
        let entry = self.entries.remove(position);
        let result = entry.1.get(slot).cloned().flatten();
        self.entries.push(entry);
        result
    }

    /// Adds the calculated slots of `results` to the bucket of `key` and makes it the most
    /// recently used. The least recently used bucket goes when the cache is full.
    fn put(&mut self, key: K, results: &[Option<R>; N]) {
        let mut slots = self
            .entries
            .iter()
            .position(|(known, _)| *known == key)
            .map_or_else(
                || std::array::from_fn(|_| None),
                |position| self.entries.remove(position).1,
            );
        for (slot, result) in slots.iter_mut().zip(results) {
            if result.is_some() {
                slot.clone_from(result);
            }
        }
        if self.entries.len() >= EVAL_CACHE_CAPACITY {
            self.entries.remove(0);
        }
        self.entries.push((key, slots));
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    /// Creates a state with no game data and no build, targeting Path of Exile 1.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            active_game: Game::Poe1,
            poe1: Poe1Engine::new(),
            poe2: Poe2Engine::new(),
            poe1_bundle: None,
            poe2_bundle: None,
            build: None,
            build_name: None,
            history: History::new(),
            build_generation: 0,
            revision: 0,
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
    pub fn switch_game(&mut self, game: Game) -> AppStatus {
        self.active_game = game;
        self.status()
    }

    /// Stores a game bundle. It replaces the bundle of the same game. A build of the game gets the
    /// socket groups of its granted skills. This is not an edit: a clean build stays clean.
    pub fn load_bundle(&mut self, bundle: GameBundle) {
        let game = bundle.game;
        match game {
            Game::Poe1 => self.poe1_bundle = Some(Arc::new(bundle)),
            Game::Poe2 => self.poe2_bundle = Some(Arc::new(bundle)),
        }
        if self.active_build().is_some_and(|doc| doc.game == game) {
            let clean = !self.is_dirty();
            self.sync_granted_groups();
            if clean && let Some((doc, _)) = &self.build {
                self.history.mark_clean(doc);
            }
        }
        self.mod_browser_cache.clear_game(game);
        self.invalidate_eval_caches();
    }

    /// Returns the loaded bundle of a game.
    #[must_use]
    pub fn bundle(&self, game: Game) -> Option<&GameBundle> {
        match game {
            Game::Poe1 => self.poe1_bundle.as_deref(),
            Game::Poe2 => self.poe2_bundle.as_deref(),
        }
    }

    /// Returns a shared handle to the loaded bundle of a game, for work outside the state lock.
    #[must_use]
    pub fn bundle_shared(&self, game: Game) -> Option<Arc<GameBundle>> {
        match game {
            Game::Poe1 => self.poe1_bundle.clone(),
            Game::Poe2 => self.poe2_bundle.clone(),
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
    pub fn save_snapshot(&self) -> Result<SaveSnapshot, AppError> {
        let doc = self
            .active_build()
            .cloned()
            .ok_or(AppError::NoActiveBuild)?;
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
    ///
    /// # Errors
    ///
    /// Returns an error if the passive tree version of the active spec is not loaded.
    pub fn allocation_counts(
        &self,
        output: Option<&UnifiedCalcOutput>,
    ) -> Result<AllocationCounts, AppError> {
        let Some(doc) = self.active_build() else {
            return Ok(AllocationCounts::default());
        };
        let constants = self.bundle(doc.game).map(|bundle| &bundle.constants);
        Ok(allocation_counts(
            doc,
            self.active_tree()?,
            constants,
            output,
        ))
    }

    /// Returns the passive tree data of the active spec. `None` when no build is imported or the
    /// game data of the build is not loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if the game data is loaded without the tree version of the active spec.
    pub fn active_tree(&self) -> Result<Option<&PassiveTreeData>, AppError> {
        let Some(doc) = self.active_build() else {
            return Ok(None);
        };
        let spec_version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
        self.bundle(doc.game)
            .map(|bundle| bundle.tree_for_version(spec_version))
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
    pub fn import_build(&mut self, input: &str) -> Result<BuildImport, AppError> {
        self.import_document(import_build_input(input)?)
    }

    /// Imports like [`Self::import_build`], as the Import tab of upstream does. `import_link` is
    /// the build site link of the input; a save writes it as `importLink`. An import to the active
    /// build keeps its saved name, so that a save replaces its file, and leaves it unsaved.
    ///
    /// # Errors
    ///
    /// Returns an error if the input cannot be imported or calculated, or if the target is the
    /// active build and it has no saved file. The active build stays unchanged in that case.
    pub fn import_build_to(
        &mut self,
        input: &str,
        target: ImportTarget,
        import_link: Option<&str>,
    ) -> Result<BuildImport, AppError> {
        let saved_name = match target {
            ImportTarget::Active => Some(self.build_name.clone().ok_or_else(|| {
                AppError::InvalidInput("the build has no saved file to import to".to_owned())
            })?),
            ImportTarget::New => None,
        };
        let mut doc = import_build_input(input)?;
        if let Some(link) = import_link {
            set_import_link(&mut doc, link);
        }
        let import = self.import_document(doc)?;
        if saved_name.is_some() {
            self.build_name = saved_name;
            self.history.clear_clean();
        }
        Ok(import)
    }

    fn import_document(&mut self, mut doc: BuildDocument) -> Result<BuildImport, AppError> {
        let output = self
            .bundle(doc.game)
            .map(|bundle| settle_imported_build(&mut doc, bundle))
            .transpose()?;
        let summary = BuildSummary::from_document(&doc);
        self.replace_build(doc, summary.clone());
        if let Some(output) = &output {
            self.store_active_output(output);
        }
        Ok(BuildImport { summary, output })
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
    pub fn evaluate_active_build(&self) -> Result<Option<UnifiedCalcOutput>, AppError> {
        let doc = self.active_build_ref()?;
        let Some(bundle) = self.bundle(doc.game) else {
            return Ok(None);
        };
        self.evaluate_cached_output(doc, bundle)
            .map(|output| Some((*output).clone()))
    }

    fn evaluate_cached_output(
        &self,
        doc: &BuildDocument,
        bundle: &GameBundle,
    ) -> Result<Arc<UnifiedCalcOutput>, AppError> {
        if let Some(output) = self.cached_active_output_arc() {
            return Ok(output);
        }
        let output = Arc::new(evaluate_shown_build(doc, bundle)?);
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
    ) -> Result<crate::CalcsView, AppError> {
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        crate::evaluate::check_target(doc, bundle, target)?;
        let key = (self.build_generation, self.revision, target.clone());
        let cached = self
            .calcs_calculations
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key, 0);
        let calculation = if let Some(calculation) = cached {
            calculation
        } else {
            let calculation = Arc::new(crate::evaluate::Calculation::run(doc, bundle, target)?);
            self.calcs_calculations
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .put(key, &[Some(Arc::clone(&calculation))]);
            calculation
        };
        Ok(calculation.view(doc, bundle, target, cell))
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

    /// Returns the current application status snapshot.
    #[must_use]
    pub fn status(&self) -> AppStatus {
        let loaded_games = [Game::Poe1, Game::Poe2]
            .into_iter()
            .filter(|&game| self.bundle(game).is_some())
            .collect();
        AppStatus {
            active_game: self.active_game,
            poe1: self.poe1.info(),
            poe2: self.poe2.info(),
            loaded_games,
            active_build: self.build.as_ref().map(|(_, summary)| summary.clone()),
        }
    }
}
