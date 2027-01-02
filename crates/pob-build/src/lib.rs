//! The game-neutral build facade: one build in either game, import and export, undo, passive tree
//! edits, node power, and summary views.

pub mod atlas;
mod build_error;
mod build_state;
mod element;
mod evaluate;
mod export;
mod game_data;
mod import;
mod saved_builds;

pub use build_error::BuildError;
pub use build_state::SharedItemSet;
pub use build_state::trade;
pub use build_state::{
    ActiveSkillOption, AddImplicitRequest, AffixGroupOption, AffixQuery, AffixSlotPatch,
    AffixTierOption, AltVariantControl, AnointPatch, AnointRankEntry, AnointRankResult,
    AnointRankingBatch, AnointRankingSnapshot, ApplyAffixRequest, ApplyTimelessSeedRequest,
    AscendancyOption, BaseAffixes, BaseItemOption, BuildImport, BuildPreview, BuildState,
    CardCharacter, CatalystOption, CharacterRuneOption, CharacterRuneSlot, ClassChange,
    ClassOption, ClassPick, ClusterNotablePlace, ClusterNotablePosition, ClusterNotablePower,
    ClusterPatch, ClusterSkillOption, ClusterState, ComparePowerCategories, ComparePowerCategory,
    ComparePowerReport, ComparePowerRow, ComparePowerSnapshot, ComparedBuildList, ComparedBuildRow,
    ComparedItem, ComparedItemPlace, ConfigChoiceView, ConfigHeadingView, ConfigOptionView,
    ConfigSectionView, CorruptItemRequest, CorruptModOption, CorruptMode, CorruptRollRangeEdit,
    CorruptRollRangeLine, CorruptSourceOptions, CrucibleNode, CrucibleOption, CustomModifierInput,
    DEFAULT_AFFIX_GROUP_LIMIT, DISPLAY_ITEM_ID, DisplayItem, EnchantmentSkillGroup,
    EnchantmentSourceEntry, EquippedSlot, FoulbornMod, FoulbornPatch, GemCorruption, GemLineStyle,
    GemMinion, GemOption, GemPaste, GemPick, GemQualityEffects, GemRankEntry, GemRankStat,
    GemRankingBatch, GemRankingResult, GemRankingSnapshot, GemTextColor, GemTextSpan, GemTooltip,
    GemTooltipLine, GemUpdate, GroupSockets, GroupSource, ImplicitGroupOption, ImplicitModOption,
    ImplicitSourceId, ImplicitSourceOptions, ItemAffixPool, ItemAffixPreviews, ItemAffixSlot,
    ItemChange, ItemComparison, ItemComparisonSnapshot, ItemControlsMeta, ItemCorruptOptions,
    ItemCraftPatch, ItemCraftState, ItemEnchantmentCatalog, ItemImplicitOptions, ItemRanking,
    ItemRankingSnapshot, ItemReader, ItemRollableMod, ItemSockets, KeptBuild, LoadoutEdit,
    LoadoutSelection, ModBrowserEntry, MonsterLevelBase, MonsterLibrary, MonsterLibraryCatalog,
    MonsterOption, NamedLoadout, NodePowerEntry, NodePowerRequest, NodePowerResult,
    NodePowerSnapshot, OptimizeSockets, PREVIEW_QUALITY, PassiveAttribute, PassiveRule, PatchField,
    PowerMetric, PowerStat, RankingPlace, RareItemOption, RuneOption, RuneSlotOption, SaveSnapshot,
    SessionStatus, SetKind, SkillChoicesUpdate, SkillEditPreview, SkillGroupPaste,
    SkillGroupUpdate, SkillQuality, SocketLimits, SpecRefund, SpecSwitch, StatSetLevelStats,
    SupportGain, SupportGainSnapshot, TaggedModLine, TimelessConquerorOption,
    TimelessFallbackSnapshot, TimelessFallbackWeightsRequest, TimelessFinderCatalog,
    TimelessJewelTypeOption, TimelessMatchedNode, TimelessModFilter, TimelessModOption,
    TimelessNodeOption, TimelessSeedApplied, TimelessSeedMatch, TimelessSeedSearchRequest,
    TimelessSeedSearchResult, TimelessSeedSearchSnapshot, TimelessSocketOption, TreeSpecRow,
    TreeSpecTooltip, TreeVersionOption, TreeVersions, UniqueItemOption, VariantSlot,
    accepts_tattoos, anoint_notable_matches, anoint_ranking_workers, anoint_search, base_affixes,
    base_crucible_mods, base_enchantments, belt_allows_any_flask_slot, character_rune_slots,
    charm_slot_warning, check_custom_mod_lines, class_options, cluster_subgraphs,
    compatible_build_item_slots, compatible_item_slots, drop_disconnected_nodes, equip_slots,
    equipment_slots, families_overlap, find_class, first_equipped_slots, gem_error, gem_is_support,
    gem_quality_effects, gem_ranking_workers, gem_skill, gem_spec_base_id, gem_spec_color,
    gem_spec_uncut_support_level, gem_supports, gem_tooltip, group_active_skill_options,
    group_display_label, group_sockets, group_source, is_attribute_node, is_bandit, is_granted_gem,
    is_jewel_text, is_toggleable_consumable_slot, item_controls_meta, item_craft_state,
    item_craft_state_with_data, loadout_spec_info, named_loadouts, node_power_workers,
    node_tattoos, older_tree_version, optimize_sockets_states, rank_anoints, selected_class,
    set_display_title, shown_name, skill_cost, skill_level_stat_series, skill_reservation,
    source_affixes, timeless_conqueror, tree_versions, vaal_gem_skills,
};
pub use evaluate::{
    AllocationCounts, BreakdownCellTooltip, BreakdownCellView, BreakdownColumnView,
    BreakdownTableView, BreakdownView, CalcCellView, CalcRowView, CalcSectionView,
    CalcSubSectionView, CalcsSide, CalcsSkillTarget, CalcsView, CancelToken, CellBreakdownPart,
    CellBreakdownView, FixedWeaponSets, GroupSpiritReservation, GroupWeaponSets, ItemCardContext,
    ItemDiffPreview, Labyrinth, NodeDiffPreview, PlayerProgress, PreviewStatDelta, SidebarBlocks,
    SidebarRow, SidebarView, SkillMessages, TextSpan, UnifiedCalcOutput, WEAPON_SWAP_SETS,
    WeaponSetPointCounts, WorkProgress, active_spec, active_spec_index, allocation_counts,
    calcs_breakdown_differences, calcs_view, evaluate_build, evaluate_shown_build, jewel_radii,
    passive_tree_annotations, sidebar_breakdown, sidebar_view, skill_group_weapon_sets,
    weapon_set_count,
};
pub use export::{
    BuildPlannerFile, BuildPlannerLoadout, BuildPlannerSets, BuildPlannerText, PlannerNote,
    PlannerNoteTarget, build_planner_default_dir, build_planner_file,
    build_planner_generated_item_text, build_planner_loadout_files, build_planner_loadout_path,
    build_planner_loadouts, build_planner_path, export_xml,
};
pub use game_data::{GameData, GameModParser, PassiveTrees};
pub use import::{
    BuildInput, BuildInputKind, BuildLink, BuildLinkSource, BuildSummary, ImportWarning,
    MobalyticsPage, OldVersion, build_input_game, check_build_input, convert_legacy_formats,
    find_build_link, import_build_input, is_build_site_url, settle_imported_build,
};
pub use pob_core::SkillState;
pub use pob_core::breakdown::{
    BreakdownComponent, BreakdownEntry, BreakdownUnit, FullDpsSkillRow, StatBreakdown,
};
pub use pob_core::compare::{
    BuildDiff, ConfigInputDiff, DiffKind, GemDiff, ItemDiffSummary, ItemSlotDiff, MasteryChange,
    SkillGroupDiff, TreeSpecDiff, WeaponSetDiff, compare_builds, compare_tree_specs,
};
pub use pob_core::item::variant::VariantOption;
pub use pob_core::skills::choices::{MinionChoices, MinionOption, MinionSource, SkillChoices};
pub use pob_core::skills::gem_state::{
    ActiveSkillEffects, GemBonus, GemBonusSource, GemState, GroupGemStates, InactiveGem,
    SkillEffect,
};
pub use pob_core::tree_annotations::{
    AnointedNode, JewelRadiusHighlight, PassiveTreeAnnotations, TimelessNodeAnnotation,
};
pub use pob_core::tree_url::{DecodedTreeUrl, TreeUrlError, decode_tree_url, encode_tree_url};
pub use pob_data_gen::game_data::{
    AffixSource, AffixType, ClusterJewelDef, ClusterJewelSkillDef, ItemAffixDef,
};
pub use pob_poe1::calc::{
    ClusterNode, ClusterSubgraphs, expansion_socket_max_size, is_child_expansion_socket,
};
pub use saved_builds::{
    BUILD_EXTENSION, BuildsImport, DocumentList, DocumentStore, SavedBuildEntry, SavedBuildList,
    SavedDocumentEntry, SavedFolderEntry, SavedKind, SharedItemsStore,
};

#[cfg(test)]
mod tests;
