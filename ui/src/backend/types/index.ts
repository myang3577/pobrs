// The types of the IPC contract, shared by the client and its mock.
/* oxlint-disable eslint/max-lines */

import type {
  AddGemInput,
  GemColor,
  GemCorruption,
  GemOption,
  GroupSource,
  GroupWeaponSets,
  RankSupportGemsInput,
  SkillChoices,
  SkillCommands,
  SupportRankingResult,
  UpdateGemInput,
  UpdateSkillGroupInput,
  VaalSkill,
} from "./gems";
import type {
  AffixQuery,
  ApplyAffixRequest,
  ClusterJewelAffixPool,
  ClusterJewelCatalog,
  ClusterJewelCraftSpec,
  ItemAffixPool,
} from "./affixes";
import type {
  AllocMode,
  AllocationCounts,
  AnointRankResult,
  ClusterGraphView,
  NodeOverrideView,
  NodePowerResult,
  PassiveAttribute,
  PowerStat,
  RankAnointsInput,
  TreeChoiceCommands,
  TreeGraphView,
} from "./tree";
import type {
  BaseItemOption,
  BuildItemView,
  ItemCraftPatch,
  ItemView,
  JewelItemView,
  RankUniquesInput,
  RuneOption,
  TreeJewelSocketView,
  UniqueItemOption,
  UniqueRankingResult,
  VariantSlot,
} from "./items";
import type {
  BreakdownComponent,
  CalcsInspectView,
  CalcsSkillTarget,
  FullDpsSkillRow,
} from "./calcs";
import type { BuildDiff, LoadoutSelection, TreeSpecDiff } from "./compare";
import type { CharacterCommands } from "./character";
import type { GameAssetManifest } from "./assets";
import type { PassiveTreeAnnotations } from "../tree-annotations";
import type { TimelessCommands } from "./timeless";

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
  readonly poe1: GameInfo;
  readonly poe2: GameInfo;
  readonly loaded_games: readonly Game[];
  readonly active_build: BuildSummary | null;
  /** The data directory that an earlier launch loaded successfully, if any. */
  readonly poe1_data_dir: string | null;
  readonly poe2_data_dir: string | null;
  /** Data directories that did not load at startup. */
  readonly restore_errors: readonly RestoreError[];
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

/** The kind of a stat that is not finite. The IPC names it, as JSON has no form for it. */
type NonFiniteKind = "-inf" | "inf" | "nan";

/** Kind of numeric modifier in a stat breakdown, matching Rust `ModType`. */
type BreakdownModType = "BASE" | "FLAG" | "INC" | "LIST" | "MAX" | "MIN" | "MORE" | "OVERRIDE";

/** One evaluated modifier contributor or inherent base value in a stat breakdown. */
interface BreakdownEntry {
  readonly mod_name: string;
  readonly mod_type: BreakdownModType;
  readonly value: number;
  readonly source: string;
  readonly primary: boolean;
}

/** Modifier contributors and calculated totals for one output stat. */
interface StatBreakdown {
  readonly stat_key: string;
  readonly final_value: number;
  readonly base_total: number;
  readonly inc_total: number;
  readonly more_mult: number;
  readonly post_scaling_total: number;
  readonly override_value: number | null;
  readonly entries: readonly BreakdownEntry[];
  /** Inputs and intermediate values of a composite stat formula. */
  readonly components?: readonly BreakdownComponent[];
}

interface GemView {
  readonly name_spec: string;
  readonly level: number | null;
  readonly quality: number | null;
  readonly enabled: boolean;
  readonly count: number;
  /** Selected 1-based skill part of a multi-part skill. `null` selects the first part. */
  readonly skill_part: number | null;
  /** Number of parts of the granted skill. Zero without parts or without loaded game data. */
  readonly part_count: number;
  /** Active mine count (`skillMineCount`). `null` when unset. */
  readonly skill_mine_count: number | null;
  /** Active stage count for multi-stage skills (`skillStageCount`). `null` uses max stages. */
  readonly skill_stage_count: number | null;
  /** Whether the gem is a support gem. */
  readonly is_support: boolean;
  /** Resolved granted skill ID (for example `"ArcPlayer"` in `PoE` 2). */
  readonly skill_id?: string | null | undefined;
  /** Attribute color. Absent without loaded game data or for an item-granted skill. */
  readonly color?: GemColor | undefined;
  /** The skills of a Vaal gem. Empty for other gems. */
  readonly vaal_skills: readonly VaalSkill[];
  /** Corruption of an active PoE 2 gem. `null` for other gems. */
  readonly corruption: GemCorruption | null;
  /** Whether an item or a passive grants the gem, so the user cannot change it. */
  readonly is_granted: boolean;
}

