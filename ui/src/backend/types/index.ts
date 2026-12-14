// The types of the IPC contract, shared by the client and its mock.
/* oxlint-disable eslint/max-lines */

import type {
  AddGemInput,
  GemOption,
  GemOptions,
  GemRankingResult,
  RankGemsInput,
  SkillChoices,
  SkillGroupView,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "./gems";
import type {
  AllocMode,
  AllocationCounts,
  ClusterGraphView,
  NodeOverrideView,
  PassiveAttribute,
  PassiveTreeAnnotations,
  TreeGraphView,
  TreeVersions,
} from "./tree";
import type {
  BaseItemOption,
  BuildItemView,
  CharacterRuneSlot,
  ItemCardContent,
  ItemCraftPatch,
  ItemView,
  JewelItemView,
  RareItemOption,
  RuneOption,
  TreeJewelSocketView,
  UniqueItemOption,
  VariantSlot,
} from "./items";
import type {
  CalcsInspectView,
  CalcsSkillTarget,
  CellBreakdown,
  FullDpsSkillRow,
  SidebarView,
  StatBreakdown,
} from "./calcs";
import type { ClusterJewelAffixPool, ClusterJewelCatalog, ClusterJewelCraftSpec } from "./affixes";
import type {
  ComparedItem,
  ItemComparison,
  ItemDiffPreview,
  LoadoutEdit,
  LoadoutSelection,
  NamedLoadout,
  NodeDiffPreview,
  NonFiniteKind,
  StatDelta,
  TreeSpecDiff,
} from "./compare";
import type {
  ConfigScalar,
  ConfigSection,
  ConfigValue,
  ConfigView,
  CustomModBlockView,
  ModBrowserEntry,
  PartyView,
} from "./config";
import type { ImportBuild, SavedViewState } from "./build-files";
import type { GameAssetManifest } from "./assets";
import type { TopicCommands } from "./commands";

/** Supported Path of Exile game variants. */
type Game = "poe1" | "poe2";

/** Static metadata for a game engine target. */
interface GameInfo {
  readonly game: Game;
  readonly target_tree_version: string;
  readonly upstream_repo: string;
}

/** Identifying metadata of an imported build. */
interface BuildSummary {
  readonly game: Game;
  readonly class_name: string | null;
  readonly ascend_class_name: string | null;
  readonly level: number;
  readonly target_version: string | null;
}

/** Snapshot of unified application state. */
interface AppStatus {
  readonly active_game: Game;
  /** Desktop application version reported by the backend. */
  readonly app_version: string;
  readonly poe1: GameInfo;
  readonly poe2: GameInfo;
  readonly loaded_games: readonly Game[];
  readonly active_build: BuildSummary | null;
  /** The data directory that an earlier launch loaded successfully, if any. */
  readonly poe1_data_dir: string | null;
  readonly poe2_data_dir: string | null;
  /** Data directories that did not load at startup. */
  readonly restore_errors: readonly RestoreError[];
  /** Why the build of the last launch did not open. `null` when it opened or there was none. */
  readonly last_build_error: string | null;
}

/** Game data that did not load at startup. */
interface RestoreError {
  readonly game: Game;
  /** The directory of the data. `null` when the app cannot find its bundled data. */
  readonly dir: string | null;
  readonly message: string;
}

/** Numeric stats. Non-finite values arrive as `null`, as JSON has no form for them. */
type StatMap = Readonly<Record<string, number | null>>;

/** The active build as PoB XML and as a share code. */
interface ExportedBuild {
  readonly xml: string;
  readonly share_code: string;
}

/** Which set collection a set-management operation targets. */
type SetKind = "config_set" | "item_set" | "skill_set" | "tree_spec";

/** One selectable tree spec, item set, skill set, or config set. */
interface NamedSetSummary {
  /** Set ID. For tree specs, the 1-based position. */
  readonly id: number;
  readonly title: string;
}

/** One passive tree spec, as upstream `TreeTab:GetSpecList` lists it. */
interface TreeSpecSummary extends NamedSetSummary {
  /**
   * Display of the tree version when the spec does not use the target tree. Upstream shows it
   * before the title as `[version] `. `null` for the target tree or without game data.
   */
  readonly older_version: string | null;
}

/** One selectable item set of a build, with its equipped slot lines for tooltips. */
interface ItemSetSummary extends NamedSetSummary {
  readonly slots: readonly string[];
}

/** Everything the UI shows about the active build. */
interface BuildView {
  readonly game: Game;
  readonly class_name: string | null;
  readonly ascend_class_name: string | null;
  /** `PoE` 1 bloodline ID of the active tree spec. `0` for none. */
  readonly secondary_ascendancy: number;
  /** Classes that the user can select without the loss of allocated nodes. */
  readonly connected_classes: readonly string[];
  readonly level: number;
  /** Whether the level follows the allocated points. */
  readonly level_auto: boolean;
  readonly bandit: string | null;
  /** Major pantheon god ID. `null` or `"None"` when none is chosen. `PoE` 1 only. */
  readonly pantheon_major: string | null;
  /** Minor pantheon god ID. `null` or `"None"` when none is chosen. `PoE` 1 only. */
  readonly pantheon_minor: string | null;
  readonly main_socket_group: number;
  readonly evaluated: boolean;
  /** Whether a save exports the buffs of the build for party members ("Export Support"). */
  readonly export_party: boolean;
  /** The view state that a save writes. */
  readonly view_state: SavedViewState;
  readonly warnings: readonly string[];
  readonly stats: StatMap;
  /** Stats that are `NaN` or infinite, with their kind. They are not in `stats`. */
  readonly non_finite_stats: Readonly<Record<string, NonFiniteKind>>;
  readonly flags: Readonly<Record<string, boolean>>;
  readonly strings: Readonly<Record<string, string>>;
  /** Calculated output stat keys that support modifier breakdowns for this game. */
  readonly supported_breakdown_stats: readonly string[];
  /** Rows of the stat sidebar. */
  readonly sidebar: SidebarView;
  /** Contributions of the skills included in Full DPS. */
  readonly full_dps_skills: readonly FullDpsSkillRow[];
  /** Choices of the main skill. `null` when no gem grants it or there is no game data. */
  readonly skill_choices: SkillChoices | null;
  /** Minion types of the spectres of the build. */
  readonly spectres: readonly string[];
  /** Minion types of the tamed beasts of the build. PoE 2 only. */
  readonly beast_companions: readonly string[];
  readonly skills: readonly SkillGroupView[];
  /** The Gem Options of the Skills tab. */
  readonly gem_options: GemOptions;
  readonly items: readonly ItemView[];
  /** All items in the build (equipped and unequipped), in build order. */
  readonly all_items: readonly BuildItemView[];
  /** Computed content of the card of each item, by item ID. */
  readonly item_cards: Readonly<Record<string, ItemCardContent>>;
  /** Rune slots of the character. Empty when the build has none. */
  readonly equipment_slots: readonly string[];
  readonly character_runes: readonly CharacterRuneSlot[];
  readonly config: readonly ConfigView[];
  /** Numbers that empty config fields stand for, for example from the boss preset. */
  readonly config_placeholders: readonly ConfigView[];
  /** Ids of the config options that the build uses. */
  readonly visible_config_options: readonly string[];
  /** Sources outside each checkbox that already grant all its conditions, by option ID. */
  readonly config_condition_sources: Readonly<Record<string, readonly string[]>>;
  readonly custom_mod_blocks: readonly CustomModBlockView[];
  readonly notes: string;
  /** The setting of the build planner files that the build keeps. */
  readonly build_planner: {
    /** Whether an item slot without a note gets generated text in a build planner file. */
    readonly generated_item_text: boolean;
  };
  /** The Party tab. */
  readonly party: PartyView;
  readonly allocated_nodes: readonly number[];
  readonly allocation_counts: AllocationCounts;
  readonly mastery_effects: Readonly<Record<string, number>>;
  /** Nodes of the active tree spec that show a choice of the user instead of their own text. */
  readonly node_overrides: readonly NodeOverrideView[];
  /** Author notes of nodes of the active tree spec, by node ID. Empty for `PoE` 1. */
  readonly node_notes: Readonly<Record<string, string>>;
  /** The attribute that newly allocated `PoE` 2 attribute nodes give. */
  readonly path_attribute: PassiveAttribute;
  /** Nodes allocated for each weapon set (`[set1, set2, set3]`) of the active spec (`PoE` 2). */
  readonly weapon_set_nodes: readonly [readonly number[], readonly number[], readonly number[]];
  /** Allocated jewel sockets of the active tree spec, sorted by node ID. */
  readonly jewel_sockets: readonly TreeJewelSocketView[];
  /** Jewel items of the build. */
  readonly jewel_items: readonly JewelItemView[];
  /** Positioned cluster jewel nodes and edges for `PoE` 1 builds (empty for `PoE` 2). */
  readonly cluster_graph: ClusterGraphView;
  readonly tree_annotations: PassiveTreeAnnotations;
  readonly tree_specs: readonly TreeSpecSummary[];
  /** 1-based position of the active tree spec. */
  readonly active_spec: number;
  readonly item_sets: readonly ItemSetSummary[];
  readonly active_item_set: number;
  /** Active weapon set of the active item set (`1`, `2`, or `3`). */
  readonly weapon_set: number;
  /** Number of weapon sets available (`2`, or `3` in `PoE` 2 with `AdditionalWeaponSet`). */
  readonly weapon_set_count: number;
  readonly skill_sets: readonly NamedSetSummary[];
  readonly active_skill_set: number;
  readonly config_sets: readonly NamedSetSummary[];
  readonly loadouts: readonly NamedLoadout[];
  readonly active_config_set: number;
  readonly active_build_name: string | null;
  readonly can_undo: boolean;
  readonly can_redo: boolean;
  readonly is_dirty: boolean;
  /** Passive tree version of the active spec. A change means the tree graph must reload. */
  readonly tree_version: string | null;
  /** The tree versions of the version drop-down. `null` without game data. */
  readonly tree_versions: TreeVersions | null;
}

/** Result of `import_build`. */
interface BuildImportSummary {
  readonly game: Game;
  readonly class_name: string | null;
  readonly ascend_class_name: string | null;
  readonly level: number;
  readonly evaluated: boolean;
  readonly stats: StatMap;
  readonly warnings: readonly string[];
}

/** Parameters for `duplicateSet`. */
interface DuplicateSetInput {
  readonly kind: SetKind;
  readonly setId: number;
  readonly title: string | null;
  readonly activate: boolean;
}

/** Request for a native OS directory or XML file picker dialog. */
interface PickRequest {
  readonly kind: "directory" | "open-xml" | "save-xml";
  readonly title: string;
}

/** Typed client for the Tauri commands. */
interface IpcClient extends TopicCommands {
  /** `true` for the in-memory demo backend, which does not run the Rust engine. */
  readonly isMock: boolean;
  getAppStatus: () => Promise<AppStatus>;
  switchGame: (game: Game) => Promise<AppStatus>;
  importBuild: ImportBuild;
  loadGameData: (game: Game, dir: string) => Promise<AppStatus>;
  getBuildView: () => Promise<BuildView | undefined>;
  /**
   * Modifier breakdown for one calculated output stat, or `undefined` when unavailable. A
   * `target` calculates the stat with another main skill without changing the build.
   */
  getStatBreakdown: (stat: string, target?: CalcsSkillTarget) => Promise<StatBreakdown | undefined>;
  /**
   * The breakdown that the sidebar shows for the stat with the breakdown `key`: that of its Calcs
   * cell. `undefined` when the build has none.
   */
  getSidebarBreakdown: (key: string) => Promise<CellBreakdown | undefined>;
  /** Calculates the build with the main skill of `target` without changing the build. */
  inspectCalcs: (target: CalcsSkillTarget, cell?: string) => Promise<CalcsInspectView>;
  getTreeViewportData: (game: Game) => Promise<TreeGraphView | undefined>;
  /** Visual asset manifest for `game`, or `undefined` when unloaded or absent. */
  getGameAssetManifest: (game: Game) => Promise<GameAssetManifest | undefined>;
  /** The visible base items of the game, sorted by type, required level, and name. */
  listBaseItems: (game: Game) => Promise<readonly BaseItemOption[]>;
  /** The unique items of the game, sorted by name. Empty when its data is not loaded. */
  /** Lists the templates of rare items of a game. */
  listRares: (game: Game) => Promise<readonly RareItemOption[]>;
  listUniques: (game: Game) => Promise<readonly UniqueItemOption[]>;
  /** The best change of `stat` for each item text, in each slot that it fits or only in `slot`. */
  rankItems: (
    stat: string,
    texts: readonly string[],
    slot: string | null,
  ) => Promise<readonly (number | null)[]>;
  /** The `PoE` 2 runes and soul cores, sorted by name. Empty for `PoE` 1 or unloaded data. */
  /** Lists the config options of a game. The list is empty when no data is loaded. */
  listConfigOptions: (game: Game) => Promise<readonly ConfigSection[]>;
  /** Lists the supported modifiers of a game for the Mod Browser popup. */
  listModBrowserEntries: (game: Game) => Promise<readonly ModBrowserEntry[]>;
  /** Checks whether the mod parser of `game` understands each custom modifier line. */
  checkCustomModLines: (game: Game, lines: readonly string[]) => Promise<readonly boolean[]>;
  /** The stat change of setting a config checkbox or list entry, without a change to the build. */
  previewConfigValue: (id: string, value: ConfigScalar) => Promise<readonly StatDelta[]>;
  /** The stat change of toggling the custom modifier block at `index` to `enabled`. */
  previewCustomModBlock: (index: number, enabled: boolean) => Promise<readonly StatDelta[]>;
  listRunes: (game: Game) => Promise<readonly RuneOption[]>;
  /** The gems of the game, sorted by name. Empty when its data is not loaded. */
  listGems: (game: Game) => Promise<readonly GemOption[]>;
  /** The edit commands return the updated build view, calculated again. */
  togglePassiveNode: (nodeId: number, weaponSet: AllocMode) => Promise<BuildView>;
  /** Unallocates all nodes except the class starts in one undoable edit. */
  resetTree: () => Promise<BuildView>;
  previewNodeToggle: (nodeId: number, weaponSet: AllocMode) => Promise<NodeDiffPreview>;
  /** Allocates all nodes in the active spec. Allocated nodes stay. */
  allocatePassiveNodes: (nodeIds: readonly number[], weaponSet: AllocMode) => Promise<BuildView>;
  /** Sets or clears the active mastery effect of an allocated mastery node. */
  setMasteryEffect: (nodeId: number, effectId: number | null) => Promise<BuildView>;
  /** Non-mutating stat preview for selecting a mastery effect on an allocated mastery node. */
  previewMasteryEffect: (nodeId: number, effectId: number) => Promise<NodeDiffPreview>;
  /** Sockets a jewel item into an allocated jewel socket, or empties the socket with `null`. */
  setTreeJewel: (nodeId: number, itemId: number | null) => Promise<BuildView>;
  /** The combined stat change of allocating all nodes. The last ID is the target. */
  previewNodesAllocation: (
    nodeIds: readonly number[],
    weaponSet: AllocMode,
  ) => Promise<NodeDiffPreview>;
  /** Encodes the active passive tree spec into an official passive skill tree URL. */
  exportActiveTreeUrl: () => Promise<string>;
  /** Adds a tree spec from an official passive skill tree URL and makes it the active one. */
  importTreeUrl: (url: string, title: string) => Promise<BuildView>;
  /** Compares two passive tree specs of the active build by 1-based position. */
  compareTreeSpecs: (baseSpecIndex: number, targetSpecIndex: number) => Promise<TreeSpecDiff>;
  /** The stat change of adding each compatible support gem to a skill group. */
  rankGems: (input: RankGemsInput) => Promise<GemRankingResult>;
  /** Replaces the active build with a clean level 1 build of the game. */
  newBuild: (game: Game) => Promise<BuildView>;
  setMainSocketGroup: (mainSocketGroup: number) => Promise<BuildView>;
  /** Selects the active tree spec by its 1-based position. */
  setActiveSpec: (specIndex: number) => Promise<BuildView>;
  setActiveItemSet: (setId: number) => Promise<BuildView>;
  /** Selects the active weapon set (`1`, `2`, or `3` in `PoE` 2) of the active item set. */
  setWeaponSet: (weaponSet: number) => Promise<BuildView>;
  setActiveSkillSet: (setId: number) => Promise<BuildView>;
  setActiveConfigSet: (setId: number) => Promise<BuildView>;
  /** Selects the tree spec and item, skill, and config sets in one undoable edit. */
  switchLoadout: (selection: LoadoutSelection) => Promise<BuildView>;
  /** Creates, renames, copies, customizes, deletes, or reorders a loadout in one undoable edit. */
  editLoadout: (edit: LoadoutEdit) => Promise<BuildView>;
  createSet: (kind: SetKind, title: string | null, activate: boolean) => Promise<BuildView>;
  duplicateSet: (input: DuplicateSetInput) => Promise<BuildView>;
  renameSet: (kind: SetKind, setId: number, title: string) => Promise<BuildView>;
  deleteSet: (kind: SetKind, setId: number) => Promise<BuildView>;
  /** Moves a tree spec or set between two 1-based positions. The active one stays active. */
  moveSet: (kind: SetKind, from: number, to: number) => Promise<BuildView>;
  equipCustomItem: (slot: string, rawText: string) => Promise<BuildView>;
  updateItemText: (slot: string, rawText: string) => Promise<BuildView>;
  unequipSlot: (slot: string) => Promise<BuildView>;
  /** Stat changes of an item in each place that it fits, or only in `slot`. */
  compareItem: (item: ComparedItem, slot: string | null) => Promise<readonly ItemComparison[]>;
  /** Computed card content of item text. */
  itemCard: (rawText: string) => Promise<ItemCardContent>;
  /** Non-mutating headline stat diff preview for equipping `rawText` into `slot`. */
  previewEquipItem: (slot: string, rawText: string) => Promise<ItemDiffPreview>;
  /** Non-mutating headline stat diff preview for updating the equipped item in `slot` in place. */
  previewUpdateItemText: (slot: string, rawText: string) => Promise<ItemDiffPreview>;
  /** Adds an unequipped item or tree jewel to the build item pool. */
  addItem: (rawText: string) => Promise<BuildView>;
  /** Updates the raw text of any build item by ID in place. */
  updateItemById: (itemId: number, rawText: string) => Promise<BuildView>;
  /** Deletes a build item by ID, clearing any slot or jewel socket references. */
  deleteItem: (itemId: number) => Promise<BuildView>;
  deleteItems: (itemIds: readonly number[]) => Promise<BuildView>;
  /** Sockets a `PoE` 2 rune into `socketIndex` of `itemId`, or clears the socket with `null`. */
  setItemRune: (itemId: number, socketIndex: number, runeName: string | null) => Promise<BuildView>;
  /** Puts a rune in a rune slot of the character, or empties the slot with `null`. */
  setCharacterRune: (slot: string, runeName: string | null) => Promise<BuildView>;
  /** Sets the primary variant selection (1-based ID) of `itemId`. */
  setItemVariant: (itemId: number, variant: number) => Promise<BuildView>;
  /** Sets a primary, alternate (1..5), or `PoE` 2 base variant selection of `itemId`. */
  setItemVariantSlot: (itemId: number, slot: VariantSlot, variantId: number) => Promise<BuildView>;
  /** Sets the roll value in `[0, 1]` for active rollable modifier `lineId` of `itemId`. */
  setItemModRange: (itemId: number, lineId: number, value: number) => Promise<BuildView>;
  /** Applies a structured crafting patch to an equipped or pool item by ID. */
  updateItemCraft: (itemId: number, patch: ItemCraftPatch) => Promise<BuildView>;
  /** Returns the `PoE` 1 cluster jewel sizes, node ranges, and enchantment skills catalog. */
  clusterJewelCatalog: () => Promise<ClusterJewelCatalog>;
  /** Returns rollable notables and small-passive prefix/suffix groups for a cluster jewel skill. */
  clusterJewelAffixes: (baseName: string, skillId: string) => Promise<ClusterJewelAffixPool>;
  /** Crafts a `PoE` 1 cluster jewel into the item pool and optionally sockets it into the tree. */
  craftClusterJewel: (spec: ClusterJewelCraftSpec) => Promise<BuildView>;
  /** Equips an existing pool item into `slot` of the active item set. */
  equipPoolItem: (itemId: number, slot: string) => Promise<BuildView>;
  /** Duplicates an item in the build as a new unequipped pool item. */
  duplicatePoolItem: (itemId: number) => Promise<BuildView>;
  addSkillGroup: (label: string | null, slot: string | null) => Promise<BuildView>;
  removeSkillGroup: (groupIndex: number) => Promise<BuildView>;
  addGem: (input: AddGemInput) => Promise<BuildView>;
  removeGem: (groupIndex: number, gemIndex: number) => Promise<BuildView>;
  updateGem: (input: UpdateGemInput) => Promise<BuildView>;
  updateSkillGroup: (input: UpdateSkillGroupInput) => Promise<BuildView>;
  /** Selects the 1-based skill part of a multi-part skill gem. */
  setGemSkillPart: (groupIndex: number, gemIndex: number, skillPart: number) => Promise<BuildView>;
  setSkillGroupFullDps: (groupIndex: number, includeInFullDps: boolean) => Promise<BuildView>;
  /** Sets or clears (`null`) the imbued support of a slotted PoE 1 skill group. */
  setImbuedSupport: (groupIndex: number, imbuedSupport: string | null) => Promise<BuildView>;
  toggleSkillGroup: (groupIndex: number) => Promise<BuildView>;
  toggleGem: (groupIndex: number, gemIndex: number) => Promise<BuildView>;
  toggleFlask: (slot: string) => Promise<BuildView>;
  setConfigInput: (name: string, value: ConfigValue) => Promise<BuildView>;
  removeConfigInput: (name: string) => Promise<BuildView>;
  setCustomModBlocks: (blocks: readonly CustomModBlockView[]) => Promise<BuildView>;
  updateNotes: (notes: string) => Promise<BuildView>;
  exportBuild: () => Promise<ExportedBuild>;
  /** Restores the build from before the last edit. */
  undoBuild: () => Promise<BuildView>;
  /** Applies the last undone edit again. */
  redoBuild: () => Promise<BuildView>;
}

export type {
  AppStatus,
  BuildImportSummary,
  BuildSummary,
  BuildView,
  DuplicateSetInput,
  ExportedBuild,
  Game,
  GameInfo,
  IpcClient,
  ItemSetSummary,
  NamedSetSummary,
  TreeSpecSummary,
  PickRequest,
  RestoreError,
  SetKind,
  StatMap,
};
export type {
  BuildDiff,
  BuildStatDelta,
  ComparedItem,
  ItemComparison,
  ItemDiffPreview,
  NodeDiffPreview,
  NonFiniteKind,
  StatDelta,
  StatNumber,
  ConfigInputDiff,
  DiffKind,
  GemDiff,
  ItemDiffSummary,
  ItemSlotDiff,
  LoadoutEdit,
  LoadoutSelection,
  MasteryChange,
  NamedLoadout,
  SkillGroupDiff,
  TreeSpecDiff,
  WeaponSetDiff,
} from "./compare";
export type {
  CompareCommands,
  ComparedBuilds,
  ComparedEdit,
  ComparedItemPlace,
  ComparePowerCategories,
  ComparePowerCategory,
  ComparePowerReport,
  ComparePowerRow,
} from "./compare/compare-tab";
export type {
  BreakdownCellTooltip,
  BreakdownCellView,
  BreakdownComponent,
  BreakdownEntry,
  BreakdownModType,
  BreakdownTableView,
  BreakdownUnit,
  BreakdownView,
  CalcCellView,
  CalcMode,
  CalcRowView,
  CalcSectionView,
  CalcSubSectionView,
  CalcsInspectView,
  CalcsSkillTarget,
  CellBreakdown,
  CellBreakdownPart,
  FullDpsSkillRow,
  StatBreakdown,
  TextSpan,
} from "./calcs";
export type { ConfigValue, CustomModBlockView, ModBrowserEntry, PartyEdit } from "./config";
export type {
  AddGemInput,
  GemColor,
  GemOption,
  GemView,
  RankGemsInput,
  GemRankEntry,
  GemRankStat,
  GemRankingResult,
  GroupGemStates,
  OptimiseSockets,
  SkillGroupView,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "./gems";
export type {
  AltVariantControl,
  BaseItemOption,
  BuildItemView,
  CharacterRuneOption,
  CharacterRuneSlot,
  ItemCardContent,
  ItemCardLine,
  ItemControlsMeta,
  ItemCraftPatch,
  ItemCraftState,
  ItemRollableMod,
  ItemView,
  FoulbornMod,
  ItemClusterState,
  JewelItemView,
  ModLineTag,
  RareItemOption,
  RuneOption,
  RuneSlotOption,
  TaggedModLine,
  TreeJewelSocketView,
  UniqueItemOption,
  VariantOption,
  VariantSlot,
} from "./items";
export type {
  BuildFileCommands,
  BuildInputKind,
  BuildLink,
  ImportTarget,
  SavedBuildEntry,
  SavedBuildList,
  SavedKind,
  SavedTreeView,
  SavedViewState,
  SharedItem,
  SharedItemCommands,
  ViewStateChange,
  ViewStateChanged,
} from "./build-files";
export type { ClassChangeInput, SetBuildHeaderInput, SetCharacterChoicesInput } from "./character";
export type { ExtraTreeImage, GameAssetManifest, SpriteRect } from "./assets";
export type { MonsterLibrary, SkillChoices, SkillChoicesUpdate } from "./skill-choices";
export type {
  AllocationCounts,
  AllocMode,
  AttributeOptionView,
  AnointRankEntry,
  AnointRankResult,
  AscendancyView,
  ClusterGraphView,
  ClusterNotablePower,
  MasteryEffectView,
  NodeOverrideView,
  NodeVariantInput,
  NodeVariantView,
  NodePowerEntry,
  NodePowerRequest,
  NodePowerResult,
  PassiveAttribute,
  PowerMetric,
  PowerStat,
  RankAnointsInput,
  TattooView,
  TreeArcView,
  TreeClassBackgroundView,
  TreeGraphView,
  TreeGroupBackgroundView,
  TreeNodeKind,
  TreeNodeView,
  TreeVersionOption,
  TreeVersions,
  VariantRequirement,
  WeaponSetCounts,
} from "./tree";
export type {
  AffixGroupOption,
  AffixQuery,
  AffixSource,
  AffixTierOption,
  AffixType,
  ApplyAffixRequest,
  ClusterJewelAffixPool,
  ClusterJewelCatalog,
  ClusterJewelCraftSpec,
  ClusterJewelDef,
  ClusterJewelNotableOption,
  ClusterJewelSkillDef,
  ItemAffixPool,
  ItemAffixPreviews,
} from "./affixes";
export type {
  ApplyTimelessSeedRequest,
  SavedTimelessFinder,
  TimelessConquerorOption,
  TimelessFinderCatalog,
  TimelessJewelTypeOption,
  TimelessMatchedNode,
  TimelessModFilter,
  TimelessModOption,
  TimelessSeedMatch,
  TimelessSeedSearchRequest,
  TimelessSeedSearchResult,
  TimelessSocketOption,
} from "./timeless";