interface SkillGroupView {
  readonly enabled: boolean;
  readonly include_in_full_dps: boolean;
  readonly slot: string | null;
  readonly label: string | null;
  /** Imbued support gem name. Only PoE 1 groups with a slot have one. */
  readonly imbued_support: string | null;
  /** Source of a generated group, for example `Item:10:Name`. Null for user groups. */
  readonly source: string | null;
  /** The item or the passive that grants the group. `null` for user groups. */
  readonly granted_by: GroupSource | null;
  /** Socket-group skill count override (`groupCount`). `null` uses per-gem count. */
  readonly group_count: number | null;
  /** 1-based index of the main active skill in the group. */
  readonly main_active_skill: number;
  /** Ordered display names of enabled active skills in `main_active_skill` index order. */
  readonly active_skills: readonly string[];
  /** Index in `gems` of the gem that grants each entry of `active_skills`. */
  readonly active_skill_gems: readonly number[];
  /** Number of parts of each entry of `active_skills`. */
  readonly active_skill_part_counts: readonly number[];
  readonly gems: readonly GemView[];
  /** Flat Spirit reserved (`PoE` 2 only; `null` for `PoE` 1 or unevaluated builds). */
  readonly spirit_reserved_flat: number | null;
  /** Percent Spirit reserved (`PoE` 2 only; `null` for `PoE` 1 or unevaluated builds). */
  readonly spirit_reserved_percent: number | null;
  /** Whether this group reserves Spirit (`PoE` 2 only; `null` for `PoE` 1 or unevaluated). */
  readonly spirit_reservation_active: boolean | null;
  /** Weapon sets (`PoE` 2 only; `null` for `PoE` 1 or without loaded game data). */
  readonly weapon_sets: GroupWeaponSets | null;
  /**
   * Whether an enabled gem of the group grants an aura, herald, banner, stance, guard, reserving,
   * or Spirit buff skill, from the game data. It does not depend on `enabled`. `false` when the
   * game data is not loaded.
   */
  readonly is_persistent_buff: boolean;
}

type ConfigKind = "bool" | "number" | "text";

interface ConfigView {
  readonly name: string;
  readonly kind: ConfigKind;
  readonly value: string;
}

/** A custom modifier block of the active config set. */
interface CustomModBlockView {
  readonly title: string;
  readonly enabled: boolean;
  readonly text: string;
}

/** A config value sent to `set_config_input`. */
type ConfigValue =
  | { readonly type: "bool"; readonly value: boolean }
  | { readonly type: "number"; readonly value: number }
  | { readonly type: "text"; readonly value: string };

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
  readonly warnings: readonly string[];
  readonly stats: StatMap;
  /** Stats that are `NaN` or infinite, with their kind. They are not in `stats`. */
  readonly non_finite_stats: Readonly<Record<string, NonFiniteKind>>;
  readonly flags: Readonly<Record<string, boolean>>;
  readonly strings: Readonly<Record<string, string>>;
  /** Calculated output stat keys that support modifier breakdowns for this game. */
  readonly supported_breakdown_stats: readonly string[];
  /** Contributions of the skills included in Full DPS. */
  readonly full_dps_skills: readonly FullDpsSkillRow[];
  /** Choices of the main skill. `null` when no gem grants it or there is no game data. */
  readonly skill_choices: SkillChoices | null;
  /** Minion types of the spectres of the build. */
  readonly spectres: readonly string[];
  /** Minion types of the tamed beasts of the build. PoE 2 only. */
  readonly beast_companions: readonly string[];
  readonly skills: readonly SkillGroupView[];
  readonly items: readonly ItemView[];
  /** All items in the build (equipped and unequipped), in build order. */
  readonly all_items: readonly BuildItemView[];
  readonly config: readonly ConfigView[];
  readonly custom_mod_blocks: readonly CustomModBlockView[];
  readonly notes: string;
  readonly allocated_nodes: readonly number[];
  readonly allocation_counts: AllocationCounts;
  readonly mastery_effects: Readonly<Record<string, number>>;
  /** Nodes of the active tree spec that show a choice of the user instead of their own text. */
  readonly node_overrides: readonly NodeOverrideView[];
  /** The attribute that newly allocated `PoE` 2 attribute nodes give. */
  readonly path_attribute: PassiveAttribute;
  /** Nodes allocated for weapon set 1 of the active tree spec. `PoE` 2 only. */
  readonly weapon_set1_nodes: readonly number[];
  /** Nodes allocated for weapon set 2 of the active tree spec. `PoE` 2 only. */
  readonly weapon_set2_nodes: readonly number[];
  /** Allocated jewel sockets of the active tree spec, sorted by node ID. */
  readonly jewel_sockets: readonly TreeJewelSocketView[];
  /** Jewel items of the build. */
  readonly jewel_items: readonly JewelItemView[];
  /** Positioned cluster jewel nodes and edges for `PoE` 1 builds (empty for `PoE` 2). */
  readonly cluster_graph: ClusterGraphView;
  readonly tree_annotations: PassiveTreeAnnotations;
  readonly tree_specs: readonly NamedSetSummary[];
  /** 1-based position of the active tree spec. */
  readonly active_spec: number;
  readonly item_sets: readonly NamedSetSummary[];
  readonly active_item_set: number;
  /** Whether the active item set uses the second (swap) weapon set. */
  readonly use_second_weapon_set: boolean;
  readonly skill_sets: readonly NamedSetSummary[];
  readonly active_skill_set: number;
  readonly config_sets: readonly NamedSetSummary[];
  readonly active_config_set: number;
  readonly active_build_name: string | null;
  readonly can_undo: boolean;
  readonly can_redo: boolean;
  readonly is_dirty: boolean;
  /** Passive tree version of the active spec. A change means the tree graph must reload. */
  readonly tree_version: string | null;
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

/** Stat delta for one headline stat when previewing a passive node toggle. */
interface StatDelta {
  readonly stat: string;
  readonly before: number;
  readonly after: number;
  readonly delta: number;
}

/** Non-mutating stat preview for toggling one passive node. */
interface NodeDiffPreview {
  readonly node_id: number;
  readonly allocated: boolean;
  readonly deltas: readonly StatDelta[];
  readonly removed_nodes: readonly number[];
}

/** Non-mutating stat preview for equipping an item into a slot. */
interface ItemDiffPreview {
  readonly slot: string;
  readonly deltas: readonly StatDelta[];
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
interface IpcClient extends TimelessCommands, SkillCommands, TreeChoiceCommands, CharacterCommands {
  /** `true` for the in-memory demo backend, which does not run the Rust engine. */
  readonly isMock: boolean;
  getAppStatus: () => Promise<AppStatus>;
  switchGame: (game: Game) => Promise<AppStatus>;
  importBuild: (input: string) => Promise<BuildImportSummary>;
  loadGameData: (game: Game, dir: string) => Promise<AppStatus>;
  getBuildView: () => Promise<BuildView | undefined>;
  /**
   * Modifier breakdown for one calculated output stat, or `undefined` when unavailable. A
   * `target` calculates the stat with another main skill without changing the build.
   */
  getStatBreakdown: (stat: string, target?: CalcsSkillTarget) => Promise<StatBreakdown | undefined>;
  /** Calculates the build with the main skill of `target` without changing the build. */
  inspectCalcs: (target: CalcsSkillTarget) => Promise<CalcsInspectView>;
  getTreeViewportData: (game: Game) => Promise<TreeGraphView | undefined>;
  /** Visual asset manifest for `game`, or `undefined` when unloaded or absent. */
  getGameAssetManifest: (game: Game) => Promise<GameAssetManifest | undefined>;
  /** The visible base items of the game, sorted by type, required level, and name. */
  listBaseItems: (game: Game) => Promise<readonly BaseItemOption[]>;
  /** The unique items of the game, sorted by name. Empty when its data is not loaded. */
  listUniques: (game: Game) => Promise<readonly UniqueItemOption[]>;
  /** Ranks catalog uniques by stat impact when equipped in a target slot. */
  rankUniquesForSlot: (input: RankUniquesInput) => Promise<UniqueRankingResult>;
  /** The `PoE` 2 runes and soul cores, sorted by name. Empty for `PoE` 1 or unloaded data. */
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
  /** The stat change of allocating each reachable notable and keystone with its path. */
  computeNodePower: (stat: PowerStat, weaponSet: AllocMode) => Promise<NodePowerResult>;
  /** Ranks eligible direct-notable anoints or instills by stat delta. */
  rankAnoints: (input: RankAnointsInput) => Promise<AnointRankResult>;
  /** Encodes the active passive tree spec into an official passive skill tree URL. */
  exportActiveTreeUrl: () => Promise<string>;
  /** Adds a tree spec from an official passive skill tree URL and makes it the active one. */
  importTreeUrl: (url: string, title: string) => Promise<BuildView>;
  /** Moves a tree spec between two 1-based positions. */
  moveTreeSpec: (from: number, to: number) => Promise<BuildView>;
  /** Compares two passive tree specs of the active build by 1-based position. */
  compareTreeSpecs: (baseSpecIndex: number, targetSpecIndex: number) => Promise<TreeSpecDiff>;
  /** The stat change of adding each compatible support gem to a skill group. */
  rankSupportGems: (input: RankSupportGemsInput) => Promise<SupportRankingResult>;
  /** Replaces the active build with a clean level 1 build of the game. */
  newBuild: (game: Game) => Promise<BuildView>;
  setMainSocketGroup: (mainSocketGroup: number) => Promise<BuildView>;
  /** Selects the active tree spec by its 1-based position. */
  setActiveSpec: (specIndex: number) => Promise<BuildView>;
  setActiveItemSet: (setId: number) => Promise<BuildView>;
  /** Selects the first or second weapon set of the active item set. */
  setWeaponSwap: (useSecondWeaponSet: boolean) => Promise<BuildView>;
  setActiveSkillSet: (setId: number) => Promise<BuildView>;
  setActiveConfigSet: (setId: number) => Promise<BuildView>;
  /** Selects the tree spec and item, skill, and config sets in one undoable edit. */
  switchLoadout: (selection: LoadoutSelection) => Promise<BuildView>;
  createSet: (kind: SetKind, title: string | null, activate: boolean) => Promise<BuildView>;
  duplicateSet: (input: DuplicateSetInput) => Promise<BuildView>;
  renameSet: (kind: SetKind, setId: number, title: string) => Promise<BuildView>;
  deleteSet: (kind: SetKind, setId: number) => Promise<BuildView>;
  equipCustomItem: (slot: string, rawText: string) => Promise<BuildView>;
  updateItemText: (slot: string, rawText: string) => Promise<BuildView>;
  unequipSlot: (slot: string) => Promise<BuildView>;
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
  /** Sockets a `PoE` 2 rune into `socketIndex` of `itemId`, or clears the socket with `null`. */
  setItemRune: (itemId: number, socketIndex: number, runeName: string | null) => Promise<BuildView>;
  /** Sets the primary variant selection (1-based ID) of `itemId`. */
  setItemVariant: (itemId: number, variant: number) => Promise<BuildView>;
  /** Sets a primary, alternate (1..5), or `PoE` 2 base variant selection of `itemId`. */
  setItemVariantSlot: (itemId: number, slot: VariantSlot, variantId: number) => Promise<BuildView>;
  /** Sets the roll value in `[0, 1]` for active rollable modifier `lineId` of `itemId`. */
  setItemModRange: (itemId: number, lineId: number, value: number) => Promise<BuildView>;
  /** Applies a structured crafting patch to an equipped or pool item by ID. */
  updateItemCraft: (itemId: number, patch: ItemCraftPatch) => Promise<BuildView>;
  /** Lists rollable and bench-craftable affix groups and occupancy counts for an item. */
  availableItemAffixes: (itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>;
  /** Applies a structured affix tier from the game data pool to an item in one undo step. */
  applyItemAffix: (itemId: number, request: ApplyAffixRequest) => Promise<BuildView>;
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
  /** Names of the saved builds in alphabetical order. */
  listSavedBuilds: () => Promise<readonly string[]>;
  /** Saves the active build under the name. Returns the names of all saved builds. */
  saveBuild: (name: string) => Promise<readonly string[]>;
  /** Makes a saved build the active build. It clears the undo history. */
  loadSavedBuild: (name: string) => Promise<BuildView>;
  /** Evaluates a saved build for comparison without modifying the active build or history. */
  evaluateSavedBuild: (name: string) => Promise<BuildView>;
  /** Structural diff from the active build to a saved build. Changes nothing. */
  compareSavedBuild: (name: string) => Promise<BuildDiff>;
  /** Deletes a saved build. Returns the names of the remaining saved builds. */
  deleteSavedBuild: (name: string) => Promise<readonly string[]>;
  /** Opens a native OS picker dialog. Returns `undefined` when the user cancels. */
  pickPath: (request: PickRequest) => Promise<string | undefined>;
  /** Imports a build from an XML or share-code file on disk. */
  importBuildFile: (path: string) => Promise<BuildImportSummary>;
  /** Writes the active build XML to a file on disk without marking it as a saved build. */
  exportBuildFile: (path: string) => Promise<void>;
}

export type {
  AppStatus,
  BreakdownEntry,
  BreakdownModType,
  BuildImportSummary,
  BuildSummary,
  BuildView,
  ConfigKind,
  ConfigValue,
  ConfigView,
  CustomModBlockView,
  DuplicateSetInput,
  ExportedBuild,
  Game,
  GameInfo,
  GemView,
  IpcClient,
  ItemDiffPreview,
  NamedSetSummary,
  NodeDiffPreview,
  NonFiniteKind,
  PickRequest,
  RestoreError,
  SetKind,
  SkillGroupView,
  StatBreakdown,
  StatDelta,
  StatMap,
};
export type {
  BuildDiff,
  BuildStatDelta,
  ConfigInputDiff,
  DiffKind,
  GemDiff,
  ItemDiffSummary,
  ItemSlotDiff,
  LoadoutSelection,
  MasteryChange,
  SkillGroupDiff,
  TreeSpecDiff,
  WeaponSetDiff,
} from "./compare";
export type {
  BreakdownComponent,
  BreakdownUnit,
  CalcsInspectView,
  CalcsSkillTarget,
  FullDpsSkillRow,
} from "./calcs";
export type {
  AddGemInput,
  GemColor,
  GemOption,
  RankSupportGemsInput,
  SupportRankEntry,
  SupportRankStat,
  SupportRankingResult,
  UpdateGemInput,
  UpdateSkillGroupInput,
} from "./gems";
export type {
  AltVariantControl,
  BaseItemOption,
  BuildItemView,
  ItemControlsMeta,
  ItemCraftPatch,
  ItemCraftState,
  ItemRankStat,
  ItemRollableMod,
  ItemView,
  JewelItemView,
  ModLineTag,
  RankUniquesInput,
  RuneOption,
  RuneSlotOption,
  TaggedModLine,
  TreeJewelSocketView,
  UniqueItemOption,
  UniqueRankEntry,
  UniqueRankingResult,
  VariantOption,
  VariantSlot,
} from "./items";
export type { ClassChangeInput, SetBuildHeaderInput, SetCharacterChoicesInput } from "./character";
export type { ExtraTreeImage, GameAssetManifest, SpriteRect } from "./assets";
export type {
  AllocMode,
  AllocationCounts,
  AnointRankEntry,
  AnointRankResult,
  AscendancyView,
  ClusterGraphView,
  MasteryEffectView,
  NodeOverrideView,
  NodePowerEntry,
  NodePowerResult,
  PassiveAttribute,
  PowerStat,
  RankAnointsInput,
  TattooView,
  TreeArcView,
  TreeClassBackgroundView,
  TreeGraphView,
  TreeGroupBackgroundView,
  TreeNodeKind,
  TreeNodeView,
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
} from "./affixes";
export type {
  ApplyTimelessSeedRequest,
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
